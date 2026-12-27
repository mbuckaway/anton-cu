// SPDX-License-Identifier: LicenseRef-Proprietary

#![expect(unsafe_code, reason = "macOS platform FFI (RS-7)")]

//! The single macOS platform FFI module (RS-7).
//!
//! Every C/Objective-C platform call and every raw pointer operation in
//! `cu-macos` lives in this module. The public surface of the crate exposes no
//! pointer, CoreFoundation or ApplicationServices type: callers receive plain
//! Rust values and cu-core types only.
//!
//! The safe decision logic is written as generic helpers over injected
//! callbacks, so unit tests drive every branch without TCC, a GUI session or a
//! live accessibility server. The thin real bindings at the bottom of the
//! module call the platform frameworks and hold one unsafe block per foreign
//! operation, each with its own `// SAFETY:` justification.

use std::ffi::{CStr, CString, c_char, c_void};
use std::fmt;
use std::io;
use std::os::fd::RawFd;
use std::ptr::{self, NonNull};
#[cfg(feature = "debug-tap")]
use std::sync::atomic::AtomicPtr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use block2::{Block, RcBlock};
use cu_core::observation::snapshot::Bounds;
use cu_core::platform::{PlatformError, WindowBounds};
use cu_core::record::ax::AXNotification;
use cu_core::record::tap::{SyntheticEvent, TapEventType};
use cu_core::screenshot::CaptureError;
use objc2::msg_send;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, NSObject};
use objc2_app_kit::NSRunningApplication;
use objc2_core_foundation::{
    CFArray, CFBoolean, CFData, CFDictionary, CFMutableData, CFMutableDictionary, CFNumber,
    CFRetained, CFString, CFType, CFURL, CGPoint, CGRect, CGSize, kCFTypeDictionaryKeyCallBacks,
    kCFTypeDictionaryValueCallBacks,
};
use objc2_core_graphics::{
    CGPreflightScreenCaptureAccess, CGWindowListCopyWindowInfo, CGWindowListOption, kCGNullWindowID,
};
use objc2_foundation::{NSArray, NSString};

use crate::ax::attrs::{AttributeMap, BULK_ATTRIBUTE_NAMES, RawValue};
use crate::capture::query::{
    ShareableContent, ShareableDisplay, ShareableWindow, fetch_shareable_content as query_content,
};
use crate::capture::stream::StreamConfiguration;
use crate::capture::system::FilterSpec;
use crate::codesign::{AUDIT_TOKEN_LEN, LOCAL_PEERTOKEN, PeerIdentity, SOL_LOCAL};
use crate::input::post::{EventSpec, PostError};

/// The AXValue type code for a `CGPoint`.
const AX_VALUE_TYPE_POINT: u32 = 1;

/// The AXValue type code for a `CGSize`.
const AX_VALUE_TYPE_SIZE: u32 = 2;

/// The AXValue type code for a `CGRect`.
const AX_VALUE_TYPE_RECT: u32 = 3;

/// The AXValue type code for a `CFRange`.
const AX_VALUE_TYPE_RANGE: u32 = 4;

/// The AXValue type code for a boxed AXError payload.
const AX_VALUE_TYPE_ERROR: u32 = 5;

/// The settled AX status code for success.
const AX_SUCCESS: i32 = 0;

/// The CFBoolean bit for true.
const CF_TRUE: u8 = 1;

/// The per-call AX messaging timeout for fresh element resolution (0.5 s).
pub(crate) const RESOLVE_TIMEOUT_SECONDS: f32 = 0.5;

/// The decoded AX attribute name for an element value.
const AX_VALUE_ATTRIBUTE: &str = "AXValue";

/// The decoded AX attribute name for the selected text range.
const AX_SELECTED_TEXT_RANGE_ATTRIBUTE: &str = "AXSelectedTextRange";

/// The maximum parent-walk iterations for a focused text element.
pub(crate) const FOCUSED_TEXT_WALK_LIMIT: usize = 16;

/// The maximum parent-walk iterations for a host-window lookup.
pub(crate) const HOST_WINDOW_WALK_LIMIT: usize = 16;

/// The role attribute name.
const ROLE_ATTRIBUTE: &str = "AXRole";

/// The focused-element attribute name.
const FOCUSED_UI_ELEMENT_ATTRIBUTE: &str = "AXFocusedUIElement";

/// The window attribute name.
const AX_WINDOW_ATTRIBUTE: &str = "AXWindow";

/// The focused text roles recovered from the static role table; the two
/// unresolved global strings at 0x1006e7e90 and 0x1006e7ea0 are not decoded
/// in the supplied dumps and are not guessed.
const FOCUSED_TEXT_ROLES: [&str; 2] = ["AXTextArea", "AXTextField"];

/// The per-attribute timeout for the focused UI element read (0.2 s).
const FOCUSED_UI_TIMEOUT_SECONDS: f32 = 0.2;

/// The pasteboard plain-text type (`NSPasteboardTypeString`).
const PASTEBOARD_STRING_TYPE: &str = "public.utf8-plain-text";

/// Report a typed FFI failure before it crosses into the platform seam.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FfiError {
    /// The element handle is null or otherwise invalid.
    InvalidHandle,
    /// The accessibility call returned a non-zero `AXError`.
    AxError(i32),
    /// The platform returned no value for a required field.
    MissingAttribute,
}

impl fmt::Display for FfiError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHandle => formatter.write_str("invalid platform handle"),
            Self::AxError(code) => {
                write!(formatter, "accessibility call failed with AXError {code}")
            }
            Self::MissingAttribute => formatter.write_str("missing platform attribute"),
        }
    }
}

impl std::error::Error for FfiError {}

impl From<FfiError> for PlatformError {
    fn from(_error: FfiError) -> Self {
        PlatformError::Unavailable
    }
}

/// Own one retained AXUIElement reference without exposing a raw pointer.
///
/// The handle stores a non-null pointer with provenance intact; clone and drop
/// balance `CFRetain`/`CFRelease`. Handles are only constructed from live
/// foreign objects by this module.
#[derive(Debug)]
pub(crate) struct AxElement {
    raw: NonNull<c_void>,
}

// SAFETY: Apple's AXUIElement API and CoreFoundation retain/release are
// thread-safe for immutable element handles. Every AxElement owns exactly one
// retain; Clone calls CFRetain and Drop calls CFRelease on the owning thread,
// and cross-thread sharing in `LiveObservation` is guarded by a Mutex.
unsafe impl Send for AxElement {}

// SAFETY: Apple's AXUIElement API and CoreFoundation retain/release are
// thread-safe for immutable element handles. Shared references only read the
// handle pointer and call thread-safe AX/CF queries; each retain/release pair
// is balanced on the owning thread.
unsafe impl Sync for AxElement {}

impl AxElement {
    fn from_owned_raw(raw: *const c_void) -> Option<Self> {
        NonNull::new(raw.cast_mut()).map(|raw| Self { raw })
    }

    fn from_owned_cf(cf: CFRetained<CFType>) -> Self {
        Self {
            raw: CFRetained::into_raw(cf).cast::<c_void>(),
        }
    }

    fn as_ptr(&self) -> *const c_void {
        self.raw.as_ptr()
    }
}

impl Clone for AxElement {
    fn clone(&self) -> Self {
        let ptr = self.as_ptr();
        // SAFETY: `self` owns a CF retain on a non-null AXUIElement CFType; CFRetain increments that count and returns the same live object.
        let retained = unsafe { CFRetain(ptr) };
        debug_assert_eq!(retained, ptr, "CFRetain returns the same object");
        Self { raw: self.raw }
    }
}

impl Drop for AxElement {
    fn drop(&mut self) {
        let ptr = self.as_ptr();
        // SAFETY: `self` owns exactly one CF retain on a non-null AXUIElement CFType, so this CFRelease balances that retain exactly once.
        unsafe { CFRelease(ptr) };
    }
}

/// A decoded CGWindow dictionary field.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum CgField {
    /// An integer CFNumber.
    Int(i64),
    /// A floating-point CFNumber.
    Float(f64),
    /// A CFString.
    String(String),
    /// A nested `kCGWindowBounds` dictionary.
    Bounds(WindowBounds),
}

/// Hold the decoded fields of one CGWindow dictionary before required-field filtering.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RawCgWindowInfo {
    /// The `kCGWindowNumber` value.
    pub(crate) window_number: Option<i64>,
    /// The `kCGWindowOwnerPID` value.
    pub(crate) owner_pid: Option<i64>,
    /// The `kCGWindowLayer` value.
    pub(crate) layer: Option<i64>,
    /// The `kCGWindowBounds` rectangle.
    pub(crate) bounds: Option<WindowBounds>,
    /// The `kCGWindowName` title.
    pub(crate) title: Option<String>,
}

/// Hold the raw fields of one AX application window before supplemental mapping.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RawAxWindow {
    /// The window-server id from `_AXUIElementGetWindow`.
    pub(crate) window_id: Option<u32>,
    /// The `AXSubrole` string.
    pub(crate) subrole: Option<String>,
    /// The `AXTitle` string.
    pub(crate) title: Option<String>,
    /// The `AXPosition` point.
    pub(crate) position: Option<[f64; 2]>,
    /// The `AXSize` pair.
    pub(crate) size: Option<[f64; 2]>,
}

impl RawAxWindow {
    /// Map one decoded attribute map and optional window id into a raw window.
    #[must_use]
    pub(crate) fn from_attribute_map(attributes: &AttributeMap, window_id: Option<u32>) -> Self {
        Self {
            window_id,
            subrole: raw_string(attributes.get("AXSubrole")),
            title: raw_string(attributes.get("AXTitle")),
            position: raw_point(attributes.get("AXPosition")),
            size: raw_size(attributes.get("AXSize")),
        }
    }
}

fn raw_string(value: Option<&RawValue>) -> Option<String> {
    match value {
        Some(RawValue::String(text) | RawValue::Url(text)) => Some(text.clone()),
        _ => None,
    }
}

fn raw_point(value: Option<&RawValue>) -> Option<[f64; 2]> {
    match value {
        Some(RawValue::Point(point)) => Some(*point),
        _ => None,
    }
}

fn raw_size(value: Option<&RawValue>) -> Option<[f64; 2]> {
    match value {
        Some(RawValue::Size(size)) => Some(*size),
        _ => None,
    }
}

fn require_handle<H>(element: Option<&H>) -> Result<&H, FfiError> {
    element.ok_or(FfiError::InvalidHandle)
}

/// Validate a created application handle, mapping null to a typed error.
pub(crate) fn create_application_with<H>(
    pid: i32,
    create: impl FnOnce(i32) -> Option<H>,
) -> Result<H, FfiError> {
    create(pid).ok_or(FfiError::InvalidHandle)
}

/// Map an injected messaging-timeout call to a typed result.
pub(crate) fn set_messaging_timeout_with<H>(
    element: Option<&H>,
    seconds: f32,
    set: impl FnOnce(&H, f32) -> i32,
) -> Result<(), FfiError> {
    let element = require_handle(element)?;
    let status = set(element, seconds);
    if status == AX_SUCCESS {
        Ok(())
    } else {
        Err(FfiError::AxError(status))
    }
}

/// Map an injected single-attribute copy to a typed result.
pub(crate) fn copy_attribute_with<H>(
    element: Option<&H>,
    name: &str,
    copy: impl FnOnce(&H, &str) -> (i32, Option<RawValue>),
) -> Result<Option<RawValue>, FfiError> {
    let element = require_handle(element)?;
    let (status, value) = copy(element, name);
    if status == AX_SUCCESS {
        Ok(value)
    } else {
        Err(FfiError::AxError(status))
    }
}

/// Map an injected multi-attribute copy to a typed result.
pub(crate) fn copy_attributes_with<H>(
    element: Option<&H>,
    names: &[String],
    copy: impl FnOnce(&H, &[String]) -> (i32, Option<Vec<RawValue>>),
) -> Result<Vec<RawValue>, FfiError> {
    let element = require_handle(element)?;
    let (status, values) = copy(element, names);
    if status != AX_SUCCESS {
        return Err(FfiError::AxError(status));
    }
    values.ok_or(FfiError::MissingAttribute)
}

/// Map an injected action-name copy to a typed result (`None` becomes empty).
pub(crate) fn copy_action_names_with<H>(
    element: Option<&H>,
    copy: impl FnOnce(&H) -> (i32, Option<Vec<String>>),
) -> Result<Vec<String>, FfiError> {
    let element = require_handle(element)?;
    let (status, names) = copy(element);
    if status != AX_SUCCESS {
        return Err(FfiError::AxError(status));
    }
    Ok(names.unwrap_or_default())
}

/// Map an injected children copy to a typed result (`None` becomes empty).
pub(crate) fn copy_children_with<H>(
    element: Option<&H>,
    copy: impl FnOnce(&H) -> (i32, Option<Vec<H>>),
) -> Result<Vec<H>, FfiError> {
    let element = require_handle(element)?;
    let (status, children) = copy(element);
    if status != AX_SUCCESS {
        return Err(FfiError::AxError(status));
    }
    Ok(children.unwrap_or_default())
}

/// Map an injected window-id lookup to a typed result (zero is missing).
pub(crate) fn window_id_with<H>(
    element: Option<&H>,
    get: impl FnOnce(&H) -> (i32, u32),
) -> Result<u32, FfiError> {
    let element = require_handle(element)?;
    let (status, window_id) = get(element);
    if status != AX_SUCCESS {
        return Err(FfiError::AxError(status));
    }
    if window_id == 0 {
        return Err(FfiError::MissingAttribute);
    }
    Ok(window_id)
}

/// Map an injected process-id lookup to a typed result.
pub(crate) fn get_pid_with<H>(
    element: Option<&H>,
    get: impl FnOnce(&H) -> (i32, i32),
) -> Result<i32, FfiError> {
    let element = require_handle(element)?;
    let (status, pid) = get(element);
    if status == AX_SUCCESS {
        Ok(pid)
    } else {
        Err(FfiError::AxError(status))
    }
}

/// Create the application element and prime Chromium AX attributes.
pub(crate) fn prime_chromium_ax_with<H>(
    pid: i32,
    create: impl FnOnce(i32) -> Result<H, FfiError>,
    set_attribute: impl Fn(&H, &str, bool) -> Result<(), FfiError>,
) -> Result<(), FfiError> {
    let app = create(pid)?;
    set_attribute(&app, "AXManualAccessibility", true)?;
    set_attribute(&app, "AXEnhancedUserInterface", true)
}

/// Activate `pid` without raising a window: set the app frontmost and, when a
/// window id is supplied, verify it belongs to the app and mark it main.
pub(crate) fn activate_no_raise_with<H>(
    pid: i32,
    window_id: Option<u32>,
    create: impl FnOnce(i32) -> Result<H, FfiError>,
    windows: impl FnOnce(&H) -> Result<Vec<H>, FfiError>,
    window_id_of: impl Fn(&H) -> Result<u32, FfiError>,
    set_frontmost: impl FnOnce(&H) -> Result<(), FfiError>,
    focus_window: impl FnOnce(&H) -> Result<(), FfiError>,
) -> Result<(), FfiError> {
    let app = create(pid)?;
    set_frontmost(&app)?;
    let Some(target) = window_id else {
        return Ok(());
    };
    let windows = windows(&app)?;
    let Some(window) = windows
        .iter()
        .find(|candidate| window_id_of(candidate).ok() == Some(target))
    else {
        return Err(FfiError::MissingAttribute);
    };
    focus_window(window)
}

/// Check that the accessibility monitor is available for `pid`.
pub(crate) fn acquire_monitor_with<H>(
    trusted: bool,
    pid: i32,
    create: impl FnOnce(i32) -> Result<H, FfiError>,
) -> Result<(), PlatformError> {
    if !trusted {
        return Err(PlatformError::Unavailable);
    }
    create(pid).map(|_| ()).map_err(PlatformError::from)
}

/// Verify the application and, when requested, the AX window availability.
pub(crate) fn readback_with<H>(
    pid: i32,
    window_id: Option<u32>,
    create: impl FnOnce(i32) -> Result<H, FfiError>,
    process_id: impl FnOnce(&H) -> Result<i32, FfiError>,
    windows: impl FnOnce(&H) -> Result<Vec<H>, FfiError>,
    window_id_of: impl Fn(&H) -> Result<u32, FfiError>,
) -> Result<(), PlatformError> {
    let app = create(pid).map_err(PlatformError::from)?;
    let actual_pid = process_id(&app).map_err(PlatformError::from)?;
    if actual_pid != pid {
        return Err(PlatformError::Unavailable);
    }
    let Some(target) = window_id else {
        return Ok(());
    };
    let windows = windows(&app).map_err(PlatformError::from)?;
    let found = windows
        .iter()
        .any(|candidate| window_id_of(candidate).ok() == Some(target));
    if found {
        Ok(())
    } else {
        Err(PlatformError::Unavailable)
    }
}

/// Decode one raw CGWindow dictionary through a field-lookup callback.
pub(crate) fn raw_cg_window(get: impl Fn(&str) -> Option<CgField>) -> RawCgWindowInfo {
    RawCgWindowInfo {
        window_number: int_field(get("kCGWindowNumber")),
        owner_pid: int_field(get("kCGWindowOwnerPID")),
        layer: int_field(get("kCGWindowLayer")),
        bounds: match get("kCGWindowBounds") {
            Some(CgField::Bounds(bounds)) => Some(bounds),
            _ => None,
        },
        title: match get("kCGWindowName") {
            Some(CgField::String(title)) => Some(title),
            _ => None,
        },
    }
}

fn int_field(field: Option<CgField>) -> Option<i64> {
    match field {
        Some(CgField::Int(value)) => Some(value),
        _ => None,
    }
}

fn float_field(field: Option<CgField>) -> Option<f64> {
    match field {
        Some(CgField::Int(value)) => Some(value as f64),
        Some(CgField::Float(value)) => Some(value),
        _ => None,
    }
}

/// Decode the four numeric keys of a nested `kCGWindowBounds` dictionary.
pub(crate) fn read_cg_bounds(get: impl Fn(&str) -> Option<CgField>) -> Option<WindowBounds> {
    Some(WindowBounds {
        x: float_field(get("X"))?,
        y: float_field(get("Y"))?,
        width: float_field(get("Width"))?,
        height: float_field(get("Height"))?,
    })
}

// --- Foreign declarations -------------------------------------------------

#[link(name = "ApplicationServices", kind = "framework")]
// SAFETY: These declarations mirror the macOS ApplicationServices and
// ApplicationServices/HIServices C headers for the Accessibility API. Every
// pointer argument is a live, non-null AXUIElement/CFType or a writable out
// pointer owned by the calling Rust function; no function here is called with
// an unvalidated pointer, and the signatures use C-compatible integer, float
// and pointer types only.
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: *const c_void) -> u8;
    static kAXTrustedCheckOptionPrompt: *const c_void;
    fn AXUIElementCreateApplication(pid: i32) -> *const c_void;
    fn AXUIElementSetMessagingTimeout(element: *const c_void, timeout_seconds: f32) -> i32;
    fn AXUIElementCopyAttributeValue(
        element: *const c_void,
        attribute: *const c_void,
        value: *mut *const c_void,
    ) -> i32;
    fn AXUIElementCopyMultipleAttributeValues(
        element: *const c_void,
        attributes: *const c_void,
        options: u32,
        values: *mut *const c_void,
    ) -> i32;
    fn AXUIElementCopyActionNames(element: *const c_void, names: *mut *const c_void) -> i32;
    fn AXUIElementSetAttributeValue(
        element: *const c_void,
        attribute: *const c_void,
        value: *const c_void,
    ) -> i32;
    fn AXUIElementGetPid(element: *const c_void, pid: *mut i32) -> i32;
    fn _AXUIElementGetWindow(element: *const c_void, window_id: *mut u32) -> i32;
    fn AXUIElementCopyElementAtPosition(
        application: *const c_void,
        x: f32,
        y: f32,
        element: *mut *const c_void,
    ) -> i32;
    fn AXUIElementPerformAction(element: *const c_void, action: *const c_void) -> i32;
    fn AXValueCreate(kind: u32, value: *const c_void) -> *const c_void;
    fn AXValueGetTypeID() -> usize;
    fn AXValueGetType(value: *const c_void) -> u32;
    fn AXValueGetValue(value: *const c_void, kind: u32, out: *mut c_void) -> u8;
    fn AXObserverCreateWithInfoCallback(
        pid: i32,
        callback: Option<
            unsafe extern "C" fn(
                observer: *mut c_void,
                element: *const c_void,
                notification: *const c_void,
                refcon: *mut c_void,
                info: *const c_void,
            ),
        >,
        out_observer: *mut *mut c_void,
    ) -> i32;
    fn AXObserverAddNotification(
        observer: *const c_void,
        element: *const c_void,
        notification: *const c_void,
        refcon: *mut c_void,
    ) -> i32;
    fn AXObserverGetRunLoopSource(observer: *const c_void) -> *const c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
// SAFETY: These declarations mirror the macOS CoreFoundation C headers for
// CFRetain, CFRelease and CFEqual. Callers pass live non-null CFType pointers
// owned by an AxElement or a CFRetained wrapper, and the signatures match the
// C ABI (pointer arguments and a byte-sized boolean return).
unsafe extern "C" {
    fn CFRetain(cf: *const c_void) -> *const c_void;
    fn CFRelease(cf: *const c_void);
    fn CFEqual(left: *const c_void, right: *const c_void) -> u8;
    fn CFMachPortCreateRunLoopSource(
        allocator: *const c_void,
        port: *const c_void,
        order: isize,
    ) -> *const c_void;
    fn CFMachPortInvalidate(port: *const c_void);
    fn CFRunLoopGetCurrent() -> *const c_void;
    fn CFRunLoopAddSource(run_loop: *const c_void, source: *const c_void, mode: *const c_void);
    fn CFRunLoopRemoveSource(run_loop: *const c_void, source: *const c_void, mode: *const c_void);
    fn CFRunLoopRunInMode(
        mode: *const c_void,
        seconds: f64,
        return_after_source_handled: u8,
    ) -> i32;
    static kCFRunLoopCommonModes: *const c_void;
    static kCFRunLoopDefaultMode: *const c_void;
}

// --- Thin real bindings ---------------------------------------------------

/// Return the accessibility trust state without prompting.
#[must_use]
pub(crate) fn accessibility_trusted() -> bool {
    // SAFETY: AXIsProcessTrusted takes no arguments, dereferences no pointer and never prompts.
    let trusted = unsafe { AXIsProcessTrusted() };
    trusted != 0
}

/// Build the option dictionary that keeps `AXIsProcessTrustedWithOptions` from prompting.
fn no_prompt_options() -> Option<CFRetained<CFDictionary<CFString, CFBoolean>>> {
    // SAFETY: kAXTrustedCheckOptionPrompt is an ApplicationServices CFStringRef constant valid for the process lifetime; reading the static pointer is valid.
    let key_ptr = unsafe { kAXTrustedCheckOptionPrompt };
    if key_ptr.is_null() {
        return None;
    }
    // SAFETY: `key_ptr` is the non-null kAXTrustedCheckOptionPrompt CFString constant, valid for the process lifetime, and the cast matches the CFString layout.
    let key: &CFString = unsafe { &*key_ptr.cast::<CFString>() };
    let value: &CFBoolean = CFBoolean::new(false);
    Some(CFDictionary::from_slices(&[key], &[value]))
}

/// Return the checker result for an options factory and an injected probe.
fn trust_with_options<D>(
    options: impl FnOnce() -> Option<D>,
    check: impl FnOnce(&D) -> u8,
) -> bool {
    let Some(options) = options() else {
        return false;
    };
    check(&options) != 0
}

/// Return the accessibility trust state with the prompt option off.
#[must_use]
pub(crate) fn accessibility_trusted_with_options_no_prompt() -> bool {
    trust_with_options(no_prompt_options, |options| {
        // SAFETY: `options` is the live CFDictionary built by `no_prompt_options`, mapping kAXTrustedCheckOptionPrompt to kCFBooleanFalse; AXIsProcessTrustedWithOptions reads that dictionary only for this call and returns a byte-sized Boolean.
        unsafe {
            AXIsProcessTrustedWithOptions(CFRetained::as_ptr(options).as_ptr().cast::<c_void>())
        }
    })
}

/// Return the screen-recording preflight state without prompting.
#[must_use]
pub(crate) fn screen_recording_granted() -> bool {
    CGPreflightScreenCaptureAccess()
}

/// Create the application accessibility element for `pid`.
pub(crate) fn create_application(pid: i32) -> Result<AxElement, FfiError> {
    create_application_with(pid, |pid| {
        // SAFETY: AXUIElementCreateApplication accepts any i32 pid and returns a +1 retained AXUIElement or NULL; no caller pointer is dereferenced.
        let raw = unsafe { AXUIElementCreateApplication(pid) };
        AxElement::from_owned_raw(raw)
    })
}

/// Set the AX messaging timeout on `element`.
pub(crate) fn set_messaging_timeout(element: &AxElement, seconds: f32) -> Result<(), FfiError> {
    set_messaging_timeout_with(Some(element), seconds, |element, seconds| {
        // SAFETY: `element` owns a valid retained AXUIElement and the timeout is a plain f32; the call dereferences no other pointer.
        unsafe { AXUIElementSetMessagingTimeout(element.as_ptr(), seconds) }
    })
}

fn owned_cf_type_from_raw(raw: *const c_void) -> Option<CFRetained<CFType>> {
    let pointer = NonNull::new(raw.cast_mut())?;
    let pointer = pointer.cast::<CFType>();
    // SAFETY: callers pass a non-null CFType received under the Create/Copy rule (+1 retain); CFRetained adopts that retain exactly once.
    let cf = unsafe { CFRetained::from_raw(pointer) };
    Some(cf)
}

fn is_ax_value(value: &CFType) -> bool {
    let type_id = objc2_core_foundation::CFGetTypeID(Some(value));
    // SAFETY: AXValueGetTypeID takes no arguments and returns a constant CFTypeID.
    let ax_value_type = unsafe { AXValueGetTypeID() };
    type_id == ax_value_type
}

fn number_description(number: &CFNumber) -> Option<String> {
    number
        .as_i64()
        .map(|value| value.to_string())
        .or_else(|| number.as_f64().map(|value| value.to_string()))
}

fn decode_ax_point(raw: *const c_void, kind: u32) -> RawValue {
    let mut point = CGPoint { x: 0.0, y: 0.0 };
    // SAFETY: `kind` is kAXValueCGPointType and `raw` is a live AXValueRef; `point` is a writable CGPoint with matching C layout.
    let ok = unsafe { AXValueGetValue(raw, kind, (&mut point as *mut CGPoint).cast::<c_void>()) };
    if ok == CF_TRUE {
        RawValue::Point([point.x, point.y])
    } else {
        RawValue::Other
    }
}

fn decode_ax_size(raw: *const c_void, kind: u32) -> RawValue {
    let mut size = CGSize {
        width: 0.0,
        height: 0.0,
    };
    // SAFETY: `kind` is kAXValueCGSizeType and `raw` is a live AXValueRef; `size` is a writable CGSize with matching C layout.
    let ok = unsafe { AXValueGetValue(raw, kind, (&mut size as *mut CGSize).cast::<c_void>()) };
    if ok == CF_TRUE {
        RawValue::Size([size.width, size.height])
    } else {
        RawValue::Other
    }
}

fn decode_ax_rect(raw: *const c_void, kind: u32) -> RawValue {
    let mut rect = CGRect {
        origin: CGPoint { x: 0.0, y: 0.0 },
        size: CGSize {
            width: 0.0,
            height: 0.0,
        },
    };
    // SAFETY: `kind` is kAXValueCGRectType and `raw` is a live AXValueRef; `rect` is a writable CGRect with matching C layout.
    let ok = unsafe { AXValueGetValue(raw, kind, (&mut rect as *mut CGRect).cast::<c_void>()) };
    if ok == CF_TRUE {
        RawValue::Rect([
            rect.origin.x,
            rect.origin.y,
            rect.size.width,
            rect.size.height,
        ])
    } else {
        RawValue::Other
    }
}

fn decode_ax_error(raw: *const c_void, kind: u32) -> RawValue {
    let mut error = 0_i32;
    // SAFETY: `kind` is kAXValueTypeAXError and `raw` is a live AXValueRef; `error` is a writable i32 with matching C layout.
    let ok = unsafe { AXValueGetValue(raw, kind, (&mut error as *mut i32).cast::<c_void>()) };
    if ok == CF_TRUE {
        RawValue::AxError(error)
    } else {
        RawValue::Other
    }
}

fn decode_ax_value(value: &CFType) -> RawValue {
    let raw = (value as *const CFType).cast::<c_void>();
    // SAFETY: `value` was checked with AXValueGetTypeID, so it is a live AXValueRef accepted by AXValueGetType.
    let kind = unsafe { AXValueGetType(raw) };
    match kind {
        AX_VALUE_TYPE_POINT => decode_ax_point(raw, kind),
        AX_VALUE_TYPE_SIZE => decode_ax_size(raw, kind),
        AX_VALUE_TYPE_RECT => decode_ax_rect(raw, kind),
        AX_VALUE_TYPE_ERROR => decode_ax_error(raw, kind),
        _ => RawValue::Other,
    }
}

fn decode_cf_value(value: &CFType) -> RawValue {
    if let Some(flag) = value.downcast_ref::<CFBoolean>() {
        return RawValue::Bool(flag.as_bool());
    }
    if let Some(text) = value.downcast_ref::<CFString>() {
        return RawValue::String(text.to_string());
    }
    if let Some(url) = value.downcast_ref::<CFURL>() {
        return RawValue::Url(url.string().to_string());
    }
    if let Some(number) = value.downcast_ref::<CFNumber>() {
        return number_description(number).map_or(RawValue::Other, RawValue::String);
    }
    if is_ax_value(value) {
        return decode_ax_value(value);
    }
    RawValue::Other
}

fn typed_cf_array(array: &CFArray) -> &CFArray<CFType> {
    // SAFETY: the AX result arrays and the CGWindowList arrays hold CFType elements; reinterpreting the opaque element parameter as CFType is valid for every element they expose.
    unsafe { array.cast_unchecked::<CFType>() }
}

fn decode_cf_array<T>(
    raw: *const c_void,
    decode: impl FnMut(CFRetained<CFType>) -> Option<T>,
) -> Option<Vec<T>> {
    let array = owned_cf_type_from_raw(raw)?.downcast::<CFArray>().ok()?;
    Some(typed_cf_array(&array).iter().filter_map(decode).collect())
}

fn copy_attribute_status_raw(element: &AxElement, name: &str) -> (i32, Option<RawValue>) {
    let cf_name = CFString::from_str(name);
    let mut value: *const c_void = ptr::null();
    // SAFETY: `element` owns a valid AXUIElement, `cf_name` is a live CFString and `value` is a writable out pointer for one CFType.
    let status = unsafe {
        AXUIElementCopyAttributeValue(
            element.as_ptr(),
            CFRetained::as_ptr(&cf_name).as_ptr().cast::<c_void>(),
            &mut value,
        )
    };
    if status != AX_SUCCESS || value.is_null() {
        return (status, None);
    }
    (
        AX_SUCCESS,
        owned_cf_type_from_raw(value).map(|cf| decode_cf_value(&cf)),
    )
}

/// Copy one attribute value from `element` through FFI.
pub(crate) fn copy_attribute_raw(element: &AxElement, name: &str) -> (i32, Option<RawValue>) {
    match copy_attribute_with(Some(element), name, copy_attribute_status_raw) {
        Ok(value) => (AX_SUCCESS, value),
        Err(FfiError::AxError(status)) => (status, None),
        Err(FfiError::InvalidHandle | FfiError::MissingAttribute) => (AX_SUCCESS, None),
    }
}

fn copy_attributes_status_raw(
    element: &AxElement,
    names: &[String],
) -> (i32, Option<Vec<RawValue>>) {
    let cf_names: Vec<CFRetained<CFString>> =
        names.iter().map(|name| CFString::from_str(name)).collect();
    let cf_array = CFArray::from_retained_objects(&cf_names);
    let mut values: *const c_void = ptr::null();
    // SAFETY: `element` owns a valid AXUIElement, `cf_array` is a live CFArray of CFString names and `values` is a writable out pointer.
    let status = unsafe {
        AXUIElementCopyMultipleAttributeValues(
            element.as_ptr(),
            CFRetained::as_ptr(&cf_array).as_ptr().cast::<c_void>(),
            0,
            &mut values,
        )
    };
    if status != AX_SUCCESS || values.is_null() {
        return (status, None);
    }
    let decoded = decode_cf_array(values, |item| Some(decode_cf_value(&item)));
    (AX_SUCCESS, decoded)
}

/// Copy several attribute values from `element` through FFI.
pub(crate) fn copy_attributes_raw(element: &AxElement, names: &[String]) -> Option<Vec<RawValue>> {
    copy_attributes_with(Some(element), names, copy_attributes_status_raw).ok()
}

fn copy_action_names_status_raw(element: &AxElement) -> (i32, Option<Vec<String>>) {
    let mut names: *const c_void = ptr::null();
    // SAFETY: `element` owns a valid AXUIElement and `names` is a writable out pointer for one CFArray.
    let status = unsafe { AXUIElementCopyActionNames(element.as_ptr(), &mut names) };
    if status != AX_SUCCESS || names.is_null() {
        return (status, None);
    }
    let decoded = decode_cf_array(names, |item| {
        item.downcast_ref::<CFString>().map(ToString::to_string)
    });
    (AX_SUCCESS, decoded)
}

/// Copy the action names of `element` through FFI.
pub(crate) fn copy_action_names_raw(element: &AxElement) -> Option<Vec<String>> {
    copy_action_names_with(Some(element), copy_action_names_status_raw).ok()
}

fn copy_attribute_elements_status(
    element: &AxElement,
    attribute: &str,
) -> (i32, Option<Vec<AxElement>>) {
    let cf_name = CFString::from_str(attribute);
    let mut value: *const c_void = ptr::null();
    // SAFETY: `element` owns a valid AXUIElement, `cf_name` is a live CFString and `value` is a writable out pointer for one CFType.
    let status = unsafe {
        AXUIElementCopyAttributeValue(
            element.as_ptr(),
            CFRetained::as_ptr(&cf_name).as_ptr().cast::<c_void>(),
            &mut value,
        )
    };
    if status != AX_SUCCESS {
        return (status, None);
    }
    if value.is_null() {
        return (AX_SUCCESS, Some(Vec::new()));
    }
    let elements = owned_cf_type_from_raw(value).map(decode_elements_list);
    (AX_SUCCESS, elements)
}

fn decode_elements_list(cf: CFRetained<CFType>) -> Vec<AxElement> {
    match cf.downcast::<CFArray>() {
        Ok(array) => typed_cf_array(&array)
            .iter()
            .map(AxElement::from_owned_cf)
            .collect(),
        Err(single) => vec![AxElement::from_owned_cf(single)],
    }
}

/// Copy an AX element-array attribute or a single element attribute.
///
/// `AXChildren` and `AXWindows` return arrays; `AXFocusedUIElement` returns
/// one element, which is wrapped in a one-element list.
pub(crate) fn copy_attribute_elements(
    element: &AxElement,
    attribute: &str,
) -> Result<Vec<AxElement>, FfiError> {
    let (status, elements) = copy_attribute_elements_status(element, attribute);
    if status != AX_SUCCESS {
        return Err(FfiError::AxError(status));
    }
    elements.ok_or(FfiError::MissingAttribute)
}

/// Copy the `AXChildren` attribute through the typed children wrapper.
pub(crate) fn copy_children(element: &AxElement) -> Result<Vec<AxElement>, FfiError> {
    copy_children_with(Some(element), |element| {
        copy_attribute_elements_status(element, "AXChildren")
    })
}

/// The `kAXErrorNoValue` error code for an absent AX attribute.
const AX_ERROR_NO_VALUE: i32 = -25205;

/// The decoded state of one `AXSheets` attribute read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AxSheetsState {
    /// The attribute is absent or holds an empty element array.
    Empty,
    /// The attribute holds elements or a non-array value.
    PresentOrInvalid,
    /// The attribute read failed with another AX error code.
    Error(i32),
}

/// Classify one `AXSheets` read from its status and element count.
#[must_use]
pub(crate) fn classify_sheets(status: i32, count: Option<usize>) -> AxSheetsState {
    if status == AX_ERROR_NO_VALUE {
        return AxSheetsState::Empty;
    }
    if status != AX_SUCCESS {
        return AxSheetsState::Error(status);
    }
    match count {
        None | Some(0) => AxSheetsState::Empty,
        Some(_) => AxSheetsState::PresentOrInvalid,
    }
}

/// Read the `AXSheets` attribute of `element` and classify its state.
#[must_use]
pub(crate) fn sheets_state(element: &AxElement) -> AxSheetsState {
    let (status, elements) = copy_attribute_elements_status(element, "AXSheets");
    classify_sheets(status, elements.as_ref().map(Vec::len))
}

fn element_window_id_raw(element: &AxElement) -> (i32, u32) {
    let mut window_id = 0_u32;
    // SAFETY: `element` owns a valid AXUIElement and `window_id` is a writable u32 out pointer for _AXUIElementGetWindow.
    let status = unsafe { _AXUIElementGetWindow(element.as_ptr(), &mut window_id) };
    (status, window_id)
}

/// Return the window-server id of `element`.
pub(crate) fn element_window_id(element: &AxElement) -> Result<u32, FfiError> {
    window_id_with(Some(element), element_window_id_raw)
}

/// Return the process id that owns `element`.
pub(crate) fn element_pid(element: &AxElement) -> Result<i32, FfiError> {
    get_pid_with(Some(element), |element| {
        let mut pid = 0_i32;
        // SAFETY: `element` owns a valid AXUIElement and `pid` is a writable i32 out pointer for AXUIElementGetPid.
        let status = unsafe { AXUIElementGetPid(element.as_ptr(), &mut pid) };
        (status, pid)
    })
}

/// Compare two AX elements with `CFEqual`.
#[must_use]
pub(crate) fn elements_equal(left: &AxElement, right: &AxElement) -> bool {
    // SAFETY: both handles own live retained AXUIElement CFType objects, so CFEqual may compare them.
    let equal = unsafe { CFEqual(left.as_ptr(), right.as_ptr()) };
    equal != 0
}

fn set_bool_attribute_raw(element: &AxElement, name: &str, value: bool) -> Result<(), FfiError> {
    let cf_name = CFString::from_str(name);
    let cf_value = CFBoolean::new(value);
    let raw_value = (cf_value as *const CFBoolean).cast::<c_void>();
    // SAFETY: `element` owns a valid AXUIElement, `cf_name` is a live CFString and `raw_value` is the process-lifetime CFBoolean constant.
    let status = unsafe {
        AXUIElementSetAttributeValue(
            element.as_ptr(),
            CFRetained::as_ptr(&cf_name).as_ptr().cast::<c_void>(),
            raw_value,
        )
    };
    if status == AX_SUCCESS {
        Ok(())
    } else {
        Err(FfiError::AxError(status))
    }
}

/// Read the fixed bulk attribute set for `element`.
pub(crate) fn read_bulk_attributes_raw(element: &AxElement) -> AttributeMap {
    let names: Vec<String> = BULK_ATTRIBUTE_NAMES
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    let mut map = AttributeMap::new();
    if let Some(values) = copy_attributes_raw(element, &names) {
        for (name, value) in names.iter().zip(values) {
            map.insert(name, value);
        }
    }
    map
}

/// Prime Chromium accessibility attributes on the application element.
pub(crate) fn prime_chromium_ax(pid: i32) -> Result<(), FfiError> {
    prime_chromium_ax_with(pid, create_application, set_bool_attribute_raw)
}

/// Activate `pid` without raising a window through AX attribute writes only.
pub(crate) fn activate_no_raise(pid: i32, window_id: Option<u32>) -> Result<(), FfiError> {
    activate_no_raise_with(
        pid,
        window_id,
        create_application,
        |app| copy_attribute_elements(app, "AXWindows"),
        element_window_id,
        |app| set_bool_attribute_raw(app, "AXFrontmost", true),
        |window| {
            set_bool_attribute_raw(window, "AXMain", true)?;
            set_bool_attribute_raw(window, "AXFocused", true)
        },
    )
}

/// Verify the accessibility monitor availability and application element.
pub(crate) fn acquire_monitor(pid: i32) -> Result<(), PlatformError> {
    acquire_monitor_with(accessibility_trusted(), pid, create_application)
}

/// Verify the application and requested AX window availability for readback.
pub(crate) fn readback_capture(pid: i32, window_id: Option<u32>) -> Result<(), PlatformError> {
    readback_with(
        pid,
        window_id,
        create_application,
        element_pid,
        |app| copy_attribute_elements(app, "AXWindows"),
        element_window_id,
    )
}

/// Read the AX application windows for `pid` under a messaging timeout.
pub(crate) fn copy_application_windows(
    pid: i32,
    timeout_seconds: f32,
) -> Result<Vec<RawAxWindow>, FfiError> {
    let app = create_application(pid)?;
    set_messaging_timeout(&app, timeout_seconds)?;
    let windows = copy_attribute_elements(&app, "AXWindows")?;
    let mut raw = Vec::with_capacity(windows.len());
    for window in &windows {
        let attributes = read_bulk_attributes_raw(window);
        let window_id = element_window_id(window).ok();
        raw.push(RawAxWindow::from_attribute_map(&attributes, window_id));
    }
    Ok(raw)
}

fn cg_field(dictionary: &CFDictionary, key: &str) -> Option<CgField> {
    let typed = {
        // SAFETY: CGWindowListCopyWindowInfo returns CFDictionary entries keyed by CFString with CFType values.
        unsafe { dictionary.cast_unchecked::<CFString, CFType>() }
    };
    let cf_key = CFString::from_str(key);
    let value = typed.get(&cf_key)?;
    if let Some(number) = value.downcast_ref::<CFNumber>() {
        if let Some(integer) = number.as_i64() {
            return Some(CgField::Int(integer));
        }
        return number.as_f64().map(CgField::Float);
    }
    if let Some(text) = value.downcast_ref::<CFString>() {
        return Some(CgField::String(text.to_string()));
    }
    if let Some(bounds) = value.downcast_ref::<CFDictionary>() {
        let bounds_dict = {
            // SAFETY: kCGWindowBounds is a CFDictionary keyed by CFString with numeric CFNumber values.
            unsafe { bounds.cast_unchecked::<CFString, CFType>() }
        };
        return read_cg_bounds(|bounds_key| cg_field(bounds_dict.as_opaque(), bounds_key))
            .map(CgField::Bounds);
    }
    None
}

/// Read the secure-input owner pid from one GUI session dictionary.
pub(crate) fn secure_input_pid_from_dictionary(dictionary: &CFDictionary) -> Option<i32> {
    let typed = {
        // SAFETY: the GUI session dictionary from CGSessionCopyCurrentDictionary is keyed by CFString with CFType values.
        unsafe { dictionary.cast_unchecked::<CFString, CFType>() }
    };
    let key = CFString::from_str(cu_core::record::secure_input::SECURE_INPUT_PID_KEY);
    let value = typed.get(&key)?;
    let pid = value.downcast_ref::<CFNumber>()?.as_i64()?;
    i32::try_from(pid).ok()
}

/// Read the current GUI session's secure-input owner pid.
///
/// Reads the `kCGSSessionSecureInputPID` entry of
/// `CGSessionCopyCurrentDictionary()`.
fn session_current_dictionary() -> Option<CFRetained<CFDictionary>> {
    // SAFETY: CGSessionCopyCurrentDictionary takes no arguments and returns a +1 retained CFDictionary or NULL.
    let raw = unsafe { CGSessionCopyCurrentDictionary() };
    let pointer = NonNull::new(raw.cast_mut())?.cast::<CFDictionary>();
    // SAFETY: `raw` is non-null and returned under the Create/Copy rule (+1 retain); CFRetained adopts that retain exactly once.
    let dictionary = unsafe { CFRetained::from_raw(pointer) };
    Some(dictionary)
}

#[must_use]
pub(crate) fn session_secure_input_pid() -> Option<i32> {
    let dictionary = session_current_dictionary()?;
    secure_input_pid_from_dictionary(dictionary.as_opaque())
}

/// Copy the on-screen CGWindow list into raw field records.
pub(crate) fn copy_on_screen_windows() -> Result<Vec<RawCgWindowInfo>, PlatformError> {
    let options =
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let list =
        CGWindowListCopyWindowInfo(options, kCGNullWindowID).ok_or(PlatformError::Unavailable)?;
    let mut raw = Vec::with_capacity(list.len());
    for item in typed_cf_array(&list).iter() {
        let Ok(dictionary) = item.downcast::<CFDictionary>() else {
            continue;
        };
        raw.push(raw_cg_window(|key| cg_field(dictionary.as_opaque(), key)));
    }
    Ok(raw)
}

// --- Element snapshot registry (shared cached-element lookup) --------------

/// One published snapshot metadata record.
struct SnapshotMeta {
    pid: i32,
    node_count: usize,
    published_at: Instant,
}

/// One `(index, path, handle)` snapshot entry triple.
pub(crate) type CachedEntryTriple = (i64, Option<Vec<i64>>, u64);

/// One element registry entry keyed by pid, snapshot index and stable handle.
struct RegistryEntry<H> {
    id: u64,
    pid: i32,
    index: i64,
    path: Option<Vec<i64>>,
    element: H,
}

/// One element registry keyed by `(pid, snapshot index)` and stable handles.
pub(crate) struct ElementRegistry<H> {
    next_id: u64,
    entries: Vec<RegistryEntry<H>>,
    snapshots: Vec<SnapshotMeta>,
}

impl<H: Clone> ElementRegistry<H> {
    /// Create an empty registry.
    #[must_use]
    pub(crate) const fn new() -> Self {
        Self {
            next_id: 1,
            entries: Vec::new(),
            snapshots: Vec::new(),
        }
    }

    /// Replace the snapshot entries for `pid`, deriving each node path from the
    /// captured pre-order depth sequence.
    pub(crate) fn publish_with_depths(&mut self, pid: i32, elements: &[H], depths: &[usize]) {
        let paths = snapshot_paths_from_depths(depths);
        self.publish_with_paths(pid, elements, &paths);
    }

    fn publish_with_paths(&mut self, pid: i32, elements: &[H], paths: &[Vec<i64>]) {
        self.entries.retain(|entry| entry.pid != pid);
        self.snapshots.retain(|snapshot| snapshot.pid != pid);
        for (index, element) in elements.iter().enumerate() {
            let id = self.next_id;
            self.next_id = self.next_id.saturating_add(1);
            self.entries.push(RegistryEntry {
                id,
                pid,
                index: i64::try_from(index).unwrap_or(i64::MAX),
                path: paths.get(index).cloned(),
                element: element.clone(),
            });
        }
        self.snapshots.push(SnapshotMeta {
            pid,
            node_count: elements.len(),
            published_at: Instant::now(),
        });
    }

    /// Return the stable handle for the snapshot element at `index`.
    #[must_use]
    pub(crate) fn lookup(&self, pid: i32, index: i64) -> Option<u64> {
        self.entries
            .iter()
            .find(|entry| entry.pid == pid && entry.index == index)
            .map(|entry| entry.id)
    }

    /// Return the stored child-index path for the snapshot element at `index`.
    #[must_use]
    pub(crate) fn lookup_path(&self, pid: i32, index: i64) -> Option<Vec<i64>> {
        self.entries
            .iter()
            .find(|entry| entry.pid == pid && entry.index == index)
            .and_then(|entry| entry.path.clone())
    }

    /// Return the cached snapshot node count and age in seconds for `pid`.
    #[must_use]
    pub(crate) fn snapshot_meta(&self, pid: i32, now: Instant) -> Option<(usize, f64)> {
        let snapshot = self.snapshots.iter().find(|snapshot| snapshot.pid == pid)?;
        let age = now.saturating_duration_since(snapshot.published_at);
        Some((snapshot.node_count, age.as_secs_f64()))
    }

    /// Store one live element under a fresh handle.
    pub(crate) fn intern(&mut self, element: H) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.entries.push(RegistryEntry {
            id,
            pid: i32::MIN,
            index: -1,
            path: None,
            element,
        });
        id
    }

    /// Return a clone of the element stored under `handle`.
    #[must_use]
    pub(crate) fn get(&self, handle: u64) -> Option<H> {
        self.entries
            .iter()
            .find(|entry| entry.id == handle)
            .map(|entry| entry.element.clone())
    }

    /// Return the snapshot entries for `pid` in index order, or `None` when
    /// no snapshot exists for that pid.
    #[must_use]
    pub(crate) fn entries_for_pid(&self, pid: i32) -> Option<Vec<CachedEntryTriple>> {
        self.snapshots.iter().find(|snapshot| snapshot.pid == pid)?;
        let mut entries: Vec<CachedEntryTriple> = self
            .entries
            .iter()
            .filter(|entry| entry.pid == pid)
            .map(|entry| (entry.index, entry.path.clone(), entry.id))
            .collect();
        entries.sort_by_key(|(index, _path, _id)| *index);
        Some(entries)
    }
}

/// Derive child-index paths from a depth-first pre-order depth sequence.
#[must_use]
pub(crate) fn snapshot_paths_from_depths(depths: &[usize]) -> Vec<Vec<i64>> {
    let mut paths = Vec::with_capacity(depths.len());
    let mut stack: Vec<Vec<i64>> = Vec::new();
    let mut child_counts: Vec<i64> = Vec::new();
    for depth in depths {
        if *depth == 0 {
            stack.clear();
            child_counts.clear();
            stack.push(Vec::new());
            child_counts.push(0);
            paths.push(Vec::new());
            continue;
        }
        while stack.len() < *depth {
            let child = stack
                .last()
                .map_or(0, |_parent| child_counts.last().copied().unwrap_or(0));
            let mut path = stack.last().cloned().unwrap_or_default();
            path.push(child);
            stack.push(path);
            child_counts.push(0);
        }
        stack.truncate(*depth);
        child_counts.truncate(*depth);
        let parent = stack.last().cloned().unwrap_or_default();
        let sibling = child_counts.last_mut().map_or(0, |count| {
            let seen = *count;
            *count = count.saturating_add(1);
            seen
        });
        let mut path = parent;
        path.push(sibling);
        stack.push(path.clone());
        child_counts.push(0);
        paths.push(path);
    }
    paths
}

fn snapshot_registry() -> &'static Mutex<ElementRegistry<AxElement>> {
    static REGISTRY: OnceLock<Mutex<ElementRegistry<AxElement>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(ElementRegistry::new()))
}

/// Publish the elements of one captured snapshot for cached lookup.
pub(crate) fn publish_snapshot_elements(pid: i32, elements: &[AxElement], depths: &[usize]) {
    snapshot_registry()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .publish_with_depths(pid, elements, depths);
}

/// Return the handle of the cached snapshot element at `index`.
#[must_use]
pub(crate) fn cached_element_handle(pid: i32, index: i64) -> Option<u64> {
    snapshot_registry()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .lookup(pid, index)
}

/// Return the child-index path of the cached snapshot element at `index`.
#[must_use]
pub(crate) fn cached_node_path(pid: i32, index: i64) -> Option<Vec<i64>> {
    snapshot_registry()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .lookup_path(pid, index)
}

/// One cached snapshot entry with its index, path and stable handle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CachedSnapshotEntry {
    /// The snapshot index.
    pub(crate) index: i64,
    /// The child-index path of the node.
    pub(crate) path: Option<Vec<i64>>,
    /// The stable handle of the captured element.
    pub(crate) handle: u64,
}

/// Return the cached snapshot entries for `pid` in index order.
#[must_use]
pub(crate) fn cached_snapshot_entries(pid: i32) -> Option<Vec<CachedSnapshotEntry>> {
    let entries = snapshot_registry()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entries_for_pid(pid)?;
    Some(
        entries
            .into_iter()
            .map(|(index, path, handle)| CachedSnapshotEntry {
                index,
                path,
                handle,
            })
            .collect(),
    )
}

/// Return the cached snapshot node count and age in seconds for `pid`.
#[must_use]
pub(crate) fn cached_snapshot_meta(pid: i32) -> Option<(usize, f64)> {
    snapshot_registry()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .snapshot_meta(pid, Instant::now())
}

/// Store one live element and return its handle.
pub(crate) fn intern_element(element: AxElement) -> u64 {
    snapshot_registry()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .intern(element)
}

/// Return a retained clone of the element stored under `handle`.
#[must_use]
pub(crate) fn element_by_handle(handle: u64) -> Option<AxElement> {
    snapshot_registry()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(handle)
}

/// Walk a child-index path from `root` through an injected child lookup.
///
/// # Errors
///
/// Return [`FfiError::MissingAttribute`] when a path component is negative or
/// has no child.
pub(crate) fn walk_to_path_with<H>(
    root: H,
    path: &[i64],
    child_at: impl Fn(&H, i64) -> Option<H>,
) -> Result<H, FfiError> {
    let mut current = root;
    for component in path {
        if *component < 0 {
            return Err(FfiError::MissingAttribute);
        }
        current = child_at(&current, *component).ok_or(FfiError::MissingAttribute)?;
    }
    Ok(current)
}

/// The injected operations for one fresh element resolution.
pub(crate) struct ResolveBackend<C, S, W> {
    /// Create the application element for the pid.
    pub(crate) create: C,
    /// Set the AX messaging timeout on the application element.
    pub(crate) set_timeout: S,
    /// Walk the path from the application element.
    pub(crate) walk: W,
}

/// Resolve an element through injected create, timeout and walk callbacks.
///
/// # Errors
///
/// Return the first [`FfiError`] from the create, timeout or walk step.
pub(crate) fn resolve_element_with<H, C, S, W>(
    pid: i32,
    path: &[i64],
    backend: ResolveBackend<C, S, W>,
) -> Result<H, FfiError>
where
    C: FnOnce(i32) -> Result<H, FfiError>,
    S: for<'a> FnOnce(&'a H, f32) -> Result<(), FfiError>,
    W: for<'a> FnOnce(H, &'a [i64]) -> Result<H, FfiError>,
{
    let app = (backend.create)(pid)?;
    (backend.set_timeout)(&app, RESOLVE_TIMEOUT_SECONDS)?;
    if path.is_empty() {
        return Ok(app);
    }
    (backend.walk)(app, path)
}

fn child_at_path(parent: &AxElement, index: i64) -> Option<AxElement> {
    let position = usize::try_from(index).ok()?;
    copy_children(parent).ok()?.into_iter().nth(position)
}

/// Resolve a fresh element from the live accessibility tree at `path`.
///
/// # Errors
///
/// Return [`FfiError`] when the application element cannot be created, the
/// messaging timeout fails, or the path walk fails.
pub(crate) fn resolve_element(pid: i32, path: &[i64]) -> Result<AxElement, FfiError> {
    resolve_element_with(
        pid,
        path,
        ResolveBackend {
            create: create_application,
            set_timeout: set_messaging_timeout,
            walk: |app: AxElement, target: &[i64]| walk_to_path_with(app, target, child_at_path),
        },
    )
}

/// Map an extracted CoreFoundation range to non-negative `(location, length)`.
#[must_use]
pub(crate) fn decode_cf_range(
    kind: u32,
    extracted: bool,
    location: isize,
    length: isize,
) -> Option<(usize, usize)> {
    if kind != AX_VALUE_TYPE_RANGE || !extracted {
        return None;
    }
    Some((
        usize::try_from(location).ok()?,
        usize::try_from(length).ok()?,
    ))
}

/// The injected operations for one selected-range write.
pub(crate) struct RangeWriteBackend<C, S> {
    /// Create the range value for `(location, length)`.
    pub(crate) create: C,
    /// Write the created value to the attribute.
    pub(crate) set: S,
}

/// Write an `AXSelectedTextRange` value through injected callbacks.
///
/// # Errors
///
/// Return [`FfiError::MissingAttribute`] when value creation fails, or the set
/// callback error.
pub(crate) fn set_selected_text_range_with<H, C, S>(
    location: isize,
    length: isize,
    backend: RangeWriteBackend<C, S>,
) -> Result<(), FfiError>
where
    C: FnOnce(isize, isize) -> Option<H>,
    S: for<'a> FnOnce(&'a H) -> Result<(), FfiError>,
{
    let value = (backend.create)(location, length).ok_or(FfiError::MissingAttribute)?;
    (backend.set)(&value)
}

/// Set the `AXSelectedTextRange` attribute of `element`.
///
/// # Errors
///
/// Return [`FfiError`] when the range value cannot be created or the attribute
/// write fails.
pub(crate) fn set_selected_text_range(
    element: &AxElement,
    location: isize,
    length: isize,
) -> Result<(), FfiError> {
    set_selected_text_range_with(
        location,
        length,
        RangeWriteBackend {
            create: |location, length| {
                let range = CFRange { location, length };
                // SAFETY: `range` is a live CFRange with C layout and AX_VALUE_TYPE_RANGE type code (4); AXValueCreate returns a +1 retained CFType or null.
                let raw = unsafe {
                    AXValueCreate(
                        AX_VALUE_TYPE_RANGE,
                        (&range as *const CFRange).cast::<c_void>(),
                    )
                };
                owned_cf_type_from_raw(raw)
            },
            set: |value: &CFRetained<CFType>| {
                let pointer = CFRetained::as_ptr(value).as_ptr().cast::<c_void>();
                set_cf_value_attribute(element, AX_SELECTED_TEXT_RANGE_ATTRIBUTE, pointer)
            },
        },
    )
}

/// Set the `AXValue` string attribute of `element` through injected callbacks.
///
/// # Errors
///
/// Return [`FfiError::InvalidHandle`] when `element` is absent, or the set
/// callback error.
pub(crate) fn set_ax_value_with<H>(
    element: Option<&H>,
    value: &str,
    set: impl FnOnce(&H, &str, &str) -> Result<(), FfiError>,
) -> Result<(), FfiError> {
    let element = require_handle(element)?;
    set(element, AX_VALUE_ATTRIBUTE, value)
}

/// Read the `AXValue` string of `element` through injected callbacks.
#[must_use]
pub(crate) fn read_ax_string_with<H>(
    element: Option<&H>,
    read: impl FnOnce(&H, &str) -> (i32, Option<RawValue>),
) -> Option<String> {
    let element = require_handle(element).ok()?;
    let (status, value) = read(element, AX_VALUE_ATTRIBUTE);
    if status != AX_SUCCESS {
        return None;
    }
    match value {
        Some(RawValue::String(text)) => Some(text),
        Some(_) | None => None,
    }
}

/// Set the `AXValue` string attribute of `element`.
///
/// # Errors
///
/// Return [`FfiError`] when the attribute write fails.
pub(crate) fn set_ax_value(element: &AxElement, value: &str) -> Result<(), FfiError> {
    set_ax_value_with(Some(element), value, set_string_attribute)
}

/// Read the `AXValue` string of `element`.
#[must_use]
pub(crate) fn read_ax_string(element: &AxElement) -> Option<String> {
    read_ax_string_with(Some(element), copy_attribute_raw)
}

// --- Accessibility attribute writes and hit testing -----------------------

fn set_cf_value_attribute(
    element: &AxElement,
    name: &str,
    value: *const c_void,
) -> Result<(), FfiError> {
    let cf_name = CFString::from_str(name);
    // SAFETY: `element` owns a valid AXUIElement, `cf_name` is a live CFString and `value` is a live CFType or process-lifetime CFBoolean owned by the caller for this call.
    let status = unsafe {
        AXUIElementSetAttributeValue(
            element.as_ptr(),
            CFRetained::as_ptr(&cf_name).as_ptr().cast::<c_void>(),
            value,
        )
    };
    if status == AX_SUCCESS {
        Ok(())
    } else {
        Err(FfiError::AxError(status))
    }
}

/// Set a boolean attribute on `element`.
pub(crate) fn set_bool_attribute(
    element: &AxElement,
    name: &str,
    value: bool,
) -> Result<(), FfiError> {
    let cf_value = CFBoolean::new(value);
    set_cf_value_attribute(
        element,
        name,
        (cf_value as *const CFBoolean).cast::<c_void>(),
    )
}

/// Set a string attribute on `element`.
pub(crate) fn set_string_attribute(
    element: &AxElement,
    name: &str,
    value: &str,
) -> Result<(), FfiError> {
    let cf_value = CFString::from_str(value);
    set_cf_value_attribute(
        element,
        name,
        CFRetained::as_ptr(&cf_value).as_ptr().cast::<c_void>(),
    )
}

/// Set a floating-point number attribute on `element`.
pub(crate) fn set_number_attribute(
    element: &AxElement,
    name: &str,
    value: f64,
) -> Result<(), FfiError> {
    let number = CFNumber::new_f64(value);
    set_cf_value_attribute(
        element,
        name,
        CFRetained::as_ptr(&number).as_ptr().cast::<c_void>(),
    )
}

/// Set a `CGPoint` AXValue attribute on `element`.
pub(crate) fn set_point_attribute(
    element: &AxElement,
    name: &str,
    point: [f64; 2],
) -> Result<(), FfiError> {
    let value = CGPoint {
        x: point[0],
        y: point[1],
    };
    // SAFETY: `value` is a live CGPoint and AXValueCreate reads one CGPoint for the point type code.
    let raw = unsafe {
        AXValueCreate(
            AX_VALUE_TYPE_POINT,
            (&value as *const CGPoint).cast::<c_void>(),
        )
    };
    let owned = owned_cf_type_from_raw(raw).ok_or(FfiError::MissingAttribute)?;
    set_cf_value_attribute(
        element,
        name,
        CFRetained::as_ptr(&owned).as_ptr().cast::<c_void>(),
    )
}

/// Perform one named accessibility action on `element`.
pub(crate) fn perform_action(element: &AxElement, action: &str) -> Result<(), FfiError> {
    let cf_action = CFString::from_str(action);
    // SAFETY: `element` owns a valid AXUIElement and `cf_action` is a live CFString action name.
    let status = unsafe {
        AXUIElementPerformAction(
            element.as_ptr(),
            CFRetained::as_ptr(&cf_action).as_ptr().cast::<c_void>(),
        )
    };
    if status == AX_SUCCESS {
        Ok(())
    } else {
        Err(FfiError::AxError(status))
    }
}

/// Copy the parent element of `element`.
#[must_use]
pub(crate) fn parent_element(element: &AxElement) -> Option<AxElement> {
    copy_attribute_elements(element, "AXParent")
        .ok()?
        .into_iter()
        .next()
}

/// Return whether a running application exists for `pid`.
#[must_use]
pub(crate) fn running_application_exists(pid: i32) -> bool {
    pid > 0 && NSRunningApplication::runningApplicationWithProcessIdentifier(pid).is_some()
}

/// Read the launch-date bits of one running application.
///
/// The bits are the IEEE-754 `f64` seconds-since-1970 value produced by
/// `NSRunningApplication.launchDate`.
#[must_use]
pub(crate) fn running_application_launch_date_bits(pid: i32) -> Option<u64> {
    let application = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
    let seconds = application.launchDate()?.timeIntervalSince1970();
    Some(seconds.to_bits())
}

/// Copy the application's focused UI element and its AX status code.
///
/// The element is `None` when the value is missing or the AX read fails.
#[must_use]
pub(crate) fn copy_focused_ui_element(pid: i32, timeout_seconds: f32) -> (i32, Option<AxElement>) {
    let Ok(app) = create_application(pid) else {
        return (-1, None);
    };
    if set_messaging_timeout(&app, timeout_seconds).is_err() {
        return (-1, None);
    }
    let (status, elements) = copy_attribute_elements_status(&app, FOCUSED_UI_ELEMENT_ATTRIBUTE);
    (status, elements.and_then(|mut list| list.drain(..).next()))
}

/// Walk a focused element up its parent chain to a text role.
///
/// The walk checks at most [`FOCUSED_TEXT_WALK_LIMIT`] elements and returns
/// `None` when no element carries a text role.
#[must_use]
pub(crate) fn focused_text_element_with<H: Clone>(
    focused: impl FnOnce() -> Option<H>,
    role_of: impl Fn(&H) -> Option<String>,
    parent_of: impl Fn(&H) -> Option<H>,
) -> Option<H> {
    let mut current = focused()?;
    for _ in 0..FOCUSED_TEXT_WALK_LIMIT {
        if role_of(&current).is_some_and(|role| FOCUSED_TEXT_ROLES.contains(&role.as_str())) {
            return Some(current);
        }
        current = parent_of(&current)?;
    }
    None
}

/// Return the focused text element for `pid`, when one exists.
#[must_use]
pub(crate) fn focused_text_element(pid: i32) -> Option<AxElement> {
    if !running_application_exists(pid) {
        return None;
    }
    let (status, element) = copy_focused_ui_element(pid, FOCUSED_UI_TIMEOUT_SECONDS);
    if status != AX_SUCCESS {
        return None;
    }
    let start = element?;
    focused_text_element_with(
        || Some(start),
        |element| match copy_attribute_raw(element, ROLE_ATTRIBUTE).1 {
            Some(RawValue::String(role)) => Some(role),
            Some(_) | None => None,
        },
        parent_element,
    )
}

/// Walk `element` and its ancestors up to `max_depth` for an exact role.
///
/// A zero depth returns `None` without reading the element.
#[must_use]
pub(crate) fn ancestor_or_self_with<H: Clone>(
    element: H,
    role: &str,
    max_depth: usize,
    role_of: impl Fn(&H) -> Option<String>,
    parent_of: impl Fn(&H) -> Option<H>,
) -> Option<H> {
    if max_depth == 0 {
        return None;
    }
    let mut current = element;
    for _ in 0..max_depth {
        if role_of(&current).as_deref() == Some(role) {
            return Some(current);
        }
        current = parent_of(&current)?;
    }
    None
}

/// Return `element` or its ancestor with the exact `role`.
#[must_use]
pub(crate) fn ancestor_or_self(
    element: &AxElement,
    role: &str,
    max_depth: usize,
) -> Option<AxElement> {
    ancestor_or_self_with(
        element.clone(),
        role,
        max_depth,
        |candidate| match copy_attribute_raw(candidate, ROLE_ATTRIBUTE).1 {
            Some(RawValue::String(role)) => Some(role),
            Some(_) | None => None,
        },
        parent_element,
    )
}

/// Resolve the host window id behind `element` through window ids and parents.
#[must_use]
pub(crate) fn host_window_id_with<H: Clone>(
    element: H,
    window_id_of: impl Fn(&H) -> Option<u32>,
    attribute_window: impl Fn(&H) -> Option<H>,
    parent_of: impl Fn(&H) -> Option<H>,
) -> Option<u32> {
    let mut current = element;
    for _ in 0..HOST_WINDOW_WALK_LIMIT {
        if let Some(window_id) = window_id_of(&current) {
            return Some(window_id);
        }
        if let Some(window) = attribute_window(&current) {
            if let Some(window_id) = window_id_of(&window) {
                return Some(window_id);
            }
        }
        current = parent_of(&current)?;
    }
    None
}

/// Return the host window id behind `element`, when it resolves.
#[must_use]
pub(crate) fn host_window_id(element: &AxElement) -> Option<u32> {
    host_window_id_with(
        element.clone(),
        |candidate| element_window_id(candidate).ok().filter(|id| *id != 0),
        |candidate| {
            copy_attribute_elements(candidate, AX_WINDOW_ATTRIBUTE)
                .ok()?
                .into_iter()
                .next()
        },
        parent_element,
    )
}

fn pasteboard() -> Option<Retained<AnyObject>> {
    let class = AnyClass::get(c"NSPasteboard")?;
    // SAFETY: NSPasteboard is a live Objective-C class and generalPasteboard returns the shared pasteboard singleton.
    let board: Retained<AnyObject> = unsafe { msg_send![class, generalPasteboard] };
    Some(board)
}

/// Return true when a pasteboard carries only plain text or nothing.
///
/// A board with any other type (image, file URL, rich text) is refused so a
/// restore never clears a saved non-text clipboard.
#[must_use]
pub(crate) fn pasteboard_is_plain_text_only(types: &[String]) -> bool {
    types.is_empty() || (types.len() == 1 && types[0] == PASTEBOARD_STRING_TYPE)
}

fn pasteboard_type_names(board: &AnyObject) -> Option<Vec<String>> {
    // SAFETY: `board` is the live shared NSPasteboard; `types` returns a retained NSArray of NSString pasteboard types or nil.
    let types: Option<Retained<NSArray<AnyObject>>> = unsafe { msg_send![board, types] };
    let types = types?;
    types
        .to_vec()
        .iter()
        .map(|name| nsstring_to_string(name))
        .collect()
}

/// Read the plain-text pasteboard value and its change count.
///
/// Return `None` when the board carries non-text content, so the paste path
/// refuses before writing rather than clearing a non-text clipboard later.
#[must_use]
pub(crate) fn clipboard_text_and_generation() -> Option<(Option<String>, i64)> {
    let board = pasteboard()?;
    // SAFETY: `board` is the live shared NSPasteboard and changeCount returns a plain integer.
    let change: isize = unsafe { msg_send![&*board, changeCount] };
    let types = pasteboard_type_names(&board)?;
    if !pasteboard_is_plain_text_only(&types) {
        return None;
    }
    let data_type = NSString::from_str(PASTEBOARD_STRING_TYPE);
    // SAFETY: `board` is a live NSPasteboard and `data_type` is a live NSString pasteboard type; stringForType returns a retained NSString or nil.
    let value: Option<Retained<AnyObject>> =
        unsafe { msg_send![&*board, stringForType: &*data_type] };
    let text = value.and_then(|string| nsstring_to_string(&string));
    Some((text, i64::try_from(change).ok()?))
}

/// Return the current pasteboard change count.
#[must_use]
pub(crate) fn clipboard_generation() -> Option<i64> {
    let board = pasteboard()?;
    // SAFETY: `board` is the live shared NSPasteboard and changeCount returns a plain integer.
    let change: isize = unsafe { msg_send![&*board, changeCount] };
    i64::try_from(change).ok()
}

/// Replace the pasteboard with one plain-text string and return its change count.
///
/// # Errors
///
/// Return [`PlatformError::Unavailable`] when the pasteboard cannot store the string.
pub(crate) fn clipboard_write_text(text: &str) -> Result<i64, PlatformError> {
    let board = pasteboard().ok_or(PlatformError::Unavailable)?;
    let string = NSString::from_str(text);
    let data_type = NSString::from_str(PASTEBOARD_STRING_TYPE);
    // SAFETY: `board` is the live shared NSPasteboard; clearContents returns the new change count.
    let change: isize = unsafe { msg_send![&*board, clearContents] };
    // SAFETY: `board` is a live NSPasteboard, `string` is a live NSString and `data_type` is a live pasteboard type NSString; setString:forType: returns a byte BOOL.
    let stored: bool = unsafe { msg_send![&*board, setString: &*string, forType: &*data_type] };
    if !stored {
        return Err(PlatformError::Unavailable);
    }
    i64::try_from(change).map_err(|_| PlatformError::Unavailable)
}

/// Clear the general pasteboard.
///
/// # Errors
///
/// Return [`PlatformError::Unavailable`] when the pasteboard is missing.
pub(crate) fn clipboard_clear() -> Result<(), PlatformError> {
    let board = pasteboard().ok_or(PlatformError::Unavailable)?;
    // SAFETY: `board` is the live shared NSPasteboard; clearContents returns the new change count.
    let _change: isize = unsafe { msg_send![&*board, clearContents] };
    Ok(())
}

/// Hit-test the accessibility element at one screen point for `pid`.
#[must_use]
pub(crate) fn element_at_position(pid: i32, point: [f64; 2]) -> Option<AxElement> {
    let app = create_application(pid).ok()?;
    set_messaging_timeout(&app, 0.5).ok()?;
    let mut element: *const c_void = ptr::null();
    // SAFETY: `app` owns a valid AXUIElement, the two coordinates are plain floats and `element` is a writable out pointer.
    let status = unsafe {
        AXUIElementCopyElementAtPosition(
            app.as_ptr(),
            point[0] as f32,
            point[1] as f32,
            &mut element,
        )
    };
    if status == AX_SUCCESS {
        AxElement::from_owned_raw(element)
    } else {
        None
    }
}

/// Read the frame of one AX window element as `[x, y, width, height]`.
#[must_use]
pub(crate) fn element_frame(element: &AxElement) -> Option<[f64; 4]> {
    let attributes = read_bulk_attributes_raw(element);
    if let Some(RawValue::Rect(rect)) = attributes.get("AXFrame") {
        return Some(*rect);
    }
    let position = match attributes.get("AXPosition") {
        Some(RawValue::Point(point)) => Some(*point),
        _ => None,
    }?;
    let size = match attributes.get("AXSize") {
        Some(RawValue::Size(size)) => Some(*size),
        _ => None,
    }?;
    Some([position[0], position[1], size[0], size[1]])
}

/// Copy the AX window elements of `pid` under a messaging timeout.
pub(crate) fn copy_window_elements(
    pid: i32,
    timeout_seconds: f32,
) -> Result<Vec<AxElement>, FfiError> {
    let app = create_application(pid)?;
    set_messaging_timeout(&app, timeout_seconds)?;
    copy_attribute_elements(&app, "AXWindows")
}

/// Find the AX window element whose window-server id equals `window_id`.
#[must_use]
pub(crate) fn find_window_element(
    pid: i32,
    window_id: u32,
    timeout_seconds: f32,
) -> Option<AxElement> {
    copy_window_elements(pid, timeout_seconds)
        .ok()?
        .into_iter()
        .find(|window| element_window_id(window).ok() == Some(window_id))
}

/// Read the `AXSelectedTextRange` of `element` as `(location, length)`.
#[must_use]
pub(crate) fn copy_selected_text_range(element: &AxElement) -> Option<(usize, usize)> {
    let cf_name = CFString::from_str(AX_SELECTED_TEXT_RANGE_ATTRIBUTE);
    let mut value: *const c_void = ptr::null();
    // SAFETY: `element` owns a valid AXUIElement, `cf_name` is a live CFString and `value` is a writable out pointer.
    let status = unsafe {
        AXUIElementCopyAttributeValue(
            element.as_ptr(),
            CFRetained::as_ptr(&cf_name).as_ptr().cast::<c_void>(),
            &mut value,
        )
    };
    if status != AX_SUCCESS || value.is_null() {
        return None;
    }
    let owned = owned_cf_type_from_raw(value)?;
    let raw = CFRetained::as_ptr(&owned).as_ptr().cast::<c_void>();
    // SAFETY: `owned` is a live CFType copied from the attribute; AXValueGetType returns its type code without dereferencing other pointers.
    let kind = unsafe { AXValueGetType(raw) };
    let mut range = CFRange {
        location: 0,
        length: 0,
    };
    // SAFETY: `raw` is a live CFType and `range` is a writable CFRange matching the range type code (4).
    let extracted = unsafe {
        AXValueGetValue(
            raw,
            AX_VALUE_TYPE_RANGE,
            (&mut range as *mut CFRange).cast::<c_void>(),
        )
    };
    decode_cf_range(kind, extracted == CF_TRUE, range.location, range.length)
}

/// The CoreFoundation range layout used by `AXSelectedTextRange`.
#[repr(C)]
struct CFRange {
    location: isize,
    length: isize,
}

// --- Keyboard event steps and Unicode text posting ------------------------

/// One step of the key press event sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyPressStep {
    /// A flags-changed event carrying `flags`.
    FlagsChanged(u64),
    /// A key-down keyboard event.
    KeyDown,
    /// A key-up keyboard event.
    KeyUp,
    /// A flags-restore event carrying the current HID source flags.
    FlagsRestore,
}

/// Build the documented key press event steps for one key press.
#[must_use]
pub(crate) fn key_press_event_steps(flags: u64, flagswrap: bool) -> Vec<KeyPressStep> {
    if flags == 0 && !flagswrap {
        return vec![KeyPressStep::KeyDown, KeyPressStep::KeyUp];
    }
    vec![
        KeyPressStep::FlagsChanged(flags),
        KeyPressStep::KeyDown,
        KeyPressStep::KeyUp,
        KeyPressStep::FlagsRestore,
    ]
}

type CreateKeyFn<H> = dyn Fn(u16, bool) -> Option<H>;
type CreateEventFn<H> = dyn Fn() -> Option<H>;
type SetTypeFn<H> = dyn Fn(&H, u32);
type SetFlagsFn<H> = dyn Fn(&H, u64);
type SourceFlagsFn = dyn Fn() -> u64;
type PostEventFn<H> = dyn Fn(i32, &H);

/// The injected event operations for one key press sequence.
pub(crate) struct KeyPressBackend<H> {
    /// Create one keyboard event for the keycode and down flag.
    pub(crate) create_key: Box<CreateKeyFn<H>>,
    /// Create one generic event for a flags-changed or flags-restore step.
    pub(crate) create_event: Box<CreateEventFn<H>>,
    /// Set the event type.
    pub(crate) set_type: Box<SetTypeFn<H>>,
    /// Set the event flags.
    pub(crate) set_flags: Box<SetFlagsFn<H>>,
    /// Read the current HID source flags.
    pub(crate) source_flags: Box<SourceFlagsFn>,
    /// Post one event to the target pid.
    pub(crate) post: Box<PostEventFn<H>>,
}

/// Deliver one key press sequence through injected event callbacks.
///
/// # Errors
///
/// Return [`PostError::EventCreationFailed`] when an event cannot be created.
pub(crate) fn deliver_key_press_with<H>(
    pid: i32,
    keycode: u16,
    flags: u64,
    flagswrap: bool,
    backend: &KeyPressBackend<H>,
) -> Result<(), PostError> {
    for step in key_press_event_steps(flags, flagswrap) {
        let event = match step {
            KeyPressStep::KeyDown | KeyPressStep::KeyUp => {
                let event = (backend.create_key)(keycode, step == KeyPressStep::KeyDown)
                    .ok_or(PostError::EventCreationFailed)?;
                if flags != 0 {
                    (backend.set_flags)(&event, flags);
                }
                event
            }
            KeyPressStep::FlagsChanged(value) => {
                let event = (backend.create_event)().ok_or(PostError::EventCreationFailed)?;
                (backend.set_type)(&event, CG_EVENT_FLAGS_CHANGED_TYPE);
                (backend.set_flags)(&event, value);
                event
            }
            KeyPressStep::FlagsRestore => {
                let event = (backend.create_event)().ok_or(PostError::EventCreationFailed)?;
                (backend.set_type)(&event, CG_EVENT_FLAGS_CHANGED_TYPE);
                let current = (backend.source_flags)();
                (backend.set_flags)(&event, current);
                event
            }
        };
        (backend.post)(pid, &event);
    }
    Ok(())
}

/// Create a keyboard event with one event source.
fn create_key_event_with_source(
    source: *const c_void,
    code: u16,
    key_down: bool,
) -> Option<CgEvent> {
    // SAFETY: `source` is a live CGEventSource (or null) and `code`/`key_down` are plain values; CGEventCreateKeyboardEvent returns one +1 event or null.
    let raw = unsafe { CGEventCreateKeyboardEvent(source, code, u8::from(key_down)) };
    CgEvent::from_raw(raw)
}

/// Post one key press to `pid` using the documented event steps.
///
/// # Errors
///
/// Return [`PostError::EventCreationFailed`] when the event source or an event cannot be created.
pub(crate) fn post_key_press(pid: i32, keycode: u16, flags: u64) -> Result<(), PostError> {
    let flagswrap = cu_core::config::env_value("ANTON_CU_KEY_FLAGSWRAP").as_deref() == Some("1");
    let source_raw = {
        // SAFETY: CGEventSourceCreate accepts the HID system state index and returns a +1 event source or null.
        unsafe { CGEventSourceCreate(CG_EVENT_SOURCE_STATE_HID) }
    };
    let source = owned_cf_type_from_raw(source_raw).ok_or(PostError::EventCreationFailed)?;
    let source_ptr = CFRetained::as_ptr(&source).as_ptr().cast::<c_void>();
    let backend = KeyPressBackend {
        create_key: Box::new(move |code, down| {
            create_key_event_with_source(source_ptr, code, down)
        }),
        create_event: Box::new(move || {
            // SAFETY: `source_ptr` stays live for the whole delivery and CGEventCreate returns one +1 event or null.
            CgEvent::from_raw(unsafe { CGEventCreate(source_ptr) })
        }),
        set_type: Box::new(|event, event_type| {
            // SAFETY: `event` is a live CoreGraphics event and `event_type` is a plain event type code.
            unsafe { CGEventSetType(event.as_ptr(), event_type) };
        }),
        set_flags: Box::new(set_event_flags),
        source_flags: Box::new(|| {
            // SAFETY: CGEventSourceFlagsState accepts the HID state index and dereferences no pointer.
            unsafe { CGEventSourceFlagsState(CG_EVENT_SOURCE_STATE_HID) }
        }),
        post: Box::new(post_event_to_pid_raw),
    };
    deliver_key_press_with(pid, keycode, flags, flagswrap, &backend)
}

/// Post literal Unicode text to `pid` as a key-down then key-up pair carrying
/// the UTF-16 units through `CGEventKeyboardSetUnicodeString`.
///
/// # Errors
///
/// Return [`PostError::EventCreationFailed`] when the event source or an event cannot be created.
pub(crate) fn post_unicode_text(pid: i32, text: &str) -> Result<(), PostError> {
    if text.is_empty() {
        return Ok(());
    }
    let source_raw = {
        // SAFETY: CGEventSourceCreate accepts the HID system state index and returns a +1 event source or null.
        unsafe { CGEventSourceCreate(CG_EVENT_SOURCE_STATE_HID) }
    };
    let source = owned_cf_type_from_raw(source_raw).ok_or(PostError::EventCreationFailed)?;
    let source_ptr = CFRetained::as_ptr(&source).as_ptr().cast::<c_void>();
    let units: Vec<u16> = text.encode_utf16().collect();
    for key_down in [true, false] {
        let event = create_key_event_with_source(source_ptr, 0, key_down)
            .ok_or(PostError::EventCreationFailed)?;
        // SAFETY: `event` is a live CoreGraphics keyboard event and `units` is a contiguous UTF-16 buffer valid for the call.
        unsafe { CGEventKeyboardSetUnicodeString(event.as_ptr(), units.len(), units.as_ptr()) };
        post_event_to_pid_raw(pid, &event);
    }
    Ok(())
}

// --- Scroll wheel events and display bounds -------------------------------

/// The CoreGraphics scroll wheel event fields for one scroll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ScrollWheelSpec {
    /// The scroll unit code (0 pixel, 1 line).
    pub(crate) units: u32,
    /// The wheel count (1 or 2).
    pub(crate) wheel_count: u32,
    /// The vertical delta.
    pub(crate) wheel1: i32,
    /// The horizontal delta.
    pub(crate) wheel2: i32,
}

/// Multiply two i32 values with saturation.
#[must_use]
pub(crate) fn saturating_mul_i32(left: i32, right: i32) -> i32 {
    let product = i64::from(left) * i64::from(right);
    i32::try_from(product).unwrap_or(if product < 0 { i32::MIN } else { i32::MAX })
}

/// Build the scroll wheel event specification from the deltas and environment.
#[must_use]
pub(crate) fn scroll_wheel_spec(
    dy: i32,
    dx: i32,
    pixel_deltas: bool,
    pixel_env: Option<&str>,
    pixels_per_line_env: Option<&str>,
) -> ScrollWheelSpec {
    if pixel_deltas {
        return ScrollWheelSpec {
            units: 0,
            wheel_count: if dx != 0 { 2 } else { 1 },
            wheel1: dy,
            wheel2: dx,
        };
    }
    if pixel_env == Some("0") {
        return ScrollWheelSpec {
            units: 1,
            wheel_count: 2,
            wheel1: dy,
            wheel2: dx,
        };
    }
    let pixels_per_line = pixels_per_line_env
        .and_then(|raw| raw.parse::<i32>().ok())
        .unwrap_or(10);
    ScrollWheelSpec {
        units: 0,
        wheel_count: 2,
        wheel1: saturating_mul_i32(dy, pixels_per_line),
        wheel2: saturating_mul_i32(dx, pixels_per_line),
    }
}

/// The CoreGraphics field carrying the target Unix process id.
const CG_EVENT_TARGET_PID_FIELD: u32 = 40;

/// The CoreGraphics field carrying the target window number.
const CG_EVENT_TARGET_WINDOW_FIELD: u32 = 0x33;

/// The CoreGraphics routing marker field set on stamped input events.
const CG_EVENT_ROUTING_MARKER_FIELD: u32 = 0x3a;

/// The CoreGraphics HID source lineage field.
const CG_EVENT_HID_LINEAGE_FIELD: u32 = 0x2d;

/// One resolved scroll target carried through the scroll event spec.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ScrollEventTarget {
    /// The target process id stamped on the event.
    pub(crate) pid: i32,
    /// The target window id stamped on the event.
    pub(crate) window_id: u32,
    /// The resolved screen point stamped as the event location.
    pub(crate) screen_point: [f64; 2],
}

/// Return the integer `(field, value)` pairs stamped on one scroll event.
#[must_use]
pub(crate) fn scroll_event_fields(target: &ScrollEventTarget) -> [(u32, i64); 4] {
    [
        (CG_EVENT_TARGET_PID_FIELD, i64::from(target.pid)),
        (CG_EVENT_TARGET_WINDOW_FIELD, i64::from(target.window_id)),
        (CG_EVENT_ROUTING_MARKER_FIELD, 1),
        (CG_EVENT_HID_LINEAGE_FIELD, 1),
    ]
}

fn stamp_scroll_event(event: &CgEvent, target: &ScrollEventTarget) {
    // SAFETY: `event` owns a live CGEventRef and the location is a plain CGPoint value; CGEventSetLocation mutates only that event.
    unsafe {
        CGEventSetLocation(
            event.as_ptr(),
            CGPoint {
                x: target.screen_point[0],
                y: target.screen_point[1],
            },
        );
    }
    for (field, value) in scroll_event_fields(target) {
        // SAFETY: `event` owns a live CGEventRef and `field`/`value` are plain integers; CGEventSetIntegerValueField mutates only that event.
        unsafe { CGEventSetIntegerValueField(event.as_ptr(), field, value) };
    }
}

/// Build one scroll wheel event with the resolved environment and optional stamp.
fn create_scroll_event_with_env(
    dy: i32,
    dx: i32,
    pixel_deltas: bool,
    pixel_env: Option<&str>,
    per_line_env: Option<&str>,
    target: Option<&ScrollEventTarget>,
) -> Result<CgEvent, PostError> {
    if dy == 0 && dx == 0 {
        return Err(PostError::EventCreationFailed);
    }
    let spec = scroll_wheel_spec(dy, dx, pixel_deltas, pixel_env, per_line_env);
    let source_raw = {
        // SAFETY: CGEventSourceCreate accepts the HID system state index and returns a +1 event source or null.
        unsafe { CGEventSourceCreate(CG_EVENT_SOURCE_STATE_HID) }
    };
    let source = owned_cf_type_from_raw(source_raw).ok_or(PostError::EventCreationFailed)?;
    let source_ptr = CFRetained::as_ptr(&source).as_ptr().cast::<c_void>();
    let raw = {
        // SAFETY: `source_ptr` is a live event source and the wheel fields are plain values; CGEventCreateScrollWheelEvent2 returns one +1 event or null.
        unsafe {
            CGEventCreateScrollWheelEvent2(
                source_ptr,
                spec.units,
                spec.wheel_count,
                spec.wheel1,
                spec.wheel2,
                0,
            )
        }
    };
    let event = CgEvent::from_raw(raw).ok_or(PostError::EventCreationFailed)?;
    if let Some(target) = target {
        stamp_scroll_event(&event, target);
    }
    Ok(event)
}

/// Create and post one scroll wheel event to `pid`.
///
/// # Errors
///
/// Return [`PostError::EventCreationFailed`] for zero deltas or when the event source or event cannot be created.
pub(crate) fn post_scroll_event(
    pid: i32,
    dy: i32,
    dx: i32,
    pixel_deltas: bool,
    target: Option<ScrollEventTarget>,
) -> Result<(), PostError> {
    let pixel_env = cu_core::config::env_value("ANTON_CU_SCROLL_PIXEL");
    let per_line_env = cu_core::config::env_value("ANTON_CU_SCROLL_PIXELS_PER_LINE");
    let event = create_scroll_event_with_env(
        dy,
        dx,
        pixel_deltas,
        pixel_env.as_deref(),
        per_line_env.as_deref(),
        target.as_ref(),
    )?;
    post_event_to_pid_raw(pid, &event);
    Ok(())
}

#[cfg(test)]
fn scroll_event_location(event: &CgEvent) -> [f64; 2] {
    // SAFETY: `event` owns a live CoreGraphics event; CGEventGetLocation reads its location without retaining it.
    let point = unsafe { CGEventGetLocation(event.as_ptr()) };
    [point.x, point.y]
}

#[cfg(test)]
fn scroll_event_integer_field(event: &CgEvent, field: u32) -> i64 {
    // SAFETY: `event` owns a live CoreGraphics event; CGEventGetIntegerValueField reads one integer field without retaining it.
    unsafe { CGEventGetIntegerValueField(event.as_ptr(), field) }
}

/// Return the ids of every online display.
#[must_use]
pub(crate) fn online_displays() -> Vec<u32> {
    let mut displays = [0_u32; 16];
    let mut count = 0_u32;
    // SAFETY: `displays` is a writable 16-element u32 buffer and `count` is a writable u32 out pointer; the cap matches the buffer length.
    let status = unsafe { CGGetOnlineDisplayList(16, displays.as_mut_ptr(), &mut count) };
    if status != 0 {
        return Vec::new();
    }
    let count = usize::try_from(count).unwrap_or(0).min(displays.len());
    displays[..count].to_vec()
}

/// Return the bounds of one display as `[x, y, width, height]`.
#[must_use]
pub(crate) fn display_bounds(display: u32) -> [f64; 4] {
    // SAFETY: CGDisplayBounds accepts any display id and returns a CGRect by value without dereferencing pointers.
    let rect = unsafe { CGDisplayBounds(display) };
    [
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
    ]
}

/// Return the online display containing `point`, when any.
#[must_use]
pub(crate) fn display_at_point(point: [f64; 2]) -> Option<u32> {
    let mut display = 0_u32;
    let mut count = 0_u32;
    // SAFETY: `point` is passed by value and `display`/`count` are writable out pointers for one display id.
    let status = unsafe {
        CGGetDisplaysWithPoint(
            CGPoint {
                x: point[0],
                y: point[1],
            },
            1,
            &mut display,
            &mut count,
        )
    };
    if status == 0 && count > 0 {
        Some(display)
    } else {
        None
    }
}

// --- ScreenCaptureKit and ImageIO capture bindings ------------------------

/// The completion timeout for ScreenCaptureKit callbacks.
const CAPTURE_COMPLETION_TIMEOUT: Duration = Duration::from_secs(10);

/// The CoreGraphics RGBA bitmap info (alpha premultiplied last).
const RGBA_BITMAP_INFO: u32 = 1;

/// The CoreGraphics high interpolation quality.
const CG_INTERPOLATION_HIGH: i32 = 3;

/// The number of channels in one RGBA pixel.
const RGBA_CHANNELS: usize = 4;

/// The RGBA pixels captured from ScreenCaptureKit.
pub(crate) struct CapturedPixels {
    /// The pixel width.
    pub(crate) width: u32,
    /// The pixel height.
    pub(crate) height: u32,
    /// The row-major RGBA pixel bytes.
    pub(crate) pixels: Vec<u8>,
}

struct ShareableWindowHandle {
    object: Retained<AnyObject>,
    window_id: u32,
    pid: i32,
    bundle_id: Option<String>,
    frame: Bounds,
}

struct ShareableDisplayHandle {
    object: Retained<AnyObject>,
    display_id: u32,
    frame: Bounds,
    backing_scale: f64,
}

/// A parsed shareable-content snapshot that also holds the live SCK objects.
pub(crate) struct SystemShareableContent {
    windows: Vec<ShareableWindowHandle>,
    displays: Vec<ShareableDisplayHandle>,
}

impl SystemShareableContent {
    /// Convert the live handles into the pure shareable-content snapshot.
    #[must_use]
    pub(crate) fn snapshot(&self) -> ShareableContent {
        ShareableContent {
            windows: self
                .windows
                .iter()
                .map(|window| ShareableWindow {
                    window_id: window.window_id,
                    pid: window.pid,
                    bundle_id: window.bundle_id.clone(),
                    frame: window.frame,
                })
                .collect(),
            displays: self
                .displays
                .iter()
                .map(|display| ShareableDisplay {
                    display_id: display.display_id,
                    frame: display.frame,
                    backing_scale: display.backing_scale,
                })
                .collect(),
        }
    }

    /// Capture one image with the selected content filter and configuration.
    pub(crate) fn capture_image(
        &self,
        filter: &FilterSpec,
        configuration: &StreamConfiguration,
    ) -> Result<CapturedPixels, CaptureError> {
        let content_filter = self.build_filter(filter)?;
        let stream_config = build_stream_configuration(configuration)?;
        capture_screenshot_image(&content_filter, &stream_config)
    }

    fn window(&self, index: usize) -> Result<&ShareableWindowHandle, CaptureError> {
        self.windows
            .get(index)
            .ok_or_else(|| capture_message("window not found"))
    }

    fn display(&self, index: usize) -> Result<&ShareableDisplayHandle, CaptureError> {
        self.displays
            .get(index)
            .ok_or_else(|| capture_message("no display"))
    }

    fn window_array(
        &self,
        indices: &[usize],
    ) -> Result<Retained<NSArray<AnyObject>>, CaptureError> {
        let mut refs = Vec::with_capacity(indices.len());
        for index in indices {
            let window = self.window(*index)?;
            refs.push(&*window.object);
        }
        Ok(NSArray::from_slice(&refs))
    }

    fn build_filter(&self, spec: &FilterSpec) -> Result<Retained<AnyObject>, CaptureError> {
        let class = AnyClass::get(c"SCContentFilter")
            .ok_or_else(|| capture_message("ScreenCaptureKit is unavailable"))?;
        let allocated: Allocated<AnyObject> = alloc_object(class);
        let filter: Option<Retained<AnyObject>> = match spec {
            FilterSpec::Window { index } => {
                let window = self.window(*index)?;
                // SAFETY: `allocated` is a live SCContentFilter allocation; `window.object` is a retained SCWindow from the same shareable content; init takes ownership of the allocation and returns a retained filter or nil.
                unsafe { msg_send![allocated, initWithDesktopIndependentWindow: &*window.object] }
            }
            FilterSpec::DisplayIncluding { display, windows } => {
                let display = self.display(*display)?;
                let array = self.window_array(windows)?;
                // SAFETY: `allocated` is a live SCContentFilter allocation; `display.object` is a retained SCDisplay and `array` is a live NSArray of retained SCWindows; init takes ownership of the allocation and returns a retained filter or nil.
                unsafe {
                    msg_send![
                        allocated,
                        initWithDisplay: &*display.object,
                        includingWindows: &*array
                    ]
                }
            }
            FilterSpec::DisplayExcluding { display, excluded } => {
                let display = self.display(*display)?;
                let array = self.window_array(excluded)?;
                // SAFETY: `allocated` is a live SCContentFilter allocation; `display.object` is a retained SCDisplay and `array` is a live NSArray of retained SCWindows; init takes ownership of the allocation and returns a retained filter or nil.
                unsafe {
                    msg_send![
                        allocated,
                        initWithDisplay: &*display.object,
                        excludingWindows: &*array
                    ]
                }
            }
        };
        filter.ok_or_else(|| capture_message("failed to create the content filter"))
    }
}

fn capture_message(message: &str) -> CaptureError {
    CaptureError::Message(message.to_owned())
}

fn alloc_object(class: &AnyClass) -> Allocated<AnyObject> {
    // SAFETY: `class` is a live Objective-C class; +alloc returns a +1 allocated instance of it.
    unsafe { msg_send![class, alloc] }
}

/// Fetch shareable content with the recovered query booleans.
pub(crate) fn fetch_shareable_content() -> Result<SystemShareableContent, CaptureError> {
    query_content(request_shareable_content)
}

fn request_shareable_content(
    exclude_desktop: bool,
    on_screen_only: bool,
) -> Result<SystemShareableContent, CaptureError> {
    let class = AnyClass::get(c"SCShareableContent")
        .ok_or_else(|| capture_message("ScreenCaptureKit is unavailable"))?;
    let (sender, receiver) = mpsc::sync_channel(1);
    let block = RcBlock::new(move |content: *mut AnyObject, error: *mut AnyObject| {
        send_completion(&sender, completion_outcome(content, error));
    });
    let handler: &Block<dyn Fn(*mut AnyObject, *mut AnyObject)> = &block;
    // SAFETY: `class` is the SCShareableContent class; the two booleans match the BOOL arguments; `handler` is a live stack-owned block that the class method copies before returning.
    let _: () = unsafe {
        msg_send![
            class,
            getShareableContentExcludingDesktopWindows: exclude_desktop,
            onScreenWindowsOnly: on_screen_only,
            completionHandler: handler
        ]
    };
    let outcome = recv_with_timeout(&receiver, CAPTURE_COMPLETION_TIMEOUT)?;
    match outcome {
        Ok(content) => parse_shareable_content(content),
        Err(error) => Err(capture_error_from_nserror(error)),
    }
}

/// Send a completion value, dropping it on the caller thread when the receiver
/// has already gone away after a timeout.
fn send_completion<T>(sender: &SyncSender<T>, value: T) {
    if let Err(error) = sender.send(value) {
        drop(error.0);
    }
}

/// One retained Objective-C object that releases itself when dropped.
struct CompletionObject {
    object: Option<Retained<AnyObject>>,
}

// SAFETY: The wrapper owns one retained Objective-C object and moves that sole
// ownership through the channel; drop releases the retain on whichever thread
// receives or discards the value, and no shared reference crosses threads.
unsafe impl Send for CompletionObject {}

impl CompletionObject {
    fn retain(ptr: *mut AnyObject) -> Self {
        let object = if ptr.is_null() {
            None
        } else {
            // SAFETY: `ptr` is a non-null live Objective-C object passed to the completion block; Retained::retain extends its lifetime until the wrapper drops.
            unsafe { Retained::retain(ptr) }
        };
        Self { object }
    }

    fn into_inner(self) -> Option<Retained<AnyObject>> {
        self.object
    }
}

fn completion_outcome(
    content: *mut AnyObject,
    error: *mut AnyObject,
) -> Result<CompletionObject, CompletionObject> {
    if !error.is_null() {
        Err(CompletionObject::retain(error))
    } else {
        Ok(CompletionObject::retain(content))
    }
}

fn retain_cgimage(image: *mut c_void) -> Option<CgImage> {
    if image.is_null() {
        return None;
    }
    // SAFETY: `image` is a non-null CGImageRef passed to the completion block; CGImageRetain returns the same live image with one more retain until CgImage drops.
    let retained = unsafe { CGImageRetain(image.cast_const()) };
    CgImage::from_owned(retained)
}

fn nsstring_to_string(text: &AnyObject) -> Option<String> {
    // SAFETY: `text` is a live NSString object; UTF8String returns its NUL-terminated UTF-8 buffer or null.
    let utf8: *const c_char = unsafe { msg_send![text, UTF8String] };
    if utf8.is_null() {
        return None;
    }
    // SAFETY: UTF8String returns a NUL-terminated C string valid for the lifetime of the NSString; the string is copied immediately.
    let text = unsafe { CStr::from_ptr(utf8) };
    text.to_str().ok().map(ToOwned::to_owned)
}

fn parse_shareable_content(
    completion: CompletionObject,
) -> Result<SystemShareableContent, CaptureError> {
    let content = completion
        .into_inner()
        .ok_or_else(|| capture_message("screen capture returned no shareable content"))?;
    // SAFETY: `content` is a live SCShareableContent object; `windows` returns a retained NSArray of SCWindow objects.
    let windows: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*content, windows] };
    // SAFETY: `content` is a live SCShareableContent object; `displays` returns a retained NSArray of SCDisplay objects.
    let displays: Retained<NSArray<AnyObject>> = unsafe { msg_send![&*content, displays] };
    let mut parsed_windows = Vec::new();
    for window in windows.to_vec() {
        parsed_windows.push(parse_window(window)?);
    }
    let mut parsed_displays = Vec::new();
    for display in displays.to_vec() {
        parsed_displays.push(parse_display(display)?);
    }
    Ok(SystemShareableContent {
        windows: parsed_windows,
        displays: parsed_displays,
    })
}

fn parse_window(window: Retained<AnyObject>) -> Result<ShareableWindowHandle, CaptureError> {
    // SAFETY: `window` is a live SCWindow object; `windowID` returns its CGWindowID.
    let window_id: u32 = unsafe { msg_send![&*window, windowID] };
    // SAFETY: `window` is a live SCWindow object; `frame` returns its screen-point rectangle.
    let frame: CGRect = unsafe { msg_send![&*window, frame] };
    // SAFETY: `window` is a live SCWindow object; `owningApplication` returns a retained SCRunningApplication or nil.
    let owning: Option<Retained<AnyObject>> = unsafe { msg_send![&*window, owningApplication] };
    let (pid, bundle_id) = match owning {
        Some(application) => {
            // SAFETY: `application` is a live SCRunningApplication object; `processID` returns its pid_t.
            let pid: i32 = unsafe { msg_send![&*application, processID] };
            // SAFETY: `application` is a live SCRunningApplication object; `bundleIdentifier` returns its NSString.
            let bundle: Option<Retained<AnyObject>> =
                unsafe { msg_send![&*application, bundleIdentifier] };
            (pid, bundle.and_then(|text| nsstring_to_string(&text)))
        }
        None => (0, None),
    };
    Ok(ShareableWindowHandle {
        object: window,
        window_id,
        pid,
        bundle_id,
        frame: bounds_from_cg_rect(frame),
    })
}

fn parse_display(display: Retained<AnyObject>) -> Result<ShareableDisplayHandle, CaptureError> {
    // SAFETY: `display` is a live SCDisplay object; `displayID` returns its CGDirectDisplayID.
    let display_id: u32 = unsafe { msg_send![&*display, displayID] };
    // SAFETY: `display` is a live SCDisplay object; `frame` returns its screen-point rectangle.
    let frame: CGRect = unsafe { msg_send![&*display, frame] };
    // SAFETY: `CGDisplayPixelsWide` accepts any CGDirectDisplayID and returns the pixel width or zero.
    let pixels_wide = unsafe { CGDisplayPixelsWide(display_id) };
    // SAFETY: `CGDisplayPixelsHigh` accepts any CGDirectDisplayID and returns the pixel height or zero.
    let pixels_high = unsafe { CGDisplayPixelsHigh(display_id) };
    let bounds = bounds_from_cg_rect(frame);
    Ok(ShareableDisplayHandle {
        object: display,
        display_id,
        frame: bounds,
        backing_scale: backing_scale_from_pixels(pixels_wide, pixels_high, bounds),
    })
}

fn bounds_from_cg_rect(rect: CGRect) -> Bounds {
    Bounds {
        x: rect.origin.x,
        y: rect.origin.y,
        width: rect.size.width,
        height: rect.size.height,
    }
}

fn cg_rect_from_bounds(bounds: Bounds) -> CGRect {
    CGRect {
        origin: CGPoint {
            x: bounds.x,
            y: bounds.y,
        },
        size: CGSize {
            width: bounds.width,
            height: bounds.height,
        },
    }
}

fn backing_scale_from_pixels(pixels_wide: usize, pixels_high: usize, frame: Bounds) -> f64 {
    let scale_x = if frame.width > 0.0 {
        pixels_wide as f64 / frame.width
    } else {
        0.0
    };
    let scale_y = if frame.height > 0.0 {
        pixels_high as f64 / frame.height
    } else {
        0.0
    };
    if scale_x > 0.0 && scale_y > 0.0 {
        scale_x.min(scale_y)
    } else {
        1.0
    }
}

fn build_stream_configuration(
    config: &StreamConfiguration,
) -> Result<Retained<AnyObject>, CaptureError> {
    let class = AnyClass::get(c"SCStreamConfiguration")
        .ok_or_else(|| capture_message("ScreenCaptureKit is unavailable"))?;
    let allocated: Allocated<AnyObject> = alloc_object(class);
    // SAFETY: `allocated` is a live SCStreamConfiguration allocation; init takes ownership and returns a retained instance or nil.
    let object: Option<Retained<AnyObject>> = unsafe { msg_send![allocated, init] };
    let object =
        object.ok_or_else(|| capture_message("failed to create the stream configuration"))?;
    let width =
        isize::try_from(config.width).map_err(|_| capture_message("invalid capture geometry"))?;
    let height =
        isize::try_from(config.height).map_err(|_| capture_message("invalid capture geometry"))?;
    // SAFETY: `object` is a live SCStreamConfiguration; `setWidth:` takes an NSInteger.
    let _: () = unsafe { msg_send![&*object, setWidth: width] };
    // SAFETY: `object` is a live SCStreamConfiguration; `setHeight:` takes an NSInteger.
    let _: () = unsafe { msg_send![&*object, setHeight: height] };
    // SAFETY: `object` is a live SCStreamConfiguration; `setShowsCursor:` takes a BOOL.
    let _: () = unsafe { msg_send![&*object, setShowsCursor: config.shows_cursor] };
    // SAFETY: `object` is a live SCStreamConfiguration; `setIgnoreShadowsSingleWindow:` takes a BOOL.
    let _: () = unsafe {
        msg_send![&*object, setIgnoreShadowsSingleWindow: config.ignore_shadows_single_window]
    };
    // SAFETY: `object` is a live SCStreamConfiguration; `setIgnoreShadowsDisplay:` takes a BOOL.
    let _: () =
        unsafe { msg_send![&*object, setIgnoreShadowsDisplay: config.ignore_shadows_display] };
    if let Some(rect) = config.source_rect {
        // SAFETY: `object` is a live SCStreamConfiguration; `setSourceRect:` takes a CGRect by value.
        let _: () = unsafe { msg_send![&*object, setSourceRect: cg_rect_from_bounds(rect)] };
    }
    Ok(object)
}

fn capture_screenshot_image(
    content_filter: &Retained<AnyObject>,
    configuration: &Retained<AnyObject>,
) -> Result<CapturedPixels, CaptureError> {
    let class = AnyClass::get(c"SCScreenshotManager")
        .ok_or_else(|| capture_message("ScreenCaptureKit is unavailable"))?;
    let (sender, receiver) = mpsc::sync_channel(1);
    let block = RcBlock::new(move |image: *mut AnyObject, error: *mut AnyObject| {
        let outcome = if error.is_null() {
            Ok(retain_cgimage(image.cast::<c_void>()))
        } else {
            Err(CompletionObject::retain(error))
        };
        send_completion(&sender, outcome);
    });
    let handler: &Block<dyn Fn(*mut AnyObject, *mut AnyObject)> = &block;
    // SAFETY: `class` is the SCScreenshotManager class; the filter and configuration are live retained SCK objects; `handler` is a live block that the class method copies before returning.
    let _: () = unsafe {
        msg_send![
            class,
            captureImageWithFilter: &**content_filter,
            configuration: &**configuration,
            completionHandler: handler
        ]
    };
    let outcome = recv_with_timeout(&receiver, CAPTURE_COMPLETION_TIMEOUT)?;
    match outcome {
        Ok(image) => {
            let image = image.ok_or_else(|| capture_message("screen capture returned no image"))?;
            image_to_rgba(&image)
        }
        Err(error) => Err(capture_error_from_nserror(error)),
    }
}

fn capture_error_from_nserror(completion: CompletionObject) -> CaptureError {
    let Some(error) = completion.into_inner() else {
        return capture_message("screen capture returned no image");
    };
    // SAFETY: `error` is a live NSError object; `description` returns its retained NSString description.
    let description: Option<Retained<AnyObject>> = unsafe { msg_send![&*error, description] };
    let text = description
        .and_then(|text| nsstring_to_string(&text))
        .unwrap_or_else(|| "screen capture failed".to_owned());
    CaptureError::Message(text)
}

fn recv_with_timeout<T>(receiver: &Receiver<T>, timeout: Duration) -> Result<T, CaptureError> {
    let deadline = Instant::now()
        .checked_add(timeout)
        .ok_or_else(|| capture_message("screen capture timed out"))?;
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err(capture_message("screen capture timed out"));
    }
    receiver
        .recv_timeout(remaining)
        .map_err(|error| match error {
            RecvTimeoutError::Timeout => capture_message("screen capture timed out"),
            RecvTimeoutError::Disconnected => {
                capture_message("screen capture callback disconnected")
            }
        })
}

struct CgImage(*const c_void);

// SAFETY: CgImage owns one +1 CGImage retain and moves that sole ownership to
// the receiving thread; CGImage retain/release and immutable image reads are
// thread-safe and no shared reference crosses threads.
unsafe impl Send for CgImage {}

impl CgImage {
    fn from_owned(ptr: *const c_void) -> Option<Self> {
        if ptr.is_null() { None } else { Some(Self(ptr)) }
    }

    fn as_ptr(&self) -> *const c_void {
        self.0
    }
}

impl Drop for CgImage {
    fn drop(&mut self) {
        // SAFETY: `self` owns one +1 CGImage retain from CGImageRetain, CGImageCreate or CGBitmapContextCreateImage; CGImageRelease balances it once.
        unsafe { CGImageRelease(self.0) };
    }
}

struct CgColorSpace(*const c_void);

impl CgColorSpace {
    fn device_rgb() -> Option<Self> {
        // SAFETY: CGColorSpaceCreateDeviceRGB takes no arguments and returns a new +1 DeviceRGB color space or null.
        let space = unsafe { CGColorSpaceCreateDeviceRGB() };
        if space.is_null() {
            None
        } else {
            Some(Self(space))
        }
    }

    fn as_ptr(&self) -> *const c_void {
        self.0
    }
}

impl Drop for CgColorSpace {
    fn drop(&mut self) {
        // SAFETY: `self` owns one +1 color space from CGColorSpaceCreateDeviceRGB; CGColorSpaceRelease balances it once.
        unsafe { CGColorSpaceRelease(self.0) };
    }
}

struct CgDataProvider(*const c_void);

impl CgDataProvider {
    fn from_owned(ptr: *const c_void) -> Option<Self> {
        if ptr.is_null() { None } else { Some(Self(ptr)) }
    }

    fn as_ptr(&self) -> *const c_void {
        self.0
    }
}

impl Drop for CgDataProvider {
    fn drop(&mut self) {
        // SAFETY: `self` owns one +1 data provider from CGDataProviderCreateWithData; CGDataProviderRelease balances it once.
        unsafe { CGDataProviderRelease(self.0) };
    }
}

struct CgContext(*mut c_void);

impl CgContext {
    fn bitmap(width: u32, height: u32, space: &CgColorSpace) -> Result<Self, CaptureError> {
        let width_usize =
            usize::try_from(width).map_err(|_| capture_message("captured image is too large"))?;
        let height_usize =
            usize::try_from(height).map_err(|_| capture_message("captured image is too large"))?;
        let bytes_per_row = width_usize
            .checked_mul(RGBA_CHANNELS)
            .ok_or_else(|| capture_message("captured image is too large"))?;
        // SAFETY: CGBitmapContextCreate allocates its own RGBA8 backing store when data is null; width, height and bytes_per_row describe that buffer; space is a live DeviceRGB color space and RGBA_BITMAP_INFO selects premultiplied-last RGBA.
        let context = unsafe {
            CGBitmapContextCreate(
                ptr::null_mut(),
                width_usize,
                height_usize,
                8,
                bytes_per_row,
                space.as_ptr(),
                RGBA_BITMAP_INFO,
            )
        };
        NonNull::new(context)
            .map(|raw| Self(raw.as_ptr()))
            .ok_or_else(|| capture_message("failed to create the bitmap context"))
    }

    fn as_ptr(&self) -> *mut c_void {
        self.0
    }

    fn rgba_bytes(&self, width: u32, height: u32) -> Result<Vec<u8>, CaptureError> {
        let byte_len = usize::try_from(width)
            .ok()
            .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
            .and_then(|pixels| pixels.checked_mul(RGBA_CHANNELS))
            .ok_or_else(|| capture_message("captured image is too large"))?;
        // SAFETY: CGBitmapContextGetData returns the live backing buffer allocated by CGBitmapContextCreate for this context.
        let data = unsafe { CGBitmapContextGetData(self.0) };
        if data.is_null() {
            return Err(capture_message("captured image has no pixels"));
        }
        // SAFETY: `data` points to byte_len initialized RGBA bytes owned by the live context; the bytes are copied into the Vec before the context drops.
        let bytes = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), byte_len) };
        Ok(bytes.to_vec())
    }
}

impl Drop for CgContext {
    fn drop(&mut self) {
        // SAFETY: `self` owns one +1 bitmap context from CGBitmapContextCreate; CGContextRelease balances it once.
        unsafe { CGContextRelease(self.0) };
    }
}

fn image_to_rgba(image: &CgImage) -> Result<CapturedPixels, CaptureError> {
    // SAFETY: `image` is a live CGImage; CGImageGetWidth reads its pixel width.
    let width = unsafe { CGImageGetWidth(image.as_ptr()) };
    // SAFETY: `image` is a live CGImage; CGImageGetHeight reads its pixel height.
    let height = unsafe { CGImageGetHeight(image.as_ptr()) };
    if width == 0 || height == 0 {
        return Err(capture_message("captured image is empty"));
    }
    let width = u32::try_from(width).map_err(|_| capture_message("captured image is too large"))?;
    let height =
        u32::try_from(height).map_err(|_| capture_message("captured image is too large"))?;
    let space = CgColorSpace::device_rgb()
        .ok_or_else(|| capture_message("failed to create a color space"))?;
    let context = CgContext::bitmap(width, height, &space)?;
    let rect = CGRect {
        origin: CGPoint { x: 0.0, y: 0.0 },
        size: CGSize {
            width: f64::from(width),
            height: f64::from(height),
        },
    };
    // SAFETY: `context` is a live bitmap context of width x height RGBA pixels and `image` is a live CGImage; rect matches the context bounds.
    unsafe { CGContextDrawImage(context.as_ptr(), rect, image.as_ptr()) };
    let pixels = context.rgba_bytes(width, height)?;
    Ok(CapturedPixels {
        width,
        height,
        pixels,
    })
}

fn cgimage_from_rgba(
    pixels: &[u8],
    width: u32,
    height: u32,
    space: &CgColorSpace,
) -> Result<(CgDataProvider, CgImage), CaptureError> {
    if width == 0 || height == 0 {
        return Err(capture_message("captured image has zero width or height"));
    }
    let width_usize =
        usize::try_from(width).map_err(|_| capture_message("captured image is too large"))?;
    let height_usize =
        usize::try_from(height).map_err(|_| capture_message("captured image is too large"))?;
    let expected = width_usize
        .checked_mul(height_usize)
        .and_then(|count| count.checked_mul(RGBA_CHANNELS))
        .ok_or_else(|| capture_message("captured image is too large"))?;
    if pixels.len() != expected {
        return Err(capture_message(
            "captured image bytes do not match its size",
        ));
    }
    let bytes_per_row = width_usize
        .checked_mul(RGBA_CHANNELS)
        .ok_or_else(|| capture_message("captured image is too large"))?;
    // SAFETY: CGDataProviderCreateWithData borrows the live `pixels` slice for the provider's lifetime, and both provider and image are dropped before the slice ends.
    let provider_ptr = unsafe {
        CGDataProviderCreateWithData(
            ptr::null_mut(),
            pixels.as_ptr().cast::<c_void>(),
            pixels.len(),
            None,
        )
    };
    let provider = CgDataProvider::from_owned(provider_ptr)
        .ok_or_else(|| capture_message("failed to create the image provider"))?;
    // SAFETY: `provider` is live and references the valid RGBA bytes; width, height and bytes_per_row match the buffer; `space` is a live DeviceRGB color space; RGBA_BITMAP_INFO selects premultiplied-last RGBA.
    let image_ptr = unsafe {
        CGImageCreate(
            width_usize,
            height_usize,
            8,
            32,
            bytes_per_row,
            space.as_ptr(),
            RGBA_BITMAP_INFO,
            provider.as_ptr(),
            ptr::null(),
            1,
            0,
        )
    };
    let image = CgImage::from_owned(image_ptr)
        .ok_or_else(|| capture_message("failed to create the image"))?;
    Ok((provider, image))
}

fn encode_cgimage(image: &CgImage, quality: f64) -> Result<Vec<u8>, CaptureError> {
    let data = CFMutableData::new(None, 0)
        .ok_or_else(|| capture_message("failed to create the JPEG buffer"))?;
    let jpeg_type = CFString::from_str("public.jpeg");
    // SAFETY: `kCGImageDestinationLossyCompressionQuality` is an immutable ImageIO CFString constant with static lifetime.
    let key_ptr = unsafe { kCGImageDestinationLossyCompressionQuality };
    if key_ptr.is_null() {
        return Err(capture_message("failed to read the JPEG quality key"));
    }
    // SAFETY: `key_ptr` is the non-null ImageIO CFString constant; it stays valid for the process lifetime.
    let key: &CFString = unsafe { &*key_ptr.cast::<CFString>() };
    let number = CFNumber::new_f64(quality);
    let number_ref: &CFNumber = &number;
    let options = CFDictionary::from_slices(&[key], &[number_ref]);
    // SAFETY: `data` is a live CFMutableData, `jpeg_type` a live CFString and the create options are null; count is one image.
    let destination_ptr = unsafe {
        CGImageDestinationCreateWithData(
            CFRetained::as_ptr(&data).as_ptr().cast::<c_void>(),
            CFRetained::as_ptr(&jpeg_type).as_ptr().cast::<c_void>(),
            1,
            ptr::null(),
        )
    };
    let destination = NonNull::new(destination_ptr)
        .ok_or_else(|| capture_message("failed to create the JPEG destination"))?;
    // SAFETY: `destination` is a live CGImageDestination, `image` a live CGImage, and `options` a live CFDictionary holding the lossy-quality key.
    unsafe {
        CGImageDestinationAddImage(
            destination.as_ptr(),
            image.as_ptr(),
            CFRetained::as_ptr(&options).as_ptr().cast::<c_void>(),
        );
    }
    // SAFETY: `destination` is a live CGImageDestination; finalize writes the JPEG bytes into `data`.
    let finalized = unsafe { CGImageDestinationFinalize(destination.as_ptr()) };
    // SAFETY: `destination` came with +1 retain from CGImageDestinationCreateWithData and is released exactly once here.
    unsafe {
        CFRelease(destination.as_ptr().cast::<c_void>());
    }
    if finalized == 0 {
        return Err(capture_message("failed to encode the JPEG image"));
    }
    let bytes = data.to_vec();
    if bytes.is_empty() {
        return Err(capture_message("failed to encode the JPEG image"));
    }
    Ok(bytes)
}

/// Encode RGBA pixels as JPEG through ImageIO at the given quality and target size.
pub(crate) fn encode_jpeg_rgba(
    pixels: &[u8],
    width: u32,
    height: u32,
    target_width: u32,
    target_height: u32,
    quality: f64,
) -> Result<Vec<u8>, CaptureError> {
    let space = CgColorSpace::device_rgb()
        .ok_or_else(|| capture_message("failed to create a color space"))?;
    let (_provider, source) = cgimage_from_rgba(pixels, width, height, &space)?;
    if (target_width, target_height) == (width, height) {
        return encode_cgimage(&source, quality);
    }
    let context = CgContext::bitmap(target_width, target_height, &space)?;
    let rect = CGRect {
        origin: CGPoint { x: 0.0, y: 0.0 },
        size: CGSize {
            width: f64::from(target_width),
            height: f64::from(target_height),
        },
    };
    // SAFETY: `context` is a live bitmap context; CGContextSetInterpolationQuality accepts a CGInterpolationQuality value.
    unsafe { CGContextSetInterpolationQuality(context.as_ptr(), CG_INTERPOLATION_HIGH) };
    // SAFETY: `context` and `source` are live; rect matches the target bitmap size.
    unsafe { CGContextDrawImage(context.as_ptr(), rect, source.as_ptr()) };
    // SAFETY: `context` is a live bitmap context; CGBitmapContextCreateImage returns a new +1 retained snapshot or null.
    let scaled_ptr = unsafe { CGBitmapContextCreateImage(context.as_ptr()) };
    let scaled = CgImage::from_owned(scaled_ptr)
        .ok_or_else(|| capture_message("failed to scale the image"))?;
    encode_cgimage(&scaled, quality)
}

/// Decode JPEG bytes into row-major RGBA pixels through ImageIO.
pub(crate) fn decode_jpeg_rgba(bytes: &[u8]) -> Result<CapturedPixels, CaptureError> {
    if bytes.is_empty() {
        return Err(capture_message("failed to decode an empty JPEG image"));
    }
    let data = CFData::from_bytes(bytes);
    // SAFETY: `data` is a live CFData holding the JPEG bytes, options is null, and the Create call returns a +1 CGImageSource or null.
    let source_ptr = unsafe {
        CGImageSourceCreateWithData(
            CFRetained::as_ptr(&data).as_ptr().cast::<c_void>(),
            ptr::null(),
        )
    };
    let source = NonNull::new(source_ptr)
        .ok_or_else(|| capture_message("failed to create the JPEG source"))?;
    // SAFETY: `source` is a live CGImageSource, the image index is 0, options is null, and the call returns a +1 CGImage or null.
    let image_ptr = unsafe { CGImageSourceCreateImageAtIndex(source.as_ptr(), 0, ptr::null()) };
    // SAFETY: `source` owns one +1 retain from CGImageSourceCreateWithData; CFRelease balances it exactly once here after the image was created.
    unsafe { CFRelease(source.as_ptr()) };
    let image = CgImage::from_owned(image_ptr)
        .ok_or_else(|| capture_message("failed to decode the JPEG image"))?;
    image_to_rgba(&image)
}

#[link(name = "ScreenCaptureKit", kind = "framework")]
// SAFETY: The framework link loads the ScreenCaptureKit ObjC classes resolved at runtime by name.
unsafe extern "C" {}

#[link(name = "CoreGraphics", kind = "framework")]
// SAFETY: These declarations mirror the CoreGraphics C headers for display metrics, bitmap contexts and image buffers. Every pointer argument is a live CoreGraphics object or a validated buffer owned by the caller, and the signatures use C-compatible pointer, integer and CGFloat types only.
unsafe extern "C" {
    fn CGSessionCopyCurrentDictionary() -> *const c_void;
    fn CGDisplayPixelsWide(display: u32) -> usize;
    fn CGDisplayPixelsHigh(display: u32) -> usize;
    fn CGColorSpaceCreateDeviceRGB() -> *const c_void;
    fn CGColorSpaceRelease(space: *const c_void);
    fn CGDataProviderCreateWithData(
        info: *mut c_void,
        data: *const c_void,
        size: usize,
        release_data: Option<unsafe extern "C" fn(*mut c_void, *const c_void, usize)>,
    ) -> *const c_void;
    fn CGDataProviderRelease(provider: *const c_void);
    fn CGImageCreate(
        width: usize,
        height: usize,
        bits_per_component: usize,
        bits_per_pixel: usize,
        bytes_per_row: usize,
        space: *const c_void,
        bitmap_info: u32,
        provider: *const c_void,
        decode: *const f64,
        should_interpolate: u8,
        intent: u32,
    ) -> *const c_void;
    fn CGImageRetain(image: *const c_void) -> *const c_void;
    fn CGImageRelease(image: *const c_void);
    fn CGImageGetWidth(image: *const c_void) -> usize;
    fn CGImageGetHeight(image: *const c_void) -> usize;
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        space: *const c_void,
        bitmap_info: u32,
    ) -> *mut c_void;
    fn CGBitmapContextGetData(context: *mut c_void) -> *mut c_void;
    fn CGBitmapContextCreateImage(context: *mut c_void) -> *const c_void;
    fn CGContextDrawImage(context: *mut c_void, rect: CGRect, image: *const c_void);
    fn CGContextSetInterpolationQuality(context: *mut c_void, quality: i32);
    fn CGContextRelease(context: *mut c_void);
    fn CGEventCreateKeyboardEvent(
        source: *const c_void,
        virtual_key: u16,
        key_down: u8,
    ) -> *const c_void;
    fn CGEventSetFlags(event: *const c_void, flags: u64);
    fn CGEventCreateMouseEvent(
        source: *const c_void,
        mouse_type: u32,
        mouse_position: CGPoint,
        mouse_button: u32,
    ) -> *const c_void;
    fn CGEventSetIntegerValueField(event: *const c_void, field: u32, value: i64);
    fn CGEventPostToPid(pid: i32, event: *const c_void);
    fn CGEventCreate(source: *const c_void) -> *const c_void;
    fn CGEventGetLocation(event: *const c_void) -> CGPoint;
    fn CGEventSetLocation(event: *const c_void, location: CGPoint);
    fn CGEventSourceButtonState(state: u32, button: u32) -> u8;
    fn CGEventSourceCounterForEventType(state: u32, event_type: u32) -> u32;
    fn CGEventGetIntegerValueField(event: *const c_void, field: u32) -> i64;
    fn CGEventTapCreate(
        tap: u32,
        place: u32,
        options: u32,
        events_of_interest: u64,
        callback: Option<
            unsafe extern "C" fn(*mut c_void, u32, *const c_void, *mut c_void) -> *const c_void,
        >,
        user_info: *mut c_void,
    ) -> *const c_void;
    fn CGEventTapEnable(tap: *const c_void, enable: u8);
    fn CGEventGetFlags(event: *const c_void) -> u64;
    fn CGEventGetTimestamp(event: *const c_void) -> u64;
    fn CGEventKeyboardGetUnicodeString(
        event: *const c_void,
        max_length: usize,
        actual_length: *mut usize,
        unicode_string: *mut u16,
    );
    fn CGEventSourceCreate(state_id: u32) -> *const c_void;
    fn CGEventSetType(event: *const c_void, event_type: u32);
    fn CGEventSourceFlagsState(state_id: u32) -> u64;
    fn CGEventKeyboardSetUnicodeString(
        event: *const c_void,
        length: usize,
        unicode_string: *const u16,
    );
    fn CGEventCreateScrollWheelEvent2(
        source: *const c_void,
        units: u32,
        wheel_count: u32,
        wheel1: i32,
        wheel2: i32,
        wheel3: i32,
    ) -> *const c_void;
    fn CGGetOnlineDisplayList(max_displays: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayBounds(display: u32) -> CGRect;
    fn CGGetDisplaysWithPoint(
        point: CGPoint,
        max_displays: u32,
        displays: *mut u32,
        count: *mut u32,
    ) -> i32;
}

#[link(name = "ImageIO", kind = "framework")]
// SAFETY: These declarations mirror the ImageIO CGImageDestination C headers. `data` is a live CFMutableData destination, `image` a live CGImage, `options` a live CFDictionary or null, and the type identifier is a live CFString.
unsafe extern "C" {
    fn CGImageDestinationCreateWithData(
        data: *mut c_void,
        uti: *const c_void,
        count: usize,
        options: *const c_void,
    ) -> *mut c_void;
    fn CGImageDestinationAddImage(
        destination: *mut c_void,
        image: *const c_void,
        properties: *const c_void,
    );
    fn CGImageDestinationFinalize(destination: *mut c_void) -> u8;
    static kCGImageDestinationLossyCompressionQuality: *const c_void;
    fn CGImageSourceCreateWithData(data: *const c_void, options: *const c_void) -> *mut c_void;
    fn CGImageSourceCreateImageAtIndex(
        source: *const c_void,
        index: usize,
        options: *const c_void,
    ) -> *mut c_void;
}

// --- Peer audit token and SecCode identity (RE5 RT51 / Phase 3) ----------

/// The Security framework success status (`errSecSuccess`).
const SEC_SUCCESS: i32 = 0;

/// The `kSecCSSigningInformation` flag value.
const SEC_CS_SIGNING_INFORMATION: u32 = 2;

/// The `kSecCSRequirementInformation` flag value.
const SEC_CS_REQUIREMENT_INFORMATION: u32 = 4;

/// The signing-information flags requesting both the signing identity and the
/// designated requirement (`kSecCSSigningInformation | kSecCSRequirementInformation`).
pub(crate) const SEC_CS_SIGNING_INFO_FLAGS: u32 =
    SEC_CS_SIGNING_INFORMATION | SEC_CS_REQUIREMENT_INFORMATION;

/// The audit-token byte length as the kernel's `socklen_t` initial value.
const AUDIT_TOKEN_LEN_SOCKLEN: libc::socklen_t = 32;

#[link(name = "Security", kind = "framework")]
// SAFETY: These declarations mirror the macOS Security framework C headers.
// Every pointer argument is a live CoreFoundation/SecCode object, a live
// CFDictionary or a writable out pointer owned by the calling Rust function;
// the framework key constants have process lifetime, and the signatures use
// C-compatible integer and pointer types only.
unsafe extern "C" {
    fn SecCodeCopyGuestWithAttributes(
        host: *const c_void,
        attributes: *const c_void,
        flags: u32,
        guest: *mut *const c_void,
    ) -> i32;
    fn SecCodeCopyStaticCode(
        code: *const c_void,
        flags: u32,
        static_code: *mut *const c_void,
    ) -> i32;
    fn SecStaticCodeCheckValidity(
        static_code: *const c_void,
        flags: u32,
        requirement: *const c_void,
    ) -> i32;
    fn SecCodeCopySigningInformation(
        code: *const c_void,
        flags: u32,
        information: *mut *const c_void,
    ) -> i32;
    fn SecRequirementCopyString(
        requirement: *const c_void,
        flags: u32,
        text: *mut *const c_void,
    ) -> i32;
    static kSecGuestAttributeAudit: *const c_void;
    static kSecCodeInfoTeamIdentifier: *const c_void;
    static kSecCodeInfoIdentifier: *const c_void;
    static kSecCodeInfoDesignatedRequirement: *const c_void;
}

/// Map one Security-framework status and out value to an optional result.
fn security_outcome<T>(status: i32, value: impl FnOnce() -> Option<T>) -> Option<T> {
    if status == SEC_SUCCESS { value() } else { None }
}

fn framework_string_key(raw: *const c_void) -> Option<&'static CFString> {
    if raw.is_null() {
        return None;
    }
    // SAFETY: `raw` is a non-null Security.framework key constant that stays a live CFString for the process lifetime.
    Some(unsafe { &*raw.cast::<CFString>() })
}

fn guest_attribute_audit_key() -> *const c_void {
    // SAFETY: kSecGuestAttributeAudit is a process-lifetime Security.framework CFString constant.
    unsafe { kSecGuestAttributeAudit }
}

fn code_info_team_key() -> *const c_void {
    // SAFETY: kSecCodeInfoTeamIdentifier is a process-lifetime Security.framework CFString constant.
    unsafe { kSecCodeInfoTeamIdentifier }
}

fn code_info_identifier_key() -> *const c_void {
    // SAFETY: kSecCodeInfoIdentifier is a process-lifetime Security.framework CFString constant.
    unsafe { kSecCodeInfoIdentifier }
}

fn code_info_designated_key() -> *const c_void {
    // SAFETY: kSecCodeInfoDesignatedRequirement is a process-lifetime Security.framework CFString constant.
    unsafe { kSecCodeInfoDesignatedRequirement }
}

fn signing_string(dictionary: &CFDictionary<CFString, CFType>, key: &CFString) -> Option<String> {
    let value = dictionary.get(key)?;
    value.downcast_ref::<CFString>().map(ToString::to_string)
}

fn designated_requirement_string(
    dictionary: &CFDictionary<CFString, CFType>,
    key: &CFString,
) -> Option<String> {
    let requirement = dictionary.get(key)?;
    let mut text: *const c_void = ptr::null();
    // SAFETY: `requirement` is a live SecRequirementRef from the signing-info dictionary and `text` is a writable out pointer for one CFString.
    let status = unsafe {
        SecRequirementCopyString(
            CFRetained::as_ptr(&requirement).as_ptr().cast::<c_void>(),
            0,
            &mut text,
        )
    };
    let text = security_outcome(status, || owned_cf_type_from_raw(text))?;
    text.downcast_ref::<CFString>().map(ToString::to_string)
}

/// Return the peer effective uid for an accepted socket, or `None` on failure.
pub(crate) fn peer_euid(fd: RawFd) -> Option<u32> {
    let mut euid: libc::uid_t = 0;
    let mut egid: libc::gid_t = 0;
    // SAFETY: `fd` is the accepted connected socket owned by the caller; `euid` and `egid` are writable uid_t/gid_t out pointers. getpeereid returns 0 on success and does not retain the pointers.
    let status = unsafe { libc::getpeereid(fd, &mut euid, &mut egid) };
    security_outcome(status, || Some(euid))
}

/// Return the real user id of the current process (`getuid`, not `geteuid`).
pub(crate) fn current_uid() -> u32 {
    // SAFETY: getuid takes no arguments and always returns the real user id.
    unsafe { libc::getuid() }
}

/// Return the start time of the process `pid` in Unix-epoch seconds.
///
/// Read `pbi_start_tvsec` and `pbi_start_tvusec` from `PROC_PIDTBSDINFO` with
/// `proc_pidinfo`. Return `None` when `pid` does not fit a `pid_t`, the
/// process does not exist or the kernel returns a short record.
pub(crate) fn process_start_time(pid: u32) -> Option<f64> {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return None;
    };
    let size = libc::c_int::try_from(std::mem::size_of::<libc::proc_bsdinfo>()).ok()?;
    let mut info = std::mem::MaybeUninit::<libc::proc_bsdinfo>::zeroed();
    // SAFETY: `pid` is a valid pid value, `info` is a writable buffer of exactly the `proc_bsdinfo` size, and `proc_pidinfo` writes at most `size` bytes and returns the number written.
    let written = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast::<c_void>(),
            size,
        )
    };
    if written != size {
        return None;
    }
    // SAFETY: `proc_pidinfo` returned the full `proc_bsdinfo` size, so the kernel initialized every field of `info`.
    let info = unsafe { info.assume_init() };
    let micros = u32::try_from(info.pbi_start_tvusec).map_or(0.0, f64::from);
    Some(info.pbi_start_tvsec as f64 + micros / 1_000_000.0)
}

/// The device, inode and owner uid of one open file or filesystem path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FileStatIdentity {
    pub(crate) device: i64,
    pub(crate) inode: u64,
    pub(crate) uid: u32,
}

fn stat_to_identity(metadata: &libc::stat) -> FileStatIdentity {
    FileStatIdentity {
        device: i64::from(metadata.st_dev),
        inode: metadata.st_ino,
        uid: metadata.st_uid,
    }
}

/// Return the identity of the open file descriptor `fd` with `fstat`.
///
/// # Errors
///
/// Return the raw OS error number when `fd` is invalid or `fstat` fails.
pub(crate) fn file_identity_for_fd(fd: RawFd) -> Result<FileStatIdentity, i32> {
    if fd < 0 {
        return Err(libc::EBADF);
    }
    let mut metadata = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: `fd` is a plain descriptor value and `metadata` is a valid writable `stat` buffer; `fstat` writes initialized fields on success and does not read the buffer.
    let status = unsafe { libc::fstat(fd, metadata.as_mut_ptr()) };
    if status != 0 {
        return Err(io::Error::last_os_error()
            .raw_os_error()
            .unwrap_or(libc::EIO));
    }
    // SAFETY: `fstat` returned 0, which guarantees the kernel initialized every field of `metadata`, so assuming it initialized is valid.
    let metadata = unsafe { metadata.assume_init() };
    Ok(stat_to_identity(&metadata))
}

/// Return the identity of the file at `path` with `stat`.
///
/// # Errors
///
/// Return the raw OS error number when `path` is invalid, absent or `stat`
/// fails.
pub(crate) fn file_identity_for_path(path: &std::path::Path) -> Result<FileStatIdentity, i32> {
    use std::os::unix::ffi::OsStrExt;

    let Ok(c_path) = CString::new(path.as_os_str().as_bytes()) else {
        return Err(libc::EINVAL);
    };
    let mut metadata = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: `c_path` is a live NUL-terminated path buffer and `metadata` is a writable `stat` out pointer; `stat` reads the path string and writes the struct only on success.
    let status = unsafe { libc::stat(c_path.as_ptr(), metadata.as_mut_ptr()) };
    if status != 0 {
        return Err(io::Error::last_os_error()
            .raw_os_error()
            .unwrap_or(libc::EIO));
    }
    // SAFETY: `stat` returned 0, which guarantees the kernel initialized every field of `metadata`, so assuming it initialized is valid.
    let metadata = unsafe { metadata.assume_init() };
    Ok(stat_to_identity(&metadata))
}

/// Read the 32-byte `LOCAL_PEERTOKEN` without validating its length.
pub(crate) fn peer_audit_token_raw(fd: RawFd) -> (i32, u32, [u8; AUDIT_TOKEN_LEN]) {
    let mut token = [0_u8; AUDIT_TOKEN_LEN];
    let mut length = AUDIT_TOKEN_LEN_SOCKLEN;
    // SAFETY: `fd` is the accepted connected socket owned by the caller; `token` is a writable 32-byte buffer and `length` a writable socklen_t whose initial value is the buffer size, so getsockopt writes at most 32 bytes.
    let status = unsafe {
        libc::getsockopt(
            fd,
            SOL_LOCAL,
            LOCAL_PEERTOKEN,
            token.as_mut_ptr().cast::<c_void>(),
            &mut length,
        )
    };
    (status, length, token)
}

/// The typed failure of one code-signing identity lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SecCodeFailure {
    /// `SecCodeCopyGuestWithAttributes` failed with the status.
    CopyGuest(i32),
    /// `SecCodeCopyStaticCode` failed with the status.
    CopyStaticCode(i32),
    /// The code signature is invalid or tampered (`SecStaticCodeCheckValidity`).
    CheckValidity(i32),
    /// `SecCodeCopySigningInformation` failed with the status.
    SigningInformation(i32),
    /// The signing information was not a CFDictionary or a key constant was missing.
    MalformedInformation,
}

/// Run the guest, static-code, validity-check and signing-information steps in order.
fn checked_signing_information<H>(
    copy_guest: impl FnOnce() -> Result<H, i32>,
    copy_static: impl FnOnce(&H) -> Result<H, i32>,
    check_validity: impl FnOnce(&H) -> Result<(), i32>,
    copy_info: impl FnOnce(&H, u32) -> Result<H, i32>,
) -> Result<H, SecCodeFailure> {
    let guest = copy_guest().map_err(SecCodeFailure::CopyGuest)?;
    let static_code = copy_static(&guest).map_err(SecCodeFailure::CopyStaticCode)?;
    check_validity(&static_code).map_err(SecCodeFailure::CheckValidity)?;
    copy_info(&static_code, SEC_CS_SIGNING_INFO_FLAGS).map_err(SecCodeFailure::SigningInformation)
}

/// Resolve the code-signing identity of the peer named by one audit token.
///
/// # Errors
///
/// Return [`SecCodeFailure`] when the guest or static code cannot be copied,
/// the signature check fails, the signing information cannot be read, or the
/// information is malformed.
pub(crate) fn sec_code_identity(
    token: &[u8; AUDIT_TOKEN_LEN],
) -> Result<PeerIdentity, SecCodeFailure> {
    let audit_key = framework_string_key(guest_attribute_audit_key())
        .ok_or(SecCodeFailure::MalformedInformation)?;
    let data = CFData::from_bytes(token);
    let data_ref: &CFData = &data;
    let attributes = CFDictionary::from_slices(&[audit_key], &[data_ref]);
    let information = checked_signing_information(
        || {
            let mut guest: *const c_void = ptr::null();
            // SAFETY: `attributes` is a live CFDictionary mapping the live kSecGuestAttributeAudit CFString to a live 32-byte CFData; null selects the default host and `guest` is a writable out pointer.
            let status = unsafe {
                SecCodeCopyGuestWithAttributes(
                    ptr::null(),
                    CFRetained::as_ptr(&attributes).as_ptr().cast::<c_void>(),
                    0,
                    &mut guest,
                )
            };
            if status != SEC_SUCCESS {
                return Err(status);
            }
            owned_cf_type_from_raw(guest).ok_or(status)
        },
        |guest| {
            let mut static_code: *const c_void = ptr::null();
            // SAFETY: `guest` owns a live SecCodeRef from SecCodeCopyGuestWithAttributes and `static_code` is a writable out pointer.
            let status = unsafe {
                SecCodeCopyStaticCode(
                    CFRetained::as_ptr(guest).as_ptr().cast::<c_void>(),
                    0,
                    &mut static_code,
                )
            };
            if status != SEC_SUCCESS {
                return Err(status);
            }
            owned_cf_type_from_raw(static_code).ok_or(status)
        },
        |static_code| {
            // SAFETY: `static_code` owns a live SecStaticCodeRef; a null requirement asks for the basic signature validity check.
            let status = unsafe {
                SecStaticCodeCheckValidity(
                    CFRetained::as_ptr(static_code).as_ptr().cast::<c_void>(),
                    0,
                    ptr::null(),
                )
            };
            if status == SEC_SUCCESS {
                Ok(())
            } else {
                Err(status)
            }
        },
        |static_code, flags| {
            let mut information: *const c_void = ptr::null();
            // SAFETY: `static_code` owns a live SecStaticCodeRef, `flags` requests signing and requirement information, and `information` is a writable out pointer.
            let status = unsafe {
                SecCodeCopySigningInformation(
                    CFRetained::as_ptr(static_code).as_ptr().cast::<c_void>(),
                    flags,
                    &mut information,
                )
            };
            if status != SEC_SUCCESS {
                return Err(status);
            }
            owned_cf_type_from_raw(information).ok_or(status)
        },
    )?;
    let dictionary = information
        .downcast::<CFDictionary>()
        .map_err(|_| SecCodeFailure::MalformedInformation)?;
    let typed = {
        // SAFETY: the signing-information dictionary is keyed by CFString with CFType values.
        unsafe { dictionary.cast_unchecked::<CFString, CFType>() }
    };
    let team =
        framework_string_key(code_info_team_key()).and_then(|key| signing_string(typed, key));
    let bundle =
        framework_string_key(code_info_identifier_key()).and_then(|key| signing_string(typed, key));
    let designated = framework_string_key(code_info_designated_key())
        .and_then(|key| designated_requirement_string(typed, key));
    Ok(PeerIdentity::new(team, bundle, designated))
}

// --- Runtime-loaded SkyLight and pid-scoped event posting (RE4 RT35) ------

/// The CoreGraphics left-mouse-down event type.
const CG_EVENT_LEFT_MOUSE_DOWN: u32 = 1;

/// The CoreGraphics left-mouse-up event type.
const CG_EVENT_LEFT_MOUSE_UP: u32 = 2;

/// The CoreGraphics left-mouse-dragged event type.
const CG_EVENT_LEFT_MOUSE_DRAGGED: u32 = 6;

/// The CoreGraphics right-mouse-down event type.
const CG_EVENT_RIGHT_MOUSE_DOWN: u32 = 3;

/// The CoreGraphics right-mouse-up event type.
const CG_EVENT_RIGHT_MOUSE_UP: u32 = 4;

/// The CoreGraphics other-mouse-down event type.
const CG_EVENT_OTHER_MOUSE_DOWN: u32 = 25;

/// The CoreGraphics other-mouse-up event type.
const CG_EVENT_OTHER_MOUSE_UP: u32 = 26;

/// The CoreGraphics left mouse button.
const CG_MOUSE_BUTTON_LEFT: u32 = 0;

/// The CoreGraphics right mouse button.
const CG_MOUSE_BUTTON_RIGHT: u32 = 1;

/// The CoreGraphics center mouse button.
const CG_MOUSE_BUTTON_CENTER: u32 = 2;

/// The CoreGraphics mouse click-state field.
const CG_MOUSE_EVENT_CLICK_STATE: u32 = 1;

/// The CoreGraphics flags-changed event type.
const CG_EVENT_FLAGS_CHANGED_TYPE: u32 = 12;

/// One framework handle returned by `dlopen`.
pub(crate) struct DynamicLibrary {
    handle: NonNull<c_void>,
}

// SAFETY: A `dlopen` handle returned by libc may be queried with `dlsym` from any thread; `Skylight` guards its single handle as a shared bundle.
unsafe impl Send for DynamicLibrary {}

// SAFETY: Shared reads call the thread-safe `dlsym` on the immutable handle; the handle is closed only when the last owner drops.
unsafe impl Sync for DynamicLibrary {}

impl DynamicLibrary {
    /// Open the framework at `path` with `RTLD_LAZY | RTLD_LOCAL`.
    pub(crate) fn open(path: &str) -> Option<Self> {
        let path = CString::new(path).ok()?;
        // SAFETY: `path` is a live NUL-terminated C string; `dlopen` returns a handle or null.
        let raw = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL) };
        NonNull::new(raw).map(|handle| Self { handle })
    }

    /// Resolve one symbol name to its address.
    pub(crate) fn symbol(&self, name: &str) -> Option<usize> {
        let name = symbol_cstring(name)?;
        // SAFETY: `self.handle` is a live `dlopen` handle and `name` is NUL-terminated; `dlsym` returns an address or null.
        let raw = unsafe { libc::dlsym(self.handle.as_ptr(), name.as_ptr()) };
        if raw.is_null() {
            None
        } else {
            Some(raw as usize)
        }
    }
}

impl Drop for DynamicLibrary {
    fn drop(&mut self) {
        // SAFETY: `self.handle` is the live handle from one successful `dlopen`; it is closed exactly once here.
        unsafe { libc::dlclose(self.handle.as_ptr()) };
    }
}

/// Encode one C symbol name for `dlsym`.
fn symbol_cstring(name: &str) -> Option<CString> {
    CString::new(name).ok()
}

/// Own one CoreGraphics event handle with one +1 reference.
pub(crate) struct CgEvent {
    raw: NonNull<c_void>,
}

impl CgEvent {
    /// Wrap a non-null CoreGraphics event pointer.
    pub(crate) fn from_raw(raw: *const c_void) -> Option<Self> {
        NonNull::new(raw.cast_mut()).map(|raw| Self { raw })
    }

    fn as_ptr(&self) -> *const c_void {
        self.raw.as_ptr()
    }
}

impl Drop for CgEvent {
    fn drop(&mut self) {
        // SAFETY: `CgEvent` owns one +1 CoreGraphics event CFType reference created by CGEventCreate*; CFRelease balances that reference exactly once.
        unsafe { CFRelease(self.as_ptr()) };
    }
}

fn create_key_event(code: u16, key_down: bool) -> Option<CgEvent> {
    // SAFETY: CGEventCreateKeyboardEvent accepts a nullable source, a key code and a byte boolean; it returns a +1 CoreGraphics event or null.
    let raw = unsafe { CGEventCreateKeyboardEvent(ptr::null(), code, u8::from(key_down)) };
    CgEvent::from_raw(raw)
}

fn set_event_flags(event: &CgEvent, flags: u64) {
    // SAFETY: `event` owns a live CoreGraphics event reference; CGEventSetFlags mutates that event only.
    unsafe { CGEventSetFlags(event.as_ptr(), flags) };
}

fn click_event_type(button: cu_core::tools::click::Button, mouse_down: bool) -> (u32, u32) {
    match (button, mouse_down) {
        (cu_core::tools::click::Button::Left, true) => {
            (CG_EVENT_LEFT_MOUSE_DOWN, CG_MOUSE_BUTTON_LEFT)
        }
        (cu_core::tools::click::Button::Left, false) => {
            (CG_EVENT_LEFT_MOUSE_UP, CG_MOUSE_BUTTON_LEFT)
        }
        (cu_core::tools::click::Button::Right, true) => {
            (CG_EVENT_RIGHT_MOUSE_DOWN, CG_MOUSE_BUTTON_RIGHT)
        }
        (cu_core::tools::click::Button::Right, false) => {
            (CG_EVENT_RIGHT_MOUSE_UP, CG_MOUSE_BUTTON_RIGHT)
        }
        (cu_core::tools::click::Button::Middle, true) => {
            (CG_EVENT_OTHER_MOUSE_DOWN, CG_MOUSE_BUTTON_CENTER)
        }
        (cu_core::tools::click::Button::Middle, false) => {
            (CG_EVENT_OTHER_MOUSE_UP, CG_MOUSE_BUTTON_CENTER)
        }
    }
}

fn create_click_event(
    x: f64,
    y: f64,
    button: cu_core::tools::click::Button,
    mouse_down: bool,
) -> Option<CgEvent> {
    let position = CGPoint { x, y };
    let (event_type, mouse_button) = click_event_type(button, mouse_down);
    // SAFETY: CGEventCreateMouseEvent accepts a nullable source, a mouse event type, a CGPoint by value and a mouse button; it returns a +1 CoreGraphics event or null.
    let raw = unsafe { CGEventCreateMouseEvent(ptr::null(), event_type, position, mouse_button) };
    CgEvent::from_raw(raw)
}

fn set_click_state(event: &CgEvent, state: i64) {
    // SAFETY: `event` owns a live CoreGraphics event reference; CGEventSetIntegerValueField mutates one field in it.
    unsafe { CGEventSetIntegerValueField(event.as_ptr(), CG_MOUSE_EVENT_CLICK_STATE, state) };
}

fn create_drag_event(x: f64, y: f64, click_state: i64) -> Option<CgEvent> {
    let position = CGPoint { x, y };
    // SAFETY: CGEventCreateMouseEvent accepts a nullable source, a mouse event type, a CGPoint by value and a mouse button; it returns a +1 CoreGraphics event or null.
    let raw = unsafe {
        CGEventCreateMouseEvent(
            ptr::null(),
            CG_EVENT_LEFT_MOUSE_DRAGGED,
            position,
            CG_MOUSE_BUTTON_LEFT,
        )
    };
    let event = CgEvent::from_raw(raw)?;
    set_click_state(&event, click_state);
    Some(event)
}

/// Build one CoreGraphics event from `spec` and set its fields.
pub(crate) fn create_event(spec: &EventSpec) -> Option<CgEvent> {
    match spec {
        EventSpec::Key {
            code,
            key_down,
            flags,
        } => {
            let event = create_key_event(*code, *key_down)?;
            set_event_flags(&event, *flags);
            Some(event)
        }
        EventSpec::Click {
            x,
            y,
            button,
            click_state,
            mouse_down,
        } => {
            let event = create_click_event(*x, *y, *button, *mouse_down)?;
            set_click_state(&event, *click_state);
            Some(event)
        }
        EventSpec::Drag { x, y, click_state } => create_drag_event(*x, *y, *click_state),
    }
}

/// Post one event to `pid` with `CGEventPostToPid(pid, event)` (pid first).
fn post_event_to_pid_raw(pid: i32, event: &CgEvent) {
    // SAFETY: `event` owns a live CoreGraphics event reference and pid is a plain process id; CGEventPostToPid takes the pid first and the event second, and posts only to that process.
    unsafe { CGEventPostToPid(pid, event.as_ptr()) };
}

/// The injected create and post operations for [`deliver_spec_with`].
pub(crate) struct SpecPorter<C, P> {
    /// Build and configure one event from a spec.
    pub(crate) create: C,
    /// Post the created event to the target pid.
    pub(crate) post: P,
}

/// Deliver one event description to `pid` through injected create and post callbacks.
pub(crate) fn deliver_spec_with<H, C, P>(
    pid: i32,
    spec: &EventSpec,
    porter: SpecPorter<C, P>,
) -> Result<(), PostError>
where
    C: FnOnce(&EventSpec) -> Option<H>,
    P: FnOnce(i32, &H),
{
    let event = (porter.create)(spec).ok_or(PostError::EventCreationFailed)?;
    (porter.post)(pid, &event);
    Ok(())
}

/// Construct and post one event description to `pid` through CoreGraphics.
pub(crate) fn deliver_spec(pid: i32, spec: &EventSpec) -> Result<(), PostError> {
    deliver_spec_with(
        pid,
        spec,
        SpecPorter {
            create: create_event,
            post: post_event_to_pid_raw,
        },
    )
}

// --- Context-menu recovery observations and tap (RE4 RT46) ----------------

/// The combined-session event source state for button reads.
const CG_EVENT_SOURCE_STATE_COMBINED: u32 = 0;

/// The HID-system event source state for click counters.
const CG_EVENT_SOURCE_STATE_HID: u32 = 1;

/// Read the current cursor location through an injected event creator.
pub(crate) fn cursor_point_with<C>(create: C) -> Option<(f64, f64)>
where
    C: FnOnce() -> Option<CgEvent>,
{
    let event = create()?;
    Some(cursor_location(&event))
}

fn cursor_location(event: &CgEvent) -> (f64, f64) {
    // SAFETY: `event` owns a live CoreGraphics event; CGEventGetLocation reads its location without retaining it.
    let point = unsafe { CGEventGetLocation(event.as_ptr()) };
    (point.x, point.y)
}

/// Read the current cursor location.
pub(crate) fn cursor_point() -> Option<(f64, f64)> {
    cursor_point_with(|| {
        // SAFETY: CGEventCreate accepts a null source and returns a +1 CoreGraphics event or null.
        let raw = unsafe { CGEventCreate(ptr::null()) };
        CgEvent::from_raw(raw)
    })
}

/// Truncate an NSEvent button mask to its low 32 bits.
#[must_use]
pub(crate) fn button_mask(raw: u64) -> u32 {
    u32::try_from(raw & u64::from(u32::MAX)).unwrap_or(u32::MAX)
}

/// Read the `NSEvent.pressedMouseButtons` mask.
#[must_use]
pub(crate) fn pressed_mouse_buttons() -> u32 {
    let Some(class) = AnyClass::get(c"NSEvent") else {
        return 0;
    };
    // SAFETY: NSEvent is a live AppKit class and +pressedMouseButtons returns a plain NSUInteger bitmask without borrowing pointers.
    let raw: usize = unsafe { msg_send![class, pressedMouseButtons] };
    button_mask(u64::try_from(raw).unwrap_or(u64::MAX))
}

/// Build one cursor witness from an injected event creator and button reader.
pub(crate) fn cursor_witness_with<C, B>(create: C, buttons: B) -> Option<(f64, f64, u32)>
where
    C: FnOnce() -> Option<CgEvent>,
    B: FnOnce() -> u32,
{
    let (x, y) = cursor_point_with(create)?;
    Some((x, y, buttons()))
}

/// Read the cursor witness `(x, y, pressedMouseButtons)`.
///
/// `None` means `CGEventCreate(NULL)` returned no event, which marks the
/// witness invalid for the cursor-intrusion guard.
#[must_use]
pub(crate) fn cursor_witness() -> Option<(f64, f64, u32)> {
    cursor_witness_with(
        || {
            // SAFETY: CGEventCreate accepts a null source and returns a +1 CoreGraphics event or null.
            let raw = unsafe { CGEventCreate(ptr::null()) };
            CgEvent::from_raw(raw)
        },
        pressed_mouse_buttons,
    )
}

/// Return true when any of the three physical mouse buttons is held.
pub(crate) fn any_mouse_button_down_with<F>(button_down: F) -> bool
where
    F: Fn(u32) -> bool,
{
    [0_u32, 1, 2].into_iter().any(button_down)
}

/// Read whether any of the three physical mouse buttons is held.
pub(crate) fn any_mouse_button_down() -> bool {
    any_mouse_button_down_with(|button| {
        // SAFETY: CGEventSourceButtonState accepts a source-state index and button index and returns a byte boolean; it dereferences no pointer.
        unsafe { CGEventSourceButtonState(CG_EVENT_SOURCE_STATE_COMBINED, button) != 0 }
    })
}

/// Build the three HID click counters through an injected counter reader.
pub(crate) fn click_counters_with<F>(counter: F) -> [u32; 3]
where
    F: Fn(u32) -> u32,
{
    [counter(1), counter(3), counter(25)]
}

/// Read the left, right and other HID mouse-down counters.
pub(crate) fn click_counters() -> [u32; 3] {
    click_counters_with(|event_type| {
        // SAFETY: CGEventSourceCounterForEventType accepts a source-state index and event type and returns a plain counter; it dereferences no pointer.
        unsafe { CGEventSourceCounterForEventType(CG_EVENT_SOURCE_STATE_HID, event_type) }
    })
}

/// Return the owning pid of `window_id`, when the window exists.
pub(crate) fn window_owner(window_id: u32) -> Option<i32> {
    let list = CGWindowListCopyWindowInfo(CGWindowListOption::OptionIncludingWindow, window_id)?;
    let dictionary = typed_cf_array(&list)
        .iter()
        .next()?
        .downcast::<CFDictionary>()
        .ok()?;
    let info = raw_cg_window(|key| cg_field(dictionary.as_opaque(), key));
    info.owner_pid.and_then(|pid| i32::try_from(pid).ok())
}

type TapSink = Arc<dyn Fn(Option<u32>) + Send + Sync>;

struct TapSync {
    closed: AtomicBool,
    guard: Mutex<()>,
}

impl TapSync {
    fn new() -> Self {
        Self {
            closed: AtomicBool::new(false),
            guard: Mutex::new(()),
        }
    }
}

struct TapContext {
    pid: i32,
    sink: TapSink,
    sync: Arc<TapSync>,
}

fn handle_tap_event(context: &TapContext, fields: crate::ctxmenu::TapEvent) {
    let Ok(_guard) = context.sync.guard.lock() else {
        return;
    };
    if context.sync.closed.load(Ordering::SeqCst) {
        return;
    }
    (context.sink)(crate::ctxmenu::accepted_window(fields, context.pid));
}

struct TapGuard {
    context: Box<TapContext>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for TapGuard {
    fn drop(&mut self) {
        self.context.sync.closed.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let _guard = self.context.sync.guard.lock();
    }
}

struct TapHandles {
    port: NonNull<c_void>,
    run_loop: NonNull<c_void>,
    source: NonNull<c_void>,
}

fn install_tap_with(
    create_port: impl FnOnce() -> Option<NonNull<c_void>>,
    current_run_loop: impl FnOnce() -> Option<NonNull<c_void>>,
    create_source: impl FnOnce(NonNull<c_void>) -> Option<NonNull<c_void>>,
    add_source: impl FnOnce(NonNull<c_void>, NonNull<c_void>, NonNull<c_void>),
    enable: impl FnOnce(NonNull<c_void>),
    release_port: impl FnOnce(NonNull<c_void>),
) -> Option<TapHandles> {
    let port = create_port()?;
    let Some(run_loop) = current_run_loop() else {
        release_port(port);
        return None;
    };
    let Some(source) = create_source(port) else {
        release_port(port);
        return None;
    };
    add_source(run_loop, source, port);
    enable(port);
    Some(TapHandles {
        port,
        run_loop,
        source,
    })
}

/// Own one live listen-only event tap and its callback context.
pub(crate) struct SessionTap {
    #[expect(
        dead_code,
        reason = "the guard's Drop joins the tap thread and releases the callback context"
    )]
    guard: TapGuard,
}

// SAFETY: `SessionTap` owns the callback context and the run-loop thread; teardown closes the guard, joins the thread and locks the callback guard before the context drops.
unsafe impl Send for SessionTap {}

/// The event type CoreGraphics sends when the tap is disabled by timeout.
pub(crate) const CG_EVENT_TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;

/// The event type CoreGraphics sends when the tap is disabled by user input.
pub(crate) const CG_EVENT_TAP_DISABLED_BY_USER_INPUT: u32 = 0xFFFF_FFFF;

/// Return true for the CoreGraphics tap-disabled sentinel event types.
#[must_use]
pub(crate) fn is_tap_disabled_event_type(event_type: u32) -> bool {
    event_type == CG_EVENT_TAP_DISABLED_BY_TIMEOUT
        || event_type == CG_EVENT_TAP_DISABLED_BY_USER_INPUT
}

unsafe extern "C" fn session_tap_callback(
    _proxy: *mut c_void,
    event_type: u32,
    event: *const c_void,
    user_info: *mut c_void,
) -> *const c_void {
    if event.is_null() || is_tap_disabled_event_type(event_type) {
        return event;
    }
    // SAFETY: CoreGraphics passes the same non-null user_info pointer supplied to CGEventTapCreate (the live Box<TapContext> owned by SessionTap until the tap thread joins) and a live CGEventRef for the callback duration.
    let context = unsafe { &*user_info.cast::<TapContext>() };
    // SAFETY: `event` is the live CGEventRef supplied by CoreGraphics; CGEventGetIntegerValueField reads one integer field without retaining it.
    let field_40 = unsafe { CGEventGetIntegerValueField(event, crate::ctxmenu::TAP_FIELD_SESSION) };
    // SAFETY: `event` is the live CGEventRef supplied by CoreGraphics; CGEventGetIntegerValueField reads one integer field without retaining it.
    let field_49 = unsafe { CGEventGetIntegerValueField(event, crate::ctxmenu::TAP_FIELD_PID) };
    // SAFETY: `event` is the live CGEventRef supplied by CoreGraphics; CGEventGetIntegerValueField reads one integer field without retaining it.
    let field_47 = unsafe { CGEventGetIntegerValueField(event, crate::ctxmenu::TAP_FIELD_WINDOW) };
    let fields = crate::ctxmenu::TapEvent {
        event_type,
        field_40,
        field_49,
        field_47,
    };
    handle_tap_event(context, fields);
    event
}

/// Create the annotated-session listen-only tap on a dedicated run-loop thread.
pub(crate) fn create_session_tap(
    pid: i32,
    request: crate::ctxmenu::TapRequest,
    sink: TapSink,
) -> Option<SessionTap> {
    let sync = Arc::new(TapSync::new());
    let thread_sync = Arc::clone(&sync);
    let mut context = Box::new(TapContext { pid, sink, sync });
    let context_addr = ptr::from_mut(&mut *context) as usize;
    let (sender, receiver) = std::sync::mpsc::sync_channel::<Option<()>>(1);
    let thread = std::thread::Builder::new()
        .name("anton-cu-tap".to_owned())
        .spawn(move || {
            let context_ptr = context_addr as *mut c_void;
            let create_port = || {
                // SAFETY: `context_ptr` points to the live Box<TapContext> that outlives this thread until join; CGEventTapCreate accepts the recovered tap constants, a valid callback and the opaque user info pointer, and returns a +1 CFMachPortRef or null. The callback returns the event unchanged (listen-only) and never posts.
                let raw = unsafe {
                    CGEventTapCreate(
                        request.location,
                        request.placement,
                        request.options,
                        request.events_of_interest,
                        Some(session_tap_callback),
                        context_ptr,
                    )
                };
                NonNull::new(raw.cast_mut())
            };
            let current_run_loop = || {
                // SAFETY: CFRunLoopGetCurrent returns the non-null run loop of the calling thread.
                let raw = unsafe { CFRunLoopGetCurrent() };
                NonNull::new(raw.cast_mut())
            };
            let create_source = |port: NonNull<c_void>| {
                // SAFETY: `port` is the live CFMachPortRef created above; CFMachPortCreateRunLoopSource returns a +1 CFRunLoopSourceRef or null.
                let raw = unsafe { CFMachPortCreateRunLoopSource(ptr::null(), port.as_ptr(), 0) };
                NonNull::new(raw.cast_mut())
            };
            let add_source = |run_loop: NonNull<c_void>,
                              source: NonNull<c_void>,
                              _port: NonNull<c_void>| {
                // SAFETY: `run_loop` is the current thread's run loop, `source` is a live CFRunLoopSourceRef and kCFRunLoopCommonModes is the process-lifetime mode string.
                unsafe {
                    CFRunLoopAddSource(run_loop.as_ptr(), source.as_ptr(), kCFRunLoopCommonModes);
                }
            };
            let enable = |port: NonNull<c_void>| {
                // SAFETY: `port` is the live CFMachPortRef created above; CGEventTapEnable enables its callback on the tap thread.
                unsafe { CGEventTapEnable(port.as_ptr(), 1) };
            };
            let release_port = |port: NonNull<c_void>| {
                // SAFETY: `port` owns one +1 reference from CGEventTapCreate; CFRelease balances it once on failure.
                unsafe { CFRelease(port.as_ptr()) };
            };
            let Some(handles) = install_tap_with(
                create_port,
                current_run_loop,
                create_source,
                add_source,
                enable,
                release_port,
            ) else {
                let _ = sender.send(None);
                return;
            };
            let _ = sender.send(Some(()));
            while !thread_sync.closed.load(Ordering::SeqCst) {
                // SAFETY: The source is attached to this thread's run loop and enabled; CFRunLoopRunInMode spins the default mode for a short bounded interval and returns, so teardown always unblocks the thread.
                unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.05, 0) };
            }
            // SAFETY: The run loop exited after teardown stopped it, so this thread no longer receives callbacks; disabling the live port stops callbacks.
            unsafe { CGEventTapEnable(handles.port.as_ptr(), 0) };
            // SAFETY: `handles.port` is the live CFMachPortRef owned by this thread; invalidating it tears down the tap.
            unsafe { CFMachPortInvalidate(handles.port.as_ptr()) };
            // SAFETY: `handles.run_loop` is this thread's live run loop, `handles.source` its attached source and kCFRunLoopCommonModes the process-lifetime mode string.
            unsafe {
                CFRunLoopRemoveSource(
                    handles.run_loop.as_ptr(),
                    handles.source.as_ptr(),
                    kCFRunLoopCommonModes,
                )
            };
            // SAFETY: `handles.source` owns one +1 CFRunLoopSourceRef reference from CFMachPortCreateRunLoopSource; this balances it once.
            unsafe { CFRelease(handles.source.as_ptr()) };
            // SAFETY: `handles.port` owns one +1 CFMachPortRef reference from CGEventTapCreate; this balances it once.
            unsafe { CFRelease(handles.port.as_ptr()) };
        })
        .ok()?;
    if receiver.recv().ok().flatten().is_none() {
        let _ = thread.join();
        return None;
    }
    Some(SessionTap {
        guard: TapGuard {
            context,
            thread: Some(thread),
        },
    })
}

// --- Recording capture sources (RT76) -------------------------------------

/// The CoreGraphics event field for the mouse click state.
const CG_EVENT_FIELD_CLICK_STATE: u32 = 1;

/// The CoreGraphics event field for the mouse button number.
const CG_EVENT_FIELD_BUTTON_NUMBER: u32 = 3;

/// The CoreGraphics event field for the keyboard key code.
const CG_EVENT_FIELD_KEYCODE: u32 = 9;

/// The CoreGraphics event field for the first scroll-wheel delta axis.
const CG_EVENT_FIELD_SCROLL_DELTA_AXIS_1: u32 = 11;

/// The CoreGraphics event field for the source process id.
const CG_EVENT_FIELD_SOURCE_PID: u32 = 41;

/// The CoreGraphics shift flag.
const CG_EVENT_FLAG_SHIFT: u64 = 0x0002_0000;

/// The CoreGraphics control flag.
const CG_EVENT_FLAG_CONTROL: u64 = 0x0004_0000;

/// The CoreGraphics option flag.
const CG_EVENT_FLAG_ALTERNATE: u64 = 0x0008_0000;

/// The CoreGraphics command flag.
const CG_EVENT_FLAG_COMMAND: u64 = 0x0010_0000;

/// The CoreGraphics session tap location (`kCGSessionEventTap`).
const RECORDING_TAP_LOCATION: u32 = 1;

/// The CoreGraphics head-insert tap placement (`kCGHeadInsertEventTap`).
const RECORDING_TAP_PLACEMENT: u32 = 0;

/// The CoreGraphics listen-only tap option (`kCGEventTapOptionListenOnly`).
const RECORDING_TAP_OPTION_LISTEN_ONLY: u32 = 1;

type RecordingEventCallback = Arc<dyn Fn(TapEventType, SyntheticEvent) + Send + Sync>;
type AxRawNotificationCallback = Arc<dyn Fn(AXNotification) + Send + Sync>;

fn event_integer_field(event: *const c_void, field: u32) -> i64 {
    // SAFETY: `event` is a live CGEventRef supplied by CoreGraphics; CGEventGetIntegerValueField reads one integer field without retaining it.
    unsafe { CGEventGetIntegerValueField(event, field) }
}

fn event_unicode(event: *const c_void) -> Option<String> {
    let mut buffer = [0_u16; 8];
    let mut length = 0_usize;
    // SAFETY: `event` is a live CGEventRef, `buffer` is a writable array of 8 UTF-16 code units and `length` is a writable out parameter.
    unsafe {
        CGEventKeyboardGetUnicodeString(event, buffer.len(), &mut length, buffer.as_mut_ptr());
    }
    if length == 0 {
        return None;
    }
    let end = length.min(buffer.len());
    String::from_utf16(buffer.get(..end)?).ok()
}

fn mouse_button_name(number: i64) -> Option<String> {
    match number {
        0 => Some("left".to_owned()),
        1 => Some("right".to_owned()),
        2 => Some("other".to_owned()),
        _ => None,
    }
}

fn decode_event_flags(flags: u64) -> Vec<String> {
    let mut modifiers = Vec::new();
    if flags & CG_EVENT_FLAG_SHIFT != 0 {
        modifiers.push("shift".to_owned());
    }
    if flags & CG_EVENT_FLAG_CONTROL != 0 {
        modifiers.push("control".to_owned());
    }
    if flags & CG_EVENT_FLAG_ALTERNATE != 0 {
        modifiers.push("option".to_owned());
    }
    if flags & CG_EVENT_FLAG_COMMAND != 0 {
        modifiers.push("command".to_owned());
    }
    modifiers
}

fn recording_tap_synthetic(event_type: u32, event: *const c_void) -> SyntheticEvent {
    // SAFETY: `event` is a live CGEventRef supplied by CoreGraphics for the callback duration.
    let location = unsafe { CGEventGetLocation(event) };
    let keycode = event_integer_field(event, CG_EVENT_FIELD_KEYCODE);
    let click_state = event_integer_field(event, CG_EVENT_FIELD_CLICK_STATE);
    let button_number = event_integer_field(event, CG_EVENT_FIELD_BUTTON_NUMBER);
    let source_pid = event_integer_field(event, CG_EVENT_FIELD_SOURCE_PID);
    // SAFETY: `event` is a live CGEventRef supplied by CoreGraphics; CGEventGetFlags reads one flag word.
    let flags = unsafe { CGEventGetFlags(event) };
    // SAFETY: `event` is a live CGEventRef supplied by CoreGraphics; CGEventGetTimestamp reads the event timestamp.
    let timestamp = unsafe { CGEventGetTimestamp(event) };
    let is_key = event_type == TapEventType::KEY_DOWN.raw()
        || event_type == TapEventType::KEY_UP.raw()
        || event_type == TapEventType::FLAGS_CHANGED.raw();
    let text = if is_key { event_unicode(event) } else { None };
    let mut value = text.clone();
    if event_type == TapEventType::SCROLL_WHEEL.raw() {
        value = Some(event_integer_field(event, CG_EVENT_FIELD_SCROLL_DELTA_AXIS_1).to_string());
    }
    let modifiers = decode_event_flags(flags);
    let keyboard_modifiers = (!modifiers.is_empty()).then_some(modifiers);
    let key = if is_key {
        text.or_else(|| Some(keycode.to_string()))
    } else {
        None
    };
    SyntheticEvent {
        pid: i32::try_from(source_pid).unwrap_or(0),
        window_id: None,
        x: Some(location.x),
        y: Some(location.y),
        key,
        value,
        mouse_button: mouse_button_name(button_number),
        click_count: (click_state > 0).then_some(click_state),
        keyboard_modifiers,
        timestamp_ms: i64::try_from(timestamp / 1_000_000).unwrap_or(i64::MAX),
        noise: false,
    }
}

struct RecordingTapSync {
    closed: AtomicBool,
    guard: Mutex<()>,
}

struct RecordingTapContext {
    callback: RecordingEventCallback,
    sync: Arc<RecordingTapSync>,
}

unsafe extern "C" fn recording_tap_callback(
    _proxy: *mut c_void,
    event_type: u32,
    event: *const c_void,
    user_info: *mut c_void,
) -> *const c_void {
    if event.is_null() || is_tap_disabled_event_type(event_type) || user_info.is_null() {
        return event;
    }
    // SAFETY: CoreGraphics passes the same non-null user_info pointer supplied to CGEventTapCreate (the live Box<RecordingTapContext> owned by RecordingTap until the tap thread joins).
    let context = unsafe { &*user_info.cast::<RecordingTapContext>() };
    let Ok(_guard) = context.sync.guard.lock() else {
        return event;
    };
    if context.sync.closed.load(Ordering::SeqCst) {
        return event;
    }
    let synthetic = recording_tap_synthetic(event_type, event);
    (context.callback)(TapEventType::from_raw(event_type), synthetic);
    event
}

struct RecordingTapState {
    context: Box<RecordingTapContext>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for RecordingTapState {
    fn drop(&mut self) {
        self.context.sync.closed.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let _guard = self.context.sync.guard.lock();
    }
}

/// Own one live recording event tap and its callback context.
pub(crate) struct RecordingTap {
    _state: RecordingTapState,
}

// SAFETY: `RecordingTap` owns the callback context and the run-loop thread; teardown closes the guard, joins the thread and locks the callback guard before the context drops.
unsafe impl Send for RecordingTap {}

/// Create the global listen-only recording tap on a dedicated run-loop thread.
pub(crate) fn create_recording_tap(
    mask: u64,
    callback: RecordingEventCallback,
) -> Option<RecordingTap> {
    let sync = Arc::new(RecordingTapSync {
        closed: AtomicBool::new(false),
        guard: Mutex::new(()),
    });
    let thread_sync = Arc::clone(&sync);
    let mut context = Box::new(RecordingTapContext { callback, sync });
    let context_addr = ptr::from_mut(&mut *context) as usize;
    let (sender, receiver) = mpsc::sync_channel::<Option<()>>(1);
    let thread = std::thread::Builder::new()
        .name("anton-cu-record-tap".to_owned())
        .spawn(move || {
            let context_ptr = context_addr as *mut c_void;
            let create_port = || {
                // SAFETY: `context_ptr` points to the live Box<RecordingTapContext> that outlives this thread until join; CGEventTapCreate accepts the session location, head placement, listen-only option, mask, a valid callback and the opaque user info pointer, and returns a +1 CFMachPortRef or null. The callback returns the event unchanged (listen-only) and never posts.
                let raw = unsafe {
                    CGEventTapCreate(
                        RECORDING_TAP_LOCATION,
                        RECORDING_TAP_PLACEMENT,
                        RECORDING_TAP_OPTION_LISTEN_ONLY,
                        mask,
                        Some(recording_tap_callback),
                        context_ptr,
                    )
                };
                NonNull::new(raw.cast_mut())
            };
            let current_run_loop = || {
                // SAFETY: CFRunLoopGetCurrent returns the non-null run loop of the calling thread.
                let raw = unsafe { CFRunLoopGetCurrent() };
                NonNull::new(raw.cast_mut())
            };
            let create_source = |port: NonNull<c_void>| {
                // SAFETY: `port` is the live CFMachPortRef created above; CFMachPortCreateRunLoopSource returns a +1 CFRunLoopSourceRef or null.
                let raw = unsafe { CFMachPortCreateRunLoopSource(ptr::null(), port.as_ptr(), 0) };
                NonNull::new(raw.cast_mut())
            };
            let add_source = |run_loop: NonNull<c_void>,
                              source: NonNull<c_void>,
                              _port: NonNull<c_void>| {
                // SAFETY: `run_loop` is the current thread's run loop, `source` is a live CFRunLoopSourceRef and kCFRunLoopCommonModes is the process-lifetime mode string.
                unsafe {
                    CFRunLoopAddSource(run_loop.as_ptr(), source.as_ptr(), kCFRunLoopCommonModes);
                }
            };
            let enable = |port: NonNull<c_void>| {
                // SAFETY: `port` is the live CFMachPortRef created above; CGEventTapEnable enables its callback on the tap thread.
                unsafe { CGEventTapEnable(port.as_ptr(), 1) };
            };
            let release_port = |port: NonNull<c_void>| {
                // SAFETY: `port` owns one +1 reference from CGEventTapCreate; CFRelease balances it once on failure.
                unsafe { CFRelease(port.as_ptr()) };
            };
            let Some(handles) = install_tap_with(
                create_port,
                current_run_loop,
                create_source,
                add_source,
                enable,
                release_port,
            ) else {
                let _ = sender.send(None);
                return;
            };
            let _ = sender.send(Some(()));
            while !thread_sync.closed.load(Ordering::SeqCst) {
                // SAFETY: The source is attached to this thread's run loop and enabled; CFRunLoopRunInMode spins the default mode for a short bounded interval and returns, so teardown always unblocks the thread.
                unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.05, 0) };
            }
            // SAFETY: The run loop exited after teardown stopped it, so this thread no longer receives callbacks; disabling the live port stops callbacks.
            unsafe { CGEventTapEnable(handles.port.as_ptr(), 0) };
            // SAFETY: `handles.port` is the live CFMachPortRef owned by this thread; invalidating it tears down the tap.
            unsafe { CFMachPortInvalidate(handles.port.as_ptr()) };
            // SAFETY: `handles.run_loop` is this thread's live run loop, `handles.source` its attached source and kCFRunLoopCommonModes the process-lifetime mode string.
            unsafe {
                CFRunLoopRemoveSource(
                    handles.run_loop.as_ptr(),
                    handles.source.as_ptr(),
                    kCFRunLoopCommonModes,
                )
            };
            // SAFETY: `handles.source` owns one +1 CFRunLoopSourceRef reference from CFMachPortCreateRunLoopSource; this balances it once.
            unsafe { CFRelease(handles.source.as_ptr()) };
            // SAFETY: `handles.port` owns one +1 CFMachPortRef reference from CGEventTapCreate; this balances it once.
            unsafe { CFRelease(handles.port.as_ptr()) };
        })
        .ok()?;
    if receiver.recv().ok().flatten().is_none() {
        let _ = thread.join();
        return None;
    }
    Some(RecordingTap {
        _state: RecordingTapState {
            context,
            thread: Some(thread),
        },
    })
}

// --- Pid-scoped debug tap (RE10 RT97) -------------------------------------

/// The CoreGraphics event type that the `debug_tap` mask skips.
#[cfg(feature = "debug-tap")]
const DEBUG_TAP_SKIP_EVENT_TYPE: u32 = 0x40;

/// One event delivered to a live `debug_tap` event tap.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg(feature = "debug-tap")]
pub(crate) struct DebugTapEvent {
    /// The CoreGraphics event type.
    pub(crate) event_type: u32,
    /// The keyboard key code (`kCGKeyboardEventKeycode`).
    pub(crate) keycode: i64,
    /// The raw event flag word.
    pub(crate) flags: u64,
    /// The event location in screen points.
    pub(crate) location: (f64, f64),
}

/// A sink that receives each `debug_tap` event on the tap thread.
#[cfg(feature = "debug-tap")]
pub(crate) type DebugTapSink = Arc<dyn Fn(DebugTapEvent) + Send + Sync>;

#[cfg(feature = "debug-tap")]
struct DebugTapSync {
    closed: AtomicBool,
    guard: Mutex<()>,
}

#[cfg(feature = "debug-tap")]
impl DebugTapSync {
    fn new() -> Self {
        Self {
            closed: AtomicBool::new(false),
            guard: Mutex::new(()),
        }
    }
}

#[cfg(feature = "debug-tap")]
struct DebugTapContext {
    sink: DebugTapSink,
    sync: Arc<DebugTapSync>,
    tap: AtomicPtr<c_void>,
}

#[cfg(feature = "debug-tap")]
fn debug_tap_event(event_type: u32, event: *const c_void) -> DebugTapEvent {
    // SAFETY: `event` is a live CGEventRef supplied by CoreGraphics for the callback duration; CGEventGetIntegerValueField reads one integer field without retaining it.
    let keycode = unsafe { CGEventGetIntegerValueField(event, CG_EVENT_FIELD_KEYCODE) };
    // SAFETY: `event` is a live CGEventRef supplied by CoreGraphics for the callback duration; CGEventGetFlags reads one flag word without retaining it.
    let flags = unsafe { CGEventGetFlags(event) };
    // SAFETY: `event` is a live CGEventRef supplied by CoreGraphics for the callback duration; CGEventGetLocation reads its location without retaining it.
    let location = unsafe { CGEventGetLocation(event) };
    DebugTapEvent {
        event_type,
        keycode,
        flags,
        location: (location.x, location.y),
    }
}

#[cfg(feature = "debug-tap")]
unsafe extern "C" fn debug_tap_callback(
    _proxy: *mut c_void,
    event_type: u32,
    event: *const c_void,
    user_info: *mut c_void,
) -> *const c_void {
    if event.is_null() || user_info.is_null() {
        return event;
    }
    // SAFETY: CoreGraphics passes the same non-null user_info pointer supplied to CGEventTapCreate (the live Box<DebugTapContext> owned by DebugTap until the tap thread joins).
    let context = unsafe { &*user_info.cast::<DebugTapContext>() };
    if is_tap_disabled_event_type(event_type) {
        let tap = context.tap.load(Ordering::SeqCst);
        if !tap.is_null() {
            // SAFETY: `tap` is the live CFMachPortRef created by CGEventTapCreate for this context and stays valid until the tap thread joins; CGEventTapEnable re-enables the tap on the tap thread.
            unsafe { CGEventTapEnable(tap.cast_const(), 1) };
        }
        (context.sink)(DebugTapEvent {
            event_type,
            keycode: 0,
            flags: 0,
            location: (0.0, 0.0),
        });
        return event;
    }
    if event_type == DEBUG_TAP_SKIP_EVENT_TYPE {
        return event;
    }
    let Ok(_guard) = context.sync.guard.lock() else {
        return event;
    };
    if context.sync.closed.load(Ordering::SeqCst) {
        return event;
    }
    let output = debug_tap_event(event_type, event);
    (context.sink)(output);
    event
}

#[cfg(feature = "debug-tap")]
struct DebugTapState {
    context: Box<DebugTapContext>,
    thread: Option<std::thread::JoinHandle<()>>,
}

#[cfg(feature = "debug-tap")]
impl Drop for DebugTapState {
    fn drop(&mut self) {
        self.context.sync.closed.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let _guard = self.context.sync.guard.lock();
    }
}

/// Own one live pid-scoped debug event tap and its callback context.
#[cfg(feature = "debug-tap")]
pub(crate) struct DebugTap {
    _state: DebugTapState,
}

// SAFETY: `DebugTap` owns the callback context and the run-loop thread; teardown closes the guard, joins the thread and locks the callback guard before the context drops.
#[cfg(feature = "debug-tap")]
unsafe impl Send for DebugTap {}

/// Create a listen-only session event tap with `mask` on a dedicated run-loop
/// thread for `pid`.
#[cfg(feature = "debug-tap")]
pub(crate) fn create_debug_tap(pid: i32, mask: u64, sink: DebugTapSink) -> Option<DebugTap> {
    let sync = Arc::new(DebugTapSync::new());
    let thread_sync = Arc::clone(&sync);
    let mut context = Box::new(DebugTapContext {
        sink,
        sync,
        tap: AtomicPtr::new(ptr::null_mut()),
    });
    let context_addr = ptr::from_mut(&mut *context) as usize;
    let (sender, receiver) = mpsc::sync_channel::<Option<()>>(1);
    let thread = std::thread::Builder::new()
        .name(format!("anton-cu-debug-tap-{pid}"))
        .spawn(move || {
            let context_ptr = context_addr as *mut c_void;
            let create_port = || {
                // SAFETY: `context_ptr` points to the live Box<DebugTapContext> that outlives this thread until join; CGEventTapCreate accepts the session location, head placement, listen-only option, the event mask, a valid callback and the opaque user info pointer, and returns a +1 CFMachPortRef or null. The callback returns the event unchanged (listen-only) and never posts.
                let raw = unsafe {
                    CGEventTapCreate(
                        RECORDING_TAP_LOCATION,
                        RECORDING_TAP_PLACEMENT,
                        RECORDING_TAP_OPTION_LISTEN_ONLY,
                        mask,
                        Some(debug_tap_callback),
                        context_ptr,
                    )
                };
                let port = NonNull::new(raw.cast_mut())?;
                // SAFETY: `context_ptr` points to the live Box<DebugTapContext> for the thread's lifetime; storing the live CFMachPortRef lets the callback re-enable a disabled tap.
                unsafe {
                    (&*context_ptr.cast::<DebugTapContext>())
                        .tap
                        .store(port.as_ptr(), Ordering::SeqCst);
                }
                Some(port)
            };
            let current_run_loop = || {
                // SAFETY: CFRunLoopGetCurrent returns the non-null run loop of the calling thread.
                let raw = unsafe { CFRunLoopGetCurrent() };
                NonNull::new(raw.cast_mut())
            };
            let create_source = |port: NonNull<c_void>| {
                // SAFETY: `port` is the live CFMachPortRef created above; CFMachPortCreateRunLoopSource returns a +1 CFRunLoopSourceRef or null.
                let raw = unsafe { CFMachPortCreateRunLoopSource(ptr::null(), port.as_ptr(), 0) };
                NonNull::new(raw.cast_mut())
            };
            let add_source = |run_loop: NonNull<c_void>,
                              source: NonNull<c_void>,
                              _port: NonNull<c_void>| {
                // SAFETY: `run_loop` is the current thread's run loop, `source` is a live CFRunLoopSourceRef and kCFRunLoopCommonModes is the process-lifetime mode string.
                unsafe {
                    CFRunLoopAddSource(run_loop.as_ptr(), source.as_ptr(), kCFRunLoopCommonModes);
                }
            };
            let enable = |port: NonNull<c_void>| {
                // SAFETY: `port` is the live CFMachPortRef created above; CGEventTapEnable enables its callback on the tap thread.
                unsafe { CGEventTapEnable(port.as_ptr(), 1) };
            };
            let release_port = |port: NonNull<c_void>| {
                // SAFETY: `port` owns one +1 reference from CGEventTapCreate; CFRelease balances it once on failure.
                unsafe { CFRelease(port.as_ptr()) };
            };
            let Some(handles) = install_tap_with(
                create_port,
                current_run_loop,
                create_source,
                add_source,
                enable,
                release_port,
            ) else {
                let _ = sender.send(None);
                return;
            };
            let _ = sender.send(Some(()));
            while !thread_sync.closed.load(Ordering::SeqCst) {
                // SAFETY: The source is attached to this thread's run loop and enabled; CFRunLoopRunInMode spins the default mode for a short bounded interval and returns, so teardown always unblocks the thread.
                unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.05, 0) };
            }
            // SAFETY: The run loop exited after teardown stopped it, so this thread no longer receives callbacks; disabling the live port stops callbacks.
            unsafe { CGEventTapEnable(handles.port.as_ptr(), 0) };
            // SAFETY: `handles.port` is the live CFMachPortRef owned by this thread; invalidating it tears down the tap.
            unsafe { CFMachPortInvalidate(handles.port.as_ptr()) };
            // SAFETY: `handles.run_loop` is this thread's live run loop, `handles.source` its attached source and kCFRunLoopCommonModes the process-lifetime mode string.
            unsafe {
                CFRunLoopRemoveSource(
                    handles.run_loop.as_ptr(),
                    handles.source.as_ptr(),
                    kCFRunLoopCommonModes,
                )
            };
            // SAFETY: `handles.source` owns one +1 CFRunLoopSourceRef reference from CFMachPortCreateRunLoopSource; this balances it once.
            unsafe { CFRelease(handles.source.as_ptr()) };
            // SAFETY: `handles.port` owns one +1 CFMachPortRef reference from CGEventTapCreate; this balances it once.
            unsafe { CFRelease(handles.port.as_ptr()) };
        })
        .ok()?;
    if receiver.recv().ok().flatten().is_none() {
        let _ = thread.join();
        return None;
    }
    Some(DebugTap {
        _state: DebugTapState {
            context,
            thread: Some(thread),
        },
    })
}

struct AxObserverSync {
    closed: AtomicBool,
    guard: Mutex<()>,
}

struct AxObserverContext {
    callback: AxRawNotificationCallback,
    sync: Arc<AxObserverSync>,
}

unsafe extern "C" fn recording_ax_observer_callback(
    _observer: *mut c_void,
    _element: *const c_void,
    notification: *const c_void,
    refcon: *mut c_void,
    _info: *const c_void,
) {
    if notification.is_null() || refcon.is_null() {
        return;
    }
    // SAFETY: ApplicationServices passes the same non-null refcon pointer supplied to AXObserverAddNotification (the live Box<AxObserverContext> owned by AxObserverGuard until the observer thread joins).
    let context = unsafe { &*refcon.cast::<AxObserverContext>() };
    let Ok(_guard) = context.sync.guard.lock() else {
        return;
    };
    if context.sync.closed.load(Ordering::SeqCst) {
        return;
    }
    // SAFETY: `notification` is a live CFStringRef supplied by ApplicationServices for the callback duration; borrowing it as CFString reads only its immutable contents.
    let name = unsafe { &*notification.cast::<CFString>() }.to_string();
    if let Some(kind) = AXNotification::from_name(&name) {
        (context.callback)(kind);
    }
}

/// Own one live accessibility observer and its run-loop thread.
pub(crate) struct AxObserverGuard {
    context: Box<AxObserverContext>,
    refcon: *mut c_void,
    observer: NonNull<c_void>,
    app: AxElement,
    thread: Option<std::thread::JoinHandle<()>>,
}

// SAFETY: `AxObserverGuard` owns the callback context, the AXObserverRef and the application element; teardown closes the guard, joins the thread and releases the observer before the context drops.
unsafe impl Send for AxObserverGuard {}

impl AxObserverGuard {
    /// Register one accessibility notification on the observer's application element.
    pub(crate) fn add_notification(&self, notification: AXNotification) -> bool {
        let cf_name = CFString::from_str(notification.as_str());
        // SAFETY: `self.observer` is the live AXObserverRef owned by this guard, `self.app` owns a valid AXUIElement, `cf_name` is a live CFString notification name and `self.refcon` points to the live Box<AxObserverContext> owned by this guard until join.
        let status = unsafe {
            AXObserverAddNotification(
                self.observer.as_ptr(),
                self.app.as_ptr(),
                CFRetained::as_ptr(&cf_name).as_ptr().cast::<c_void>(),
                self.refcon,
            )
        };
        status == AX_SUCCESS
    }
}

impl Drop for AxObserverGuard {
    fn drop(&mut self) {
        self.context.sync.closed.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        // SAFETY: `self.observer` owns one +1 AXObserverRef from AXObserverCreateWithInfoCallback and the callback thread has joined; this balances the retain once.
        unsafe { CFRelease(self.observer.as_ptr()) };
        let _guard = self.context.sync.guard.lock();
    }
}

/// Create the accessibility observer for `pid` on a dedicated run-loop thread.
pub(crate) fn create_ax_observer(
    pid: i32,
    callback: AxRawNotificationCallback,
) -> Option<AxObserverGuard> {
    let app = create_application(pid).ok()?;
    let sync = Arc::new(AxObserverSync {
        closed: AtomicBool::new(false),
        guard: Mutex::new(()),
    });
    let thread_sync = Arc::clone(&sync);
    let mut context = Box::new(AxObserverContext { callback, sync });
    let refcon = ptr::from_mut(&mut *context).cast::<c_void>();
    let mut raw: *mut c_void = ptr::null_mut();
    // SAFETY: AXObserverCreateWithInfoCallback accepts a valid pid, a callback function pointer and a writable out pointer for one CFTypeRef; it reads and writes no other pointer.
    let status = unsafe {
        AXObserverCreateWithInfoCallback(pid, Some(recording_ax_observer_callback), &mut raw)
    };
    if status != AX_SUCCESS {
        return None;
    }
    let observer = NonNull::new(raw)?;
    let observer_usize = observer.as_ptr() as usize;
    let (sender, receiver) = mpsc::sync_channel::<Option<()>>(1);
    let thread = match std::thread::Builder::new()
        .name("anton-cu-record-ax".to_owned())
        .spawn(move || {
            let observer_ptr = observer_usize as *const c_void;
            // SAFETY: CFRunLoopGetCurrent returns the non-null run loop of the calling thread.
            let run_loop_raw = unsafe { CFRunLoopGetCurrent() };
            let Some(run_loop) = NonNull::new(run_loop_raw.cast_mut()) else {
                let _ = sender.send(None);
                return;
            };
            // SAFETY: `observer_ptr` is the live AXObserverRef owned by the guard until this thread joins; AXObserverGetRunLoopSource returns a +0 CFRunLoopSourceRef or null.
            let source_raw = unsafe { AXObserverGetRunLoopSource(observer_ptr) };
            let Some(source) = NonNull::new(source_raw.cast_mut()) else {
                let _ = sender.send(None);
                return;
            };
            // SAFETY: `run_loop` is this thread's run loop, `source` is the observer run-loop source and kCFRunLoopCommonModes is the process-lifetime mode string.
            unsafe {
                CFRunLoopAddSource(run_loop.as_ptr(), source.as_ptr(), kCFRunLoopCommonModes);
            }
            let _ = sender.send(Some(()));
            while !thread_sync.closed.load(Ordering::SeqCst) {
                // SAFETY: The observer source is attached to this thread's run loop; CFRunLoopRunInMode spins the default mode for a bounded interval and returns.
                unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.05, 0) };
            }
            // SAFETY: `run_loop` and `source` remain live until teardown; this removes the observer source before the guard releases the observer.
            unsafe {
                CFRunLoopRemoveSource(run_loop.as_ptr(), source.as_ptr(), kCFRunLoopCommonModes);
            }
        }) {
        Ok(thread) => thread,
        Err(_) => {
            // SAFETY: `observer` owns one +1 AXObserverRef from AXObserverCreateWithInfoCallback; this balances it once when the thread cannot start.
            unsafe { CFRelease(observer.as_ptr()) };
            return None;
        }
    };
    if receiver.recv().ok().flatten().is_none() {
        let _ = thread.join();
        // SAFETY: `observer` owns one +1 AXObserverRef from AXObserverCreateWithInfoCallback; this balances it once when the run loop cannot start.
        unsafe { CFRelease(observer.as_ptr()) };
        return None;
    }
    Some(AxObserverGuard {
        context,
        refcon,
        observer,
        app,
        thread: Some(thread),
    })
}

/// Read the CoreGraphics window bounds for `window_id`.
pub(crate) fn window_bounds(window_id: u32) -> Option<WindowBounds> {
    let list = CGWindowListCopyWindowInfo(CGWindowListOption::OptionIncludingWindow, window_id)?;
    let dictionary = typed_cf_array(&list)
        .iter()
        .next()?
        .downcast::<CFDictionary>()
        .ok()?;
    let info = raw_cg_window(|key| cg_field(dictionary.as_opaque(), key));
    info.bounds
}

/// The result of opening a directory as the Full Disk Access probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DirectoryProbe {
    /// The directory opened, so the process holds Full Disk Access.
    Opened,
    /// The directory does not exist yet.
    Absent,
    /// The open call returned a permission error.
    Denied,
    /// Any other open error.
    Failed,
}

/// Open `path` with `open(O_RDONLY|O_DIRECTORY|O_CLOEXEC)` and close it.
///
/// Return the raw `errno` when the open call fails.
pub(crate) fn open_directory(path: &std::path::Path) -> Result<(), i32> {
    use std::os::unix::ffi::OsStrExt;

    let Ok(c_path) = CString::new(path.as_os_str().as_bytes()) else {
        return Err(libc::EINVAL);
    };
    // SAFETY: `c_path` is a live NUL-terminated path and the flags are plain integers; `open` reads the path only for the call.
    let fd = unsafe {
        libc::open(
            c_path.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error()
            .raw_os_error()
            .unwrap_or(libc::EIO));
    }
    // SAFETY: `fd` is the descriptor just returned by `open`, and `close` releases it exactly once.
    unsafe { libc::close(fd) };
    Ok(())
}

/// Probe `path` with `open(O_RDONLY|O_DIRECTORY|O_CLOEXEC)` and close it.
pub(crate) fn probe_directory(path: &std::path::Path) -> DirectoryProbe {
    match open_directory(path) {
        Ok(()) => DirectoryProbe::Opened,
        Err(libc::ENOENT) => DirectoryProbe::Absent,
        Err(libc::EPERM | libc::EACCES) => DirectoryProbe::Denied,
        Err(_) => DirectoryProbe::Failed,
    }
}

/// Return whether a Safari process is currently running.
pub(crate) fn safari_running() -> bool {
    let bundle = NSString::from_str("com.apple.Safari");
    !NSRunningApplication::runningApplicationsWithBundleIdentifier(&bundle).is_empty()
}

const XML_PLIST_FORMAT: isize = 100;

unsafe extern "C-unwind" {
    fn CFPropertyListCreateWithData(
        allocator: *const c_void,
        data: &CFData,
        options: usize,
        format: *mut isize,
        error: *mut *const c_void,
    ) -> *const c_void;

    fn CFPropertyListCreateData(
        allocator: *const c_void,
        property_list: *const c_void,
        format: isize,
        options: usize,
        error: *mut *const c_void,
    ) -> *const CFData;
}

fn create_cf_data(bytes: &[u8]) -> Option<CFRetained<CFData>> {
    let length = isize::try_from(bytes.len()).ok()?;
    let pointer = if bytes.is_empty() {
        ptr::null()
    } else {
        bytes.as_ptr()
    };
    // SAFETY: pointer is valid for length bytes (or null when length is zero) and CFDataCreate copies the buffer.
    unsafe { CFData::new(None, pointer, length) }
}

fn parse_property_list(bytes: &[u8]) -> Option<CFRetained<CFType>> {
    let data = create_cf_data(bytes)?;
    // SAFETY: data is a live CFData and the Create call accepts null out-pointers and returns a +1 retained plist or NULL.
    let raw = unsafe {
        CFPropertyListCreateWithData(ptr::null(), &data, 0, ptr::null_mut(), ptr::null_mut())
    };
    owned_cf_type_from_raw(raw)
}

/// Read one boolean key from a property-list byte buffer.
pub(crate) fn plist_bool(bytes: &[u8], key: &str) -> Option<bool> {
    let root = parse_property_list(bytes)?;
    let dictionary = root.downcast::<CFDictionary>().ok()?;
    let typed = {
        // SAFETY: property-list dictionaries use CFString keys and CFType values.
        unsafe { dictionary.cast_unchecked::<CFString, CFType>() }
    };
    let cf_key = CFString::from_str(key);
    let value = typed.get(&cf_key)?;
    value.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool)
}

fn mutable_dictionary(existing: Option<&[u8]>) -> Option<CFRetained<CFMutableDictionary>> {
    match existing {
        Some(bytes) => {
            let root = parse_property_list(bytes)?;
            let dictionary = root.downcast::<CFDictionary>().ok()?;
            // SAFETY: dictionary is a live CFDictionary and the copy call returns a +1 mutable copy or NULL.
            unsafe { CFMutableDictionary::new_copy(None, 0, Some(&dictionary)) }
        }
        None => {
            let key_callbacks = ptr::addr_of!(kCFTypeDictionaryKeyCallBacks);
            let value_callbacks = ptr::addr_of!(kCFTypeDictionaryValueCallBacks);
            // SAFETY: both callback structures are process-lifetime CoreFoundation statics.
            unsafe { CFMutableDictionary::new(None, 0, key_callbacks, value_callbacks) }
        }
    }
}

fn serialize_property_list(mutable: &CFRetained<CFMutableDictionary>) -> Option<Vec<u8>> {
    // SAFETY: mutable is a live property-list dictionary and the CreateData call returns a +1 retained CFData or NULL.
    let raw = unsafe {
        CFPropertyListCreateData(
            ptr::null(),
            CFRetained::as_ptr(mutable).as_ptr().cast::<c_void>(),
            XML_PLIST_FORMAT,
            0,
            ptr::null_mut(),
        )
    };
    let pointer = NonNull::new(raw.cast_mut())?;
    let pointer = pointer.cast::<CFData>();
    // SAFETY: the Create rule returned one +1 retained CFData and CFRetained adopts it once.
    let data = unsafe { CFRetained::from_raw(pointer) };
    let length = usize::try_from(data.length()).ok()?;
    if length == 0 {
        return Some(Vec::new());
    }
    // SAFETY: data is a live CFData holding `length` bytes at byte_ptr.
    let slice = unsafe { std::slice::from_raw_parts(data.byte_ptr(), length) };
    Some(slice.to_vec())
}

/// Set one boolean key in an existing or new property list and return XML bytes.
pub(crate) fn plist_set_bool(existing: Option<&[u8]>, key: &str, value: bool) -> Option<Vec<u8>> {
    let mutable = mutable_dictionary(existing)?;
    let cf_key = CFString::from_str(key);
    let cf_value = CFBoolean::new(value);
    // SAFETY: mutable is a live mutable CFDictionary, cf_key a live CFString and cf_value a process-lifetime CFBoolean.
    unsafe {
        CFMutableDictionary::set_value(
            Some(&mutable),
            CFRetained::as_ptr(&cf_key).as_ptr().cast::<c_void>(),
            (cf_value as *const CFBoolean).cast::<c_void>(),
        );
    }
    serialize_property_list(&mutable)
}

/// Remove one key from an existing property list and return XML bytes.
pub(crate) fn plist_remove_key(existing: &[u8], key: &str) -> Option<Vec<u8>> {
    let mutable = mutable_dictionary(Some(existing))?;
    let cf_key = CFString::from_str(key);
    // SAFETY: mutable is a live mutable CFDictionary and cf_key is a live CFString.
    unsafe {
        CFMutableDictionary::remove_value(
            Some(&mutable),
            CFRetained::as_ptr(&cf_key).as_ptr().cast::<c_void>(),
        );
    }
    serialize_property_list(&mutable)
}

// --- ServiceManagement launch agent (RE7 RT69) ----------------------------

/// The raw outcome of one ServiceManagement launch agent call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SmAgentOutcome {
    /// ServiceManagement accepted the call.
    Success,
    /// ServiceManagement returned an NSError with this code.
    ErrorCode(isize),
    /// The SMAppService class or service object is unavailable.
    Unavailable,
}

#[link(name = "ServiceManagement", kind = "framework")]
// SAFETY: The framework link loads the ServiceManagement ObjC class SMAppService resolved at runtime by name.
unsafe extern "C" {}

fn sm_agent_service(plist_name: &str) -> Option<Retained<AnyObject>> {
    let class = AnyClass::get(c"SMAppService")?;
    let plist = NSString::from_str(plist_name);
    // SAFETY: `class` is the live SMAppService class and `plist` is a live NSString; agentServiceWithPlistName: returns a +0 autoreleased SMAppService instance or nil, which the Retained return retains.
    unsafe { msg_send![class, agentServiceWithPlistName: &*plist] }
}

fn sm_error_code(error: &NSObject) -> isize {
    // SAFETY: `error` is a live NSError object returned by SMAppService and `code` returns its plain NSInteger code.
    unsafe { msg_send![error, code] }
}

fn sm_bool_outcome(outcome: Result<(), Retained<NSObject>>) -> SmAgentOutcome {
    match outcome {
        Ok(()) => SmAgentOutcome::Success,
        Err(error) => SmAgentOutcome::ErrorCode(sm_error_code(&error)),
    }
}

/// Register the bundled launch agent plist through `SMAppService`.
pub(crate) fn sm_launch_agent_register(plist_name: &str) -> SmAgentOutcome {
    let Some(service) = sm_agent_service(plist_name) else {
        return SmAgentOutcome::Unavailable;
    };
    // SAFETY: `service` is a live SMAppService instance; the trailing `_` passes a stack NSError out pointer to registerAndReturnError: and turns a NO result into Err.
    let outcome: Result<(), Retained<NSObject>> =
        unsafe { msg_send![&*service, registerAndReturnError: _] };
    sm_bool_outcome(outcome)
}

/// Unregister the bundled launch agent plist through `SMAppService`.
pub(crate) fn sm_launch_agent_unregister(plist_name: &str) -> SmAgentOutcome {
    let Some(service) = sm_agent_service(plist_name) else {
        return SmAgentOutcome::Unavailable;
    };
    // SAFETY: `service` is a live SMAppService instance; the trailing `_` passes a stack NSError out pointer to unregisterAndReturnError: and turns a NO result into Err.
    let outcome: Result<(), Retained<NSObject>> =
        unsafe { msg_send![&*service, unregisterAndReturnError: _] };
    sm_bool_outcome(outcome)
}

/// Return the raw `SMAppServiceStatus` value for the bundled launch agent plist.
pub(crate) fn sm_launch_agent_status(plist_name: &str) -> Option<isize> {
    let service = sm_agent_service(plist_name)?;
    // SAFETY: `service` is a live SMAppService instance and `status` returns its plain SMAppServiceStatus integer.
    Some(unsafe { msg_send![&*service, status] })
}

// --- Single-instance lock and shutdown signals (RE7 RT70) ----------------

/// Try to take a non-blocking exclusive `flock` on `fd`.
///
/// Return `Ok(true)` when the lock was taken, `Ok(false)` when another open
/// file description holds it, and the I/O error otherwise.
pub(crate) fn flock_exclusive_nonblocking(fd: RawFd) -> io::Result<bool> {
    // SAFETY: `fd` is an open file descriptor owned by the caller; `flock` takes no pointer and only changes the lock state of that descriptor.
    let status = unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) };
    if status == 0 {
        return Ok(true);
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(libc::EWOULDBLOCK) {
        Ok(false)
    } else {
        Err(error)
    }
}

/// Record a shutdown signal; the installed signal handler calls this function.
pub(crate) extern "C" fn handle_shutdown_signal(_signal: libc::c_int) {
    crate::signals::SHUTDOWN_REQUESTED.store(true, Ordering::SeqCst);
}

/// The previous SIGTERM and SIGINT dispositions, restored on drop.
pub(crate) struct SavedSignalDispositions {
    previous: Vec<(libc::c_int, libc::sigaction)>,
}

impl Drop for SavedSignalDispositions {
    fn drop(&mut self) {
        for (signal, action) in &self.previous {
            // SAFETY: `signal` is SIGTERM or SIGINT and `action` is the disposition that `sigaction` returned when our handler was installed, so restoring it writes no pointer and only resets that signal.
            unsafe {
                libc::sigaction(*signal, action, ptr::null_mut());
            }
        }
    }
}

/// Install `handle_shutdown_signal` for SIGTERM and SIGINT.
///
/// Return a guard that restores the previous dispositions on drop.
///
/// # Errors
///
/// Return the `sigaction` errno when installing a handler fails.
pub(crate) fn install_shutdown_signal_handlers() -> Result<SavedSignalDispositions, i32> {
    let mut guard = SavedSignalDispositions {
        previous: Vec::with_capacity(2),
    };
    for signal in [libc::SIGTERM, libc::SIGINT] {
        let old = install_signal_handler(signal)?;
        guard.previous.push((signal, old));
    }
    Ok(guard)
}

/// Install the shutdown handler for one signal and return the old disposition.
fn install_signal_handler(signal: libc::c_int) -> Result<libc::sigaction, i32> {
    // SAFETY: `libc::sigaction` is a plain C struct of integer fields, so an all-zero value is a valid initial value before its fields are set.
    let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
    action.sa_sigaction = handle_shutdown_signal as *const () as usize;
    action.sa_flags = 0;
    // SAFETY: `action.sa_mask` is a valid writable `sigset_t`; `sigemptyset` initialises it and dereferences no other pointer.
    unsafe { libc::sigemptyset(&mut action.sa_mask) };
    // SAFETY: `libc::sigaction` is a plain C struct of integer fields, so an all-zero value is a valid initial value for the out-parameter.
    let mut previous: libc::sigaction = unsafe { std::mem::zeroed() };
    // SAFETY: `signal` is SIGTERM or SIGINT, `action` is a fully initialised `sigaction` whose handler only stores into an `AtomicBool`, and `previous` is a distinct writable out pointer.
    let status = unsafe { libc::sigaction(signal, &action, &mut previous) };
    if status == 0 {
        Ok(previous)
    } else {
        Err(io::Error::last_os_error()
            .raw_os_error()
            .unwrap_or(libc::EINVAL))
    }
}

/// Read the current disposition of `signal` for the signal tests.
#[cfg(test)]
pub(crate) fn test_signal_disposition(signal: libc::c_int) -> usize {
    // SAFETY: `libc::sigaction` is a plain C struct of integer fields, so an all-zero value is a valid initial value for the out-parameter.
    let mut current: libc::sigaction = unsafe { std::mem::zeroed() };
    // SAFETY: `signal` is SIGTERM or SIGINT, the new action is null so nothing is installed, and `current` is a distinct writable out pointer.
    let _status = unsafe { libc::sigaction(signal, ptr::null(), &mut current) };
    current.sa_sigaction
}

/// Set the disposition of `signal` for the signal tests.
#[cfg(test)]
pub(crate) fn set_test_signal_disposition(signal: libc::c_int, handler: usize) {
    // SAFETY: `libc::sigaction` is a plain C struct of integer fields, so an all-zero value is a valid initial value before its fields are set.
    let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
    action.sa_sigaction = handler;
    action.sa_flags = 0;
    // SAFETY: `action.sa_mask` is a valid writable `sigset_t`; `sigemptyset` initialises it and dereferences no other pointer.
    unsafe { libc::sigemptyset(&mut action.sa_mask) };
    // SAFETY: `signal` is SIGTERM or SIGINT, `action` is a fully initialised `sigaction` with a caller-supplied handler value, and the old out pointer is null.
    unsafe { libc::sigaction(signal, &action, ptr::null_mut()) };
}

#[cfg(test)]
mod tests;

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

use std::ffi::c_void;
use std::fmt;
use std::ptr::{self, NonNull};

use cu_core::platform::{PlatformError, WindowBounds};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CFURL, CGPoint,
    CGRect, CGSize,
};
use objc2_core_graphics::{
    CGPreflightScreenCaptureAccess, CGWindowListCopyWindowInfo, CGWindowListOption, kCGNullWindowID,
};

use crate::ax::attrs::{AttributeMap, BULK_ATTRIBUTE_NAMES, RawValue};

/// The AXValue type code for a `CGPoint`.
const AX_VALUE_TYPE_POINT: u32 = 1;

/// The AXValue type code for a `CGSize`.
const AX_VALUE_TYPE_SIZE: u32 = 2;

/// The AXValue type code for a `CGRect`.
const AX_VALUE_TYPE_RECT: u32 = 3;

/// The AXValue type code for a boxed AXError payload.
const AX_VALUE_TYPE_ERROR: u32 = 5;

/// The settled AX status code for success.
const AX_SUCCESS: i32 = 0;

/// The CFBoolean bit for true.
const CF_TRUE: u8 = 1;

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
    fn AXValueGetTypeID() -> usize;
    fn AXValueGetType(value: *const c_void) -> u32;
    fn AXValueGetValue(value: *const c_void, kind: u32, out: *mut c_void) -> u8;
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
}

// --- Thin real bindings ---------------------------------------------------

/// Return the accessibility trust state without prompting.
#[must_use]
pub(crate) fn accessibility_trusted() -> bool {
    // SAFETY: AXIsProcessTrusted takes no arguments, dereferences no pointer and never prompts.
    let trusted = unsafe { AXIsProcessTrusted() };
    trusted != 0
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
    let elements = decode_cf_array(value, |item| Some(AxElement::from_owned_cf(item)));
    (AX_SUCCESS, elements)
}

/// Copy an AX element-array attribute (for example `AXChildren` or `AXWindows`).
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

#[cfg(test)]
mod tests;

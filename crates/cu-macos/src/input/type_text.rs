// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS `type_text` host over the existing AX reader and pid-scoped
//! input layer (RE4 RT38).
//!
//! Readback uses `crate::ffi`'s AX attribute reads and the existing `ax`
//! attribute types. The base keyboard delivery body and the AX string write
//! are not decompiled (Gap 43), so those seams degrade to a typed refusal
//! instead of inventing a delivery path. No global post, low-level HID call or
//! cursor warp exists here.

use std::sync::Arc;
use std::time::Duration;

use cu_core::input::type_text::{
    AxRedelivery, AxRedeliveryRequest, FieldSnapshot, SubmitOutcome, TypeTextHost, TypeTextTarget,
    UsedBackend, WriteInput, WriteOutcome, normalize_text,
};
use cu_core::platform::{AppLabel, EventBoundary, InputEvent, PlatformError};
use objc2_app_kit::NSWorkspace;

use super::key_batch::FLAG_CMD;
use super::post::MacInput;
use crate::ax::attrs::RawValue;
use crate::ax::chromium::classify_app_label;
use crate::ffi::{AxElement, create_application, set_messaging_timeout};

/// The macOS virtual key code for Return.
const RETURN_KEY_CODE: u16 = 36;

/// The macOS virtual key code for the `a` key (`cmd+a` select-all).
pub(crate) const KEYCODE_A: u16 = 0;

/// The macOS virtual key code for Delete.
pub(crate) const KEYCODE_DELETE: u16 = 51;

/// The per-call AX messaging timeout in seconds.
const AX_TIMEOUT_SECONDS: f32 = 0.2;

/// The AX attribute that names the focused element.
const FOCUSED_ELEMENT_ATTRIBUTE: &str = "AXFocusedUIElement";

/// The AX attributes read for the target field.
const ROLE_ATTRIBUTE: &str = "AXRole";
const VALUE_ATTRIBUTE: &str = "AXValue";
const PLACEHOLDER_ATTRIBUTE: &str = "AXPlaceholderValue";

type FrontmostFn = dyn Fn() -> Option<i32> + Send + Sync;
type ReadFn = dyn Fn(i32, &TypeTextTarget) -> FieldSnapshot + Send + Sync;
type WriteFn = dyn Fn(i32, &WriteInput) -> Result<WriteOutcome, PlatformError> + Send + Sync;
type RedeliverFn = dyn Fn(i32, &AxRedeliveryRequest) -> AxRedelivery + Send + Sync;
type RendererFn = dyn Fn(i32) -> bool + Send + Sync;
type SubmitFn = dyn Fn(i32) -> SubmitOutcome + Send + Sync;
type SleepFn = dyn Fn(Duration) + Send + Sync;

/// Hold the injected callbacks that back [`MacTypeTextHost`].
#[derive(Clone)]
pub(crate) struct TypeTextSeams {
    pub(crate) frontmost: Arc<FrontmostFn>,
    pub(crate) read_field: Arc<ReadFn>,
    pub(crate) write_text: Arc<WriteFn>,
    pub(crate) ax_redeliver: Arc<RedeliverFn>,
    pub(crate) renderer: Arc<RendererFn>,
    pub(crate) submit: Arc<SubmitFn>,
    pub(crate) sleep: Arc<SleepFn>,
}

/// The macOS host that implements the core `type_text` seam.
#[derive(Clone)]
pub struct MacTypeTextHost {
    seams: TypeTextSeams,
}

impl std::fmt::Debug for MacTypeTextHost {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MacTypeTextHost")
            .finish_non_exhaustive()
    }
}

impl MacTypeTextHost {
    /// Build the host wired to the live macOS platform seams.
    #[must_use]
    pub fn system() -> Self {
        Self {
            seams: system_seams(),
        }
    }

    #[cfg(test)]
    fn with_seams(seams: TypeTextSeams) -> Self {
        Self { seams }
    }
}

impl TypeTextHost for MacTypeTextHost {
    fn frontmost_pid(&self) -> Option<i32> {
        (self.seams.frontmost)()
    }

    fn read_field(&self, pid: i32, target: &TypeTextTarget) -> FieldSnapshot {
        (self.seams.read_field)(pid, target)
    }

    fn write_text(&self, pid: i32, input: &WriteInput) -> Result<WriteOutcome, PlatformError> {
        (self.seams.write_text)(pid, input)
    }

    fn ax_redeliver(&self, pid: i32, input: &AxRedeliveryRequest) -> AxRedelivery {
        (self.seams.ax_redeliver)(pid, input)
    }

    fn renderer_editing_family(&self, pid: i32) -> bool {
        (self.seams.renderer)(pid)
    }

    fn submit(&self, pid: i32) -> SubmitOutcome {
        (self.seams.submit)(pid)
    }

    fn sleep(&self, duration: Duration) {
        (self.seams.sleep)(duration);
    }
}

fn system_seams() -> TypeTextSeams {
    TypeTextSeams {
        frontmost: Arc::new(system_frontmost_pid),
        read_field: Arc::new(system_read_field),
        write_text: Arc::new(system_write_text),
        ax_redeliver: Arc::new(system_redeliver),
        renderer: Arc::new(system_renderer),
        submit: Arc::new(system_submit),
        sleep: Arc::new(std::thread::sleep),
    }
}

fn system_frontmost_pid() -> Option<i32> {
    NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .map(|application| application.processIdentifier())
}

fn system_app_label(pid: i32) -> Option<AppLabel> {
    let workspace = NSWorkspace::sharedWorkspace();
    let applications = workspace.runningApplications();
    applications
        .iter()
        .find(|application| application.processIdentifier() == pid)
        .map(|application| AppLabel {
            bundle_id: application
                .bundleIdentifier()
                .map(|value| value.to_string()),
            name: application.localizedName().map(|value| value.to_string()),
        })
}

fn system_renderer(pid: i32) -> bool {
    let label = system_app_label(pid);
    renderer_from_label(label.as_ref())
}

/// Return true when the app label names a renderer editing family.
#[must_use]
pub(crate) fn renderer_from_label(label: Option<&AppLabel>) -> bool {
    let classification = classify_app_label(label);
    classification.is_electron
        || classification.has_cef
        || classification.has_chromium_input_surface
}

/// Return the focused element of `pid`, when the AX read succeeds.
fn focused_element(pid: i32) -> Option<AxElement> {
    let app = create_application(pid).ok()?;
    set_messaging_timeout(&app, AX_TIMEOUT_SECONDS).ok()?;
    crate::ffi::copy_attribute_elements(&app, FOCUSED_ELEMENT_ATTRIBUTE)
        .ok()?
        .into_iter()
        .next()
}

fn system_read_field(pid: i32, target: &TypeTextTarget) -> FieldSnapshot {
    read_field_with(
        indexed_element(pid, target.index),
        || focused_element(pid),
        |element, name| crate::ffi::copy_attribute_raw(element, name).1,
    )
}

/// Read one field snapshot from the indexed target element, falling back to
/// the focused element only when no indexed element resolves.
pub(crate) fn read_field_with<H>(
    indexed: Option<H>,
    focused: impl FnOnce() -> Option<H>,
    read: impl Fn(&H, &str) -> Option<RawValue>,
) -> FieldSnapshot {
    let Some(element) = indexed.or_else(focused) else {
        return FieldSnapshot::default();
    };
    FieldSnapshot {
        value: string_from_raw(read(&element, VALUE_ATTRIBUTE)),
        selection: None,
        role: string_from_raw(read(&element, ROLE_ATTRIBUTE)),
        placeholder: string_from_raw(read(&element, PLACEHOLDER_ATTRIBUTE)),
    }
}

/// Map one raw AX attribute value to a string.
#[must_use]
pub(crate) fn string_from_raw(value: Option<RawValue>) -> Option<String> {
    match value {
        Some(RawValue::String(text)) => Some(text),
        Some(_) | None => None,
    }
}

/// One keycode press derived from the layout table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeycodePress {
    /// The virtual key code.
    pub(crate) keycode: u16,
    /// The raw layout flag word.
    pub(crate) raw_flags: u32,
    /// The CoreGraphics modifier mask computed from the raw flags.
    pub(crate) modifiers: u64,
    /// The normalized UTF-16 unit as a string.
    pub(crate) character: Option<String>,
}

/// One segment of keycode presses or literal text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TextSegment {
    /// Consecutive keycode presses.
    Keycodes(Vec<KeycodePress>),
    /// Consecutive literal UTF-16 units.
    Text(String),
}

/// Compute the CoreGraphics modifier mask from a layout flag word.
#[must_use]
pub(crate) fn layout_modifier_flags(raw_flags: u32) -> u64 {
    let mut mask = 0_u64;
    if raw_flags & (1 << 9) != 0 {
        mask |= 0x0002_0000;
    }
    if raw_flags & (1 << 11) != 0 {
        mask |= 0x0008_0000;
    }
    if raw_flags & (1 << 12) != 0 {
        mask |= 0x0004_0000;
    }
    mask
}

/// Split text into keycode presses and literal text segments.
///
/// Each UTF-16 unit is looked up in the layout table after normalizing LF to
/// CR for the lookup only; a miss keeps the original unit in the literal text
/// buffer.
#[must_use]
pub(crate) fn keycode_text_segments(
    text: &str,
    lookup: impl Fn(u16) -> Option<(u16, u32)>,
) -> Vec<TextSegment> {
    let mut segments = Vec::new();
    let mut pending_text: Vec<u16> = Vec::new();
    let mut pending_keys: Vec<KeycodePress> = Vec::new();
    for unit in text.encode_utf16() {
        let lookup_unit = if unit == 0x000A { 0x000D } else { unit };
        match lookup(lookup_unit) {
            None => {
                if !pending_keys.is_empty() {
                    segments.push(TextSegment::Keycodes(std::mem::take(&mut pending_keys)));
                }
                pending_text.push(unit);
            }
            Some((keycode, raw_flags)) => {
                if !pending_text.is_empty() {
                    segments.push(TextSegment::Text(String::from_utf16_lossy(&pending_text)));
                    pending_text.clear();
                }
                pending_keys.push(KeycodePress {
                    keycode,
                    raw_flags,
                    modifiers: layout_modifier_flags(raw_flags),
                    character: Some(String::from_utf16_lossy(&[lookup_unit])),
                });
            }
        }
    }
    if !pending_keys.is_empty() {
        segments.push(TextSegment::Keycodes(pending_keys));
    }
    if !pending_text.is_empty() {
        segments.push(TextSegment::Text(String::from_utf16_lossy(&pending_text)));
    }
    segments
}

type PostKeyFn = dyn Fn(i32, u16, u64) -> Result<(), PlatformError> + Send + Sync;
type PostTextFn = dyn Fn(i32, &str) -> Result<(), PlatformError> + Send + Sync;
type LayoutLookupFn = dyn Fn(u16) -> Option<(u16, u32)> + Send + Sync;
type ReadValueFn = dyn Fn(i32) -> Option<String> + Send + Sync;
type SelectionMatchesFn = dyn Fn(i32) -> bool + Send + Sync;

/// The injected platform operations for one adaptive text write.
#[derive(Clone)]
pub(crate) struct WriteBackend {
    /// Post one key press with modifier flags.
    pub(crate) post_key: Arc<PostKeyFn>,
    /// Post literal Unicode text.
    pub(crate) post_text: Arc<PostTextFn>,
    /// Look up one normalized UTF-16 unit in the layout table.
    pub(crate) layout_lookup: Arc<LayoutLookupFn>,
    /// Read the target field value after a clear.
    pub(crate) read_value: Arc<ReadValueFn>,
    /// Return true when the whole field is selected after select-all.
    pub(crate) selection_matches: Arc<SelectionMatchesFn>,
}

/// Run the adaptive text write through injected platform operations.
///
/// # Errors
///
/// Return [`PlatformError::Unavailable`] when a key or text post fails or when
/// the clear replacement cannot be verified.
pub(crate) fn write_text_with(
    pid: i32,
    input: &WriteInput,
    backend: &WriteBackend,
) -> Result<WriteOutcome, PlatformError> {
    if input.request.clear {
        (backend.post_key)(pid, KEYCODE_A, FLAG_CMD)?;
        if !(backend.selection_matches)(pid) {
            // The host seam has no richer refusal channel, so an unverified
            // full-field selection stops before Delete or typing.
            return Err(PlatformError::Unavailable);
        }
        (backend.post_key)(pid, KEYCODE_DELETE, 0)?;
        let cleared = (backend.read_value)(pid).is_some_and(|value| value.is_empty());
        if !cleared {
            // The delete did not clear the target value; refuse rather than type.
            return Err(PlatformError::Unavailable);
        }
    }
    let segments = keycode_text_segments(&input.request.text, |unit| (backend.layout_lookup)(unit));
    for segment in segments {
        match segment {
            TextSegment::Keycodes(presses) => {
                for press in presses {
                    (backend.post_key)(pid, press.keycode, press.modifiers)?;
                }
            }
            TextSegment::Text(text) => (backend.post_text)(pid, &text)?,
        }
    }
    Ok(WriteOutcome {
        used_backend: UsedBackend::AxInsert,
    })
}

/// Resolve one indexed element from the cached snapshot handle or a fresh path resolve.
pub(crate) fn indexed_element_with<H>(
    index: i64,
    cached: impl FnOnce(i64) -> Option<u64>,
    by_handle: impl FnOnce(u64) -> Option<H>,
    path: impl FnOnce(i64) -> Option<Vec<i64>>,
    resolve: impl FnOnce(&[i64]) -> Option<H>,
) -> Option<H> {
    if let Some(handle) = cached(index) {
        if let Some(element) = by_handle(handle) {
            return Some(element);
        }
    }
    let path = path(index)?;
    resolve(&path)
}

fn indexed_element(pid: i32, index: i64) -> Option<AxElement> {
    indexed_element_with(
        index,
        |index| crate::ffi::cached_element_handle(pid, index),
        crate::ffi::element_by_handle,
        |index| crate::ffi::cached_node_path(pid, index),
        |path| crate::ffi::resolve_element(pid, path).ok(),
    )
}

fn write_target_element(pid: i32, index: Option<i64>) -> Option<AxElement> {
    match index {
        Some(index) => indexed_element(pid, index),
        None => focused_element(pid),
    }
}

fn target_ax_value(pid: i32, index: Option<i64>) -> Option<String> {
    let element = write_target_element(pid, index)?;
    string_from_raw(crate::ffi::copy_attribute_raw(&element, VALUE_ATTRIBUTE).1)
}

fn full_field_selected(pid: i32, index: Option<i64>) -> bool {
    let Some(element) = write_target_element(pid, index) else {
        return false;
    };
    let Some(value) = string_from_raw(crate::ffi::copy_attribute_raw(&element, VALUE_ATTRIBUTE).1)
    else {
        return false;
    };
    let Some((location, length)) = crate::ffi::copy_selected_text_range(&element) else {
        return false;
    };
    location == 0 && length == value.encode_utf16().count()
}

/// Focus the indexed write target before any key is posted.
pub(crate) fn focus_indexed_target_with<H>(
    index: Option<i64>,
    resolve: impl FnOnce(i64) -> Option<H>,
    focus: impl FnOnce(&H) -> bool,
) -> Result<(), PlatformError> {
    let Some(index) = index else {
        return Ok(());
    };
    let element = resolve(index).ok_or(PlatformError::Unavailable)?;
    if focus(&element) {
        Ok(())
    } else {
        Err(PlatformError::Unavailable)
    }
}

/// Focus one element through `AXPress`, falling back to `AXFocused`.
pub(crate) fn focus_element_with<H>(
    element: &H,
    press: impl FnOnce(&H) -> bool,
    set_focused: impl FnOnce(&H) -> bool,
) -> bool {
    if press(element) {
        true
    } else {
        set_focused(element)
    }
}

fn focus_target_element(element: &AxElement) -> bool {
    focus_element_with(
        element,
        |target| crate::ffi::perform_action(target, "AXPress").is_ok(),
        |target| crate::ffi::set_bool_attribute(target, "AXFocused", true).is_ok(),
    )
}

fn system_write_text(pid: i32, input: &WriteInput) -> Result<WriteOutcome, PlatformError> {
    let index = input.request.index;
    focus_indexed_target_with(
        index,
        |index| indexed_element(pid, index),
        focus_target_element,
    )?;
    // The keyboard layout translator table is not part of the supplied
    // decompilation notes; the documented miss path carries every character
    // as literal text through `CGEventKeyboardSetUnicodeString`.
    let backend = WriteBackend {
        post_key: Arc::new(|pid, keycode, flags| {
            crate::ffi::post_key_press(pid, keycode, flags).map_err(PlatformError::from)
        }),
        post_text: Arc::new(|pid, text| {
            crate::ffi::post_unicode_text(pid, text).map_err(PlatformError::from)
        }),
        layout_lookup: Arc::new(|_unit: u16| None),
        read_value: Arc::new(move |pid: i32| target_ax_value(pid, index)),
        selection_matches: Arc::new(move |pid: i32| full_field_selected(pid, index)),
    };
    write_text_with(pid, input, &backend)
}

/// Run one AX redelivery through injected element callbacks.
#[must_use]
pub(crate) fn redeliver_with<H>(
    pid: i32,
    input: &AxRedeliveryRequest,
    resolve: impl FnOnce(i32, i64, Option<u32>) -> Option<H>,
    refuse: impl FnOnce(&H) -> bool,
    write_value: impl FnOnce(&H, &str) -> bool,
    read_value: impl FnOnce(&H) -> Option<String>,
) -> AxRedelivery {
    let Some(element) = resolve(pid, input.index, input.window_id) else {
        return AxRedelivery::LiveEditorMissing;
    };
    if refuse(&element) {
        return AxRedelivery::RefusedEditingCommands;
    }
    if !write_value(&element, &input.expected) {
        return AxRedelivery::DidNotVerify;
    }
    match read_value(&element) {
        Some(observed) if normalize_text(&observed) == normalize_text(&input.expected) => {
            AxRedelivery::Written
        }
        Some(_) | None => AxRedelivery::DidNotVerify,
    }
}

fn system_redeliver(pid: i32, input: &AxRedeliveryRequest) -> AxRedelivery {
    redeliver_with(
        pid,
        input,
        |pid, index, _window_id| {
            crate::ffi::cached_element_handle(pid, index).and_then(crate::ffi::element_by_handle)
        },
        |_element| {
            // The exact renderer-editing refusal predicate is not in the
            // supplied notes, so the documented AXValue write path runs.
            false
        },
        |element, value| crate::ffi::set_string_attribute(element, VALUE_ATTRIBUTE, value).is_ok(),
        |element| string_from_raw(crate::ffi::copy_attribute_raw(element, VALUE_ATTRIBUTE).1),
    )
}

/// Return the submit outcome from the focus check and the Return delivery.
#[must_use]
pub(crate) fn submit_outcome_with(
    focused: impl FnOnce() -> bool,
    deliver: impl FnOnce() -> Result<(), PlatformError>,
) -> SubmitOutcome {
    if !focused() {
        return SubmitOutcome::LiveEditorMissing;
    }
    match deliver() {
        Ok(()) => SubmitOutcome::Delivered,
        Err(error) => SubmitOutcome::DeliveryFailed(error),
    }
}

fn system_submit(pid: i32) -> SubmitOutcome {
    submit_outcome_with(
        || focused_element(pid).is_some(),
        || {
            let input = MacInput::new();
            input.post_to_pid(
                pid,
                &InputEvent::Key {
                    code: RETURN_KEY_CODE,
                },
            )
        },
    )
}

#[cfg(test)]
mod tests;

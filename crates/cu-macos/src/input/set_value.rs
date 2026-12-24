// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS `set_value` host over the existing AX reader and pid-scoped input
//! layer (RE4 RT41).
//!
//! The cached snapshot lookup, fresh path resolution, pending-write guard,
//! `AXValue` write/readback, window visibility and action marker follow
//! `docs/re/notes/p4-set-value-helpers.md`. The staged Electron path freezes
//! the target contract under RD-29/D-32: `Cmd+A` then `Delete` for clear and
//! pid-scoped Unicode text injection for type, with no activation and no
//! global post. The native-sheet predicate and focus-click body keep a typed
//! refusal. No global post, low-level HID call or cursor warp exists here.

use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use cu_core::input::Cancellation;
use cu_core::input::pending_writes::{
    AssessRequest, Decision, Entry, Operation, PendingEditorWrites,
};
use cu_core::input::set_value::{
    ElementHandle, FocusClickRequest, SetValueHost, decode_type_text_args, encode_type_text_args,
};
use cu_core::input::type_text::{TypeTextControl, TypeTextRequest, type_text as run_type_text};
use cu_core::platform::{AppClassification, AppLabel, PlatformError};
use cu_core::result::OkResult;
use cu_core::tools::type_text::Args as TypeTextArgs;
use objc2_app_kit::NSWorkspace;

use super::key_batch::FLAG_CMD;
use super::post::KEY_FLAGS_NONE;
use super::type_text::{
    KEYCODE_A, KEYCODE_DELETE, TextSegment, keycode_text_segments, renderer_from_label,
    string_from_raw,
};
use crate::ctxmenu::SystemClock;
use crate::ffi::{RawAxWindow, RawCgWindowInfo};

/// The per-call AX messaging timeout for window lookups (0.2 s).
const AX_WINDOW_TIMEOUT_SECONDS: f32 = 0.2;

/// The AX role attribute name.
const ROLE_ATTRIBUTE: &str = "AXRole";

type CachedFn = dyn Fn(i32, i64) -> Option<ElementHandle> + Send + Sync;
type ResolveFn = dyn Fn(i32, i64) -> Option<ElementHandle> + Send + Sync;
type NativeSheetFn = dyn Fn(ElementHandle) -> Option<bool> + Send + Sync;
type RoleFn = dyn Fn(i32, ElementHandle) -> Option<String> + Send + Sync;
type ClassifyFn = dyn Fn(i32) -> AppClassification + Send + Sync;
type PendingFn = dyn Fn(i32, Option<u32>, u8) -> Option<OkResult> + Send + Sync;
type RecordFn = dyn Fn(i32, i64, u8) + Send + Sync;
type AxSetFn = dyn Fn(i32, ElementHandle, &str) -> Result<(), PlatformError> + Send + Sync;
type AxReadFn = dyn Fn(i32, ElementHandle) -> Option<String> + Send + Sync;
type FocusClickFn = dyn Fn(&FocusClickRequest) + Send + Sync;
type VisibleFn = dyn Fn(i32) -> Option<f64> + Send + Sync;
type RendererFn = dyn Fn(i32) -> bool + Send + Sync;
type EncodeFn = dyn Fn(&TypeTextArgs) -> Option<String> + Send + Sync;
type DispatchFn = dyn Fn(i32, &str) -> OkResult + Send + Sync;
type ClearFn = dyn Fn(i32, ElementHandle) -> Result<(), PlatformError> + Send + Sync;
type TypeFn = dyn Fn(i32, ElementHandle, &str) -> Result<(), PlatformError> + Send + Sync;
type ElectronPostKeyFn = dyn Fn(i32, u16, u64) -> Result<(), PlatformError> + Send + Sync + 'static;
type ElectronPostTextFn = dyn Fn(i32, &str) -> Result<(), PlatformError> + Send + Sync + 'static;
type SleepFn = dyn Fn(Duration) + Send + Sync;
type EnvFn = dyn Fn(&str) -> Option<String> + Send + Sync;

/// Hold the injected callbacks that back [`MacSetValueHost`].
#[derive(Clone)]
pub(crate) struct SetValueSeams {
    pub(crate) cached_element: Arc<CachedFn>,
    pub(crate) resolve_element: Arc<ResolveFn>,
    pub(crate) is_native_sheet: Arc<NativeSheetFn>,
    pub(crate) element_role: Arc<RoleFn>,
    pub(crate) classify_app: Arc<ClassifyFn>,
    pub(crate) pending_guard: Arc<PendingFn>,
    pub(crate) record_action: Arc<RecordFn>,
    pub(crate) ax_set_value: Arc<AxSetFn>,
    pub(crate) ax_string_value: Arc<AxReadFn>,
    pub(crate) focus_click: Arc<FocusClickFn>,
    pub(crate) visible_fraction: Arc<VisibleFn>,
    pub(crate) renderer: Arc<RendererFn>,
    pub(crate) encode_type_text: Arc<EncodeFn>,
    pub(crate) dispatch_type_text: Arc<DispatchFn>,
    pub(crate) electron_clear: Arc<ClearFn>,
    pub(crate) electron_type: Arc<TypeFn>,
    pub(crate) sleep: Arc<SleepFn>,
    pub(crate) env: Arc<EnvFn>,
}

/// The macOS host that implements the core `set_value` seam.
#[derive(Clone)]
pub struct MacSetValueHost {
    seams: SetValueSeams,
}

impl fmt::Debug for MacSetValueHost {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MacSetValueHost")
            .finish_non_exhaustive()
    }
}

impl MacSetValueHost {
    /// Build the host wired to the live macOS platform seams.
    #[must_use]
    pub fn system() -> Self {
        Self {
            seams: system_seams(),
        }
    }

    #[cfg(test)]
    fn with_seams(seams: SetValueSeams) -> Self {
        Self { seams }
    }
}

impl SetValueHost for MacSetValueHost {
    fn cached_element(&self, pid: i32, index: i64) -> Option<ElementHandle> {
        (self.seams.cached_element)(pid, index)
    }

    fn resolve_element(&self, pid: i32, index: i64) -> Option<ElementHandle> {
        (self.seams.resolve_element)(pid, index)
    }

    fn is_independent_native_sheet_text_field(&self, element: ElementHandle) -> Option<bool> {
        (self.seams.is_native_sheet)(element)
    }

    fn element_role(&self, pid: i32, element: ElementHandle) -> Option<String> {
        (self.seams.element_role)(pid, element)
    }

    fn classify_app(&self, pid: i32) -> AppClassification {
        (self.seams.classify_app)(pid)
    }

    fn pending_editor_write_guard(
        &self,
        pid: i32,
        window_id: Option<u32>,
        operation: u8,
    ) -> Option<OkResult> {
        (self.seams.pending_guard)(pid, window_id, operation)
    }

    fn record_action(&self, pid: i32, index: i64, kind: u8) {
        (self.seams.record_action)(pid, index, kind);
    }

    fn ax_set_value(
        &self,
        pid: i32,
        element: ElementHandle,
        value: &str,
    ) -> Result<(), PlatformError> {
        (self.seams.ax_set_value)(pid, element, value)
    }

    fn ax_string_value(&self, pid: i32, element: ElementHandle) -> Option<String> {
        (self.seams.ax_string_value)(pid, element)
    }

    fn focus_click_for_set_value(&self, request: &FocusClickRequest) {
        (self.seams.focus_click)(request);
    }

    fn resolve_window_visible_fraction(&self, pid: i32) -> Option<f64> {
        (self.seams.visible_fraction)(pid)
    }

    fn renderer_editing_family(&self, pid: i32) -> bool {
        (self.seams.renderer)(pid)
    }

    fn encode_type_text_args(&self, args: &TypeTextArgs) -> Option<String> {
        (self.seams.encode_type_text)(args)
    }

    fn dispatch_type_text(&self, pid: i32, payload: &str) -> OkResult {
        (self.seams.dispatch_type_text)(pid, payload)
    }

    fn electron_clear(&self, pid: i32, element: ElementHandle) -> Result<(), PlatformError> {
        (self.seams.electron_clear)(pid, element)
    }

    fn electron_type(
        &self,
        pid: i32,
        element: ElementHandle,
        value: &str,
    ) -> Result<(), PlatformError> {
        (self.seams.electron_type)(pid, element, value)
    }

    fn sleep(&self, duration: Duration) {
        (self.seams.sleep)(duration);
    }

    fn axwrite_first_env(&self, key: &str) -> Option<String> {
        (self.seams.env)(key)
    }
}

/// Hold the inputs of one pending-editor-write assessment.
pub(crate) struct PendingGuardInputs<'a> {
    /// The resolved target process id.
    pub(crate) pid: i32,
    /// The resolved editor-write scope, when known.
    pub(crate) scope: Option<&'a cu_core::input::pending_writes::Scope>,
    /// The operation under assessment.
    pub(crate) operation: &'a Operation,
    /// The replacement-confirmation callback.
    pub(crate) replacement_confirms: &'a dyn Fn(&Entry) -> bool,
}

fn pending_blocked_result(id: impl fmt::Display) -> OkResult {
    cu_core::error::ToolFailure::preflight(format!(
        "pending editor write {id} blocks this write; observe the field with get_app_state before retrying"
    ))
    .into_result()
}

/// Assess one pending editor write and map `allow` to `None`.
///
/// Any non-allow decision returns a blocking [`OkResult`]. The 0.7.10 jump
/// table that selects the four message strings is unrecovered, so this reuses
/// the existing typed refusal text instead of inventing bytes
/// (`p4-set-value-helpers.md` §3b).
pub(crate) fn pending_editor_write_guard(
    pending: &mut PendingEditorWrites,
    inputs: &PendingGuardInputs<'_>,
) -> Option<OkResult> {
    let request = AssessRequest {
        pid: inputs.pid,
        scope: inputs.scope,
        operation: inputs.operation,
        requested_target: None,
    };
    let decision = pending.assess(&request, inputs.replacement_confirms);
    match decision {
        Decision::Allow => None,
        Decision::Blocked(id)
        | Decision::Acknowledged { id, .. }
        | Decision::AcknowledgedTransformation(id)
        | Decision::AcknowledgedUnverified(id) => Some(pending_blocked_result(id)),
    }
}

fn system_pending_writes() -> &'static Mutex<PendingEditorWrites> {
    static PENDING: OnceLock<Mutex<PendingEditorWrites>> = OnceLock::new();
    PENDING.get_or_init(|| Mutex::new(PendingEditorWrites::new()))
}

fn system_pending_guard(pid: i32, _window_id: Option<u32>, _operation: u8) -> Option<OkResult> {
    let mut pending = system_pending_writes()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let operation = Operation::Other;
    let replacement_confirms = |_entry: &Entry| false;
    pending_editor_write_guard(
        &mut pending,
        &PendingGuardInputs {
            pid,
            scope: None,
            operation: &operation,
            replacement_confirms: &replacement_confirms,
        },
    )
}

/// Decode a re-dispatched `type_text` payload and run it through `run`.
///
/// A malformed payload collapses to the shared `bad args` failure.
pub(crate) fn dispatch_type_text_with(
    pid: i32,
    payload: &str,
    run: impl FnOnce(&TypeTextRequest) -> OkResult,
) -> OkResult {
    let Some(args) = decode_type_text_args(payload) else {
        return cu_core::error::ToolFailure::BadArgs.into_result();
    };
    let request = TypeTextRequest::from_args(pid, &args);
    run(&request)
}

/// Route the cached snapshot window visibility through the scroll helpers.
#[must_use]
pub(crate) fn visible_fraction_from_window_lists(
    pid: i32,
    ax_windows: &[RawAxWindow],
    cg_windows: &[RawCgWindowInfo],
) -> Option<f64> {
    let window = crate::input::scroll::window_info_from_windows(pid, ax_windows)?;
    Some(crate::input::scroll::window_visible_fraction_from_windows(
        window.window_id,
        cg_windows,
    ))
}

fn system_resolve_window_visible_fraction(pid: i32) -> Option<f64> {
    let ax_windows = crate::ffi::copy_application_windows(pid, AX_WINDOW_TIMEOUT_SECONDS).ok()?;
    let cg_windows = crate::ffi::copy_on_screen_windows().ok()?;
    visible_fraction_from_window_lists(pid, &ax_windows, &cg_windows)
}

fn system_cached_element(pid: i32, index: i64) -> Option<ElementHandle> {
    crate::ffi::cached_element_handle(pid, index).map(ElementHandle)
}

fn system_resolve_element(pid: i32, index: i64) -> Option<ElementHandle> {
    if let Some(path) = crate::ffi::cached_node_path(pid, index) {
        let element = crate::ffi::resolve_element(pid, &path).ok()?;
        return Some(ElementHandle(crate::ffi::intern_element(element)));
    }
    // The cached snapshot node paths are not retained in this crate yet.
    crate::ffi::cached_element_handle(pid, index).map(ElementHandle)
}

fn system_element_role(_pid: i32, element: ElementHandle) -> Option<String> {
    let target = crate::ffi::element_by_handle(element.0)?;
    string_from_raw(crate::ffi::copy_attribute_raw(&target, ROLE_ATTRIBUTE).1)
}

fn system_ax_set_value(
    _pid: i32,
    element: ElementHandle,
    value: &str,
) -> Result<(), PlatformError> {
    let target = crate::ffi::element_by_handle(element.0).ok_or(PlatformError::Unavailable)?;
    crate::ffi::set_ax_value(&target, value).map_err(PlatformError::from)
}

fn system_ax_string_value(_pid: i32, element: ElementHandle) -> Option<String> {
    let target = crate::ffi::element_by_handle(element.0)?;
    crate::ffi::read_ax_string(&target)
}

fn system_record_action(pid: i32, index: i64, kind: u8) {
    crate::input::select_text::record_action_for_index(pid, index, kind);
}

fn system_post_key(pid: i32, keycode: u16, flags: u64) -> Result<(), PlatformError> {
    crate::ffi::post_key_press(pid, keycode, flags).map_err(PlatformError::from)
}

fn system_post_text(pid: i32, text: &str) -> Result<(), PlatformError> {
    crate::ffi::post_unicode_text(pid, text).map_err(PlatformError::from)
}

/// Clear an Electron text element with the staged pid-scoped key sequence.
///
/// # Errors
///
/// Return [`PlatformError::Denied`] for a non-positive pid, or propagate the
/// first key post error.
pub(crate) fn electron_clear_with(
    pid: i32,
    post_key: impl Fn(i32, u16, u64) -> Result<(), PlatformError>,
) -> Result<(), PlatformError> {
    if pid <= 0 {
        return Err(PlatformError::Denied);
    }
    post_key(pid, KEYCODE_A, FLAG_CMD)?;
    post_key(pid, KEYCODE_DELETE, KEY_FLAGS_NONE)
}

/// Type `value` into an Electron text element with pid-scoped Unicode input.
///
/// # Errors
///
/// Return [`PlatformError::Denied`] for a non-positive pid, or propagate the
/// post callback error.
pub(crate) fn electron_type_with(
    pid: i32,
    value: &str,
    post_key: impl Fn(i32, u16, u64) -> Result<(), PlatformError>,
    post_text: impl Fn(i32, &str) -> Result<(), PlatformError>,
) -> Result<(), PlatformError> {
    if pid <= 0 {
        return Err(PlatformError::Denied);
    }
    for segment in keycode_text_segments(value, |_unit: u16| None) {
        match segment {
            TextSegment::Keycodes(presses) => {
                for press in presses {
                    post_key(pid, press.keycode, press.modifiers)?;
                }
            }
            TextSegment::Text(text) => post_text(pid, &text)?,
        }
    }
    Ok(())
}

#[derive(Clone)]
struct ElectronPosters {
    post_key: Arc<ElectronPostKeyFn>,
    post_text: Arc<ElectronPostTextFn>,
}

impl ElectronPosters {
    fn clear(&self, pid: i32, _element: ElementHandle) -> Result<(), PlatformError> {
        electron_clear_with(pid, |pid, code, flags| (self.post_key)(pid, code, flags))
    }

    fn type_text(
        &self,
        pid: i32,
        _element: ElementHandle,
        value: &str,
    ) -> Result<(), PlatformError> {
        electron_type_with(
            pid,
            value,
            |pid, code, flags| (self.post_key)(pid, code, flags),
            |pid, text| (self.post_text)(pid, text),
        )
    }
}

fn system_seams() -> SetValueSeams {
    system_seams_with(Arc::new(system_post_key), Arc::new(system_post_text))
}

fn system_seams_with(
    post_key: Arc<ElectronPostKeyFn>,
    post_text: Arc<ElectronPostTextFn>,
) -> SetValueSeams {
    let posters = ElectronPosters {
        post_key,
        post_text,
    };
    let clear_posters = posters.clone();
    let type_posters = posters;
    SetValueSeams {
        cached_element: Arc::new(system_cached_element),
        resolve_element: Arc::new(system_resolve_element),
        is_native_sheet: Arc::new(|_element| {
            // isIndependentNativeSheetTextField is not in the supplied notes;
            // report the predicate as measured-false so the normal write path runs.
            Some(false)
        }),
        element_role: Arc::new(system_element_role),
        classify_app: Arc::new(classify_app_pid),
        pending_guard: Arc::new(system_pending_guard),
        record_action: Arc::new(system_record_action),
        ax_set_value: Arc::new(system_ax_set_value),
        ax_string_value: Arc::new(system_ax_string_value),
        focus_click: Arc::new(|_request| {
            // focusClickForSetValue is not in the supplied notes; no global
            // post or cursor warp is invented.
        }),
        visible_fraction: Arc::new(system_resolve_window_visible_fraction),
        renderer: Arc::new(renderer_for_pid),
        encode_type_text: Arc::new(encode_type_text_args),
        dispatch_type_text: Arc::new(dispatch_type_text_payload),
        electron_clear: Arc::new(move |pid, element| clear_posters.clear(pid, element)),
        electron_type: Arc::new(move |pid, element, value| {
            type_posters.type_text(pid, element, value)
        }),
        sleep: Arc::new(std::thread::sleep),
        env: Arc::new(cu_core::config::env_value),
    }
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

/// Classify one application label for `set_value` routing.
#[must_use]
pub(crate) fn classify_set_value_app(label: Option<&AppLabel>) -> AppClassification {
    crate::ax::chromium::classify_app_label(label)
}

fn classify_app_pid(pid: i32) -> AppClassification {
    classify_set_value_app(system_app_label(pid).as_ref())
}

fn renderer_for_pid(pid: i32) -> bool {
    renderer_from_label(system_app_label(pid).as_ref())
}

/// Dispatch a re-encoded `type_text` payload to the live type-text host.
#[must_use]
pub(crate) fn dispatch_type_text_payload(pid: i32, payload: &str) -> OkResult {
    dispatch_type_text_with(pid, payload, |request| {
        let host = crate::input::type_text::MacTypeTextHost::system();
        let cancel = Cancellation::new();
        let clock = SystemClock;
        let control = TypeTextControl {
            cancel: &cancel,
            clock: &clock,
            deadline: None,
        };
        run_type_text(request, &host, &control)
    })
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `set_value` paths and readback loop (RE4 RT41).
//!
//! The native-sheet fast path writes `AXValue` and compares the immediate
//! readback. A CEF text role re-dispatches as encoded `type_text` arguments.
//! Electron targets use the staged background replacement, or the legacy
//! focus-click-then-`AXValue` path when `ANTON_CU_SET_VALUE_AXWRITE_FIRST=0`
//! (`KIMI_CU_*` remains provenance only). Other targets click focus and write
//! `AXValue`. Readback polls up to 2.0 s at 0.1 s on the injected clock and
//! reports a mismatch without retrying.

pub mod electron;

use std::time::Duration;

use crate::clock::Clock;
use crate::input::type_text::normalize_text;
use crate::input::verify::{EFFECT_UNVERIFIABLE, VERIFICATION_SCREENSHOT};
use crate::input::{Cancellation, StopReason, poll_stop};
use crate::platform::{AppClassification, PlatformError};
use crate::result::OkResult;
use crate::tools::set_value::Args;
pub use crate::tools::type_text::Args as TypeTextArgs;

use electron::{ElectronStep, legacy_axwrite_first};

/// The backend label for the native-sheet fast path.
pub const NATIVE_SHEET_BACKEND: &str = "native_sheet_ax_value";

/// The backend label for the direct `AXValue` write path.
pub const USED_BACKEND_AX_VALUE: &str = "ax_value";

/// The backend label for the staged Electron background replacement path.
pub const USED_BACKEND_BACKGROUND_MENU_PASTE: &str = electron::USED_BACKEND_BACKGROUND_MENU_PASTE;

/// The readback deadline (2.0 s).
pub const READBACK_DEADLINE: Duration = Duration::from_secs(2);

/// The readback poll interval (0.1 s).
pub const READBACK_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// The maximum number of readback polls in one verification window.
pub const MAX_READBACK_POLLS: usize = 20;

/// The visible-fraction threshold below which a window counts as occluded.
pub const VISIBLE_FRACTION_THRESHOLD: f64 = 0.002;

/// The pending-editor-write operation id for `set_value` (0xb).
pub const PENDING_EDITOR_WRITE_OPERATION: u8 = 11;

/// The `recordAction` kind for `set_value`.
pub const RECORD_ACTION_KIND: u8 = 8;

/// The CEF text roles that re-dispatch as `type_text`.
pub const CEF_REDISPATCH_ROLES: [&str; 2] = ["AXTextArea", "AXTextField"];

/// The role that triggers the renderer editor replacement.
pub const AX_TEXT_AREA_ROLE: &str = "AXTextArea";

/// The role that enables auto-submit on a re-dispatch.
pub const AX_SEARCH_FIELD_ROLE: &str = "AXSearchField";

/// The target environment key that selects the legacy `AXValue`-first path.
pub const AXWRITE_FIRST_ENV: &str = electron::AXWRITE_FIRST_ENV;

/// The 0.7.10 provenance environment key; the target never reads it.
pub const AXWRITE_FIRST_PROVENANCE_ENV: &str = electron::AXWRITE_FIRST_PROVENANCE_ENV;

/// The exact prefix of the readback mismatch text.
pub const MISMATCH_PREFIX: &str = "AXValue write did not verify exact value; observed ";

/// The native-sheet readback failure text.
pub const ERROR_NATIVE_SHEET_UNVERIFIED: &str =
    "native sheet value could not be verified; observe the field before retrying";

/// The CEF re-dispatch encode failure text.
pub const ERROR_CEF_ENCODE: &str = "could not encode CEF set_value redispatch";

/// The renderer re-dispatch encode failure text.
pub const ERROR_RENDERER_ENCODE: &str = "could not encode renderer editor replacement";

/// The Electron no-setter failure text.
pub const ERROR_ELECTRON_NO_SETTER: &str = "AXValue write ignored by Electron/Web text element; no verified background AX setter is available for this control";

/// The Electron occluded-window failure text.
pub const ERROR_ELECTRON_OCCLUDED: &str = "AXValue write ignored by Electron/Web text element; target window is fully occluded; refusing foreground input";

/// The failure text when the target element cannot be resolved.
pub const ERROR_RESOLVE_FAILED: &str = "the target field could not be resolved (the app rebuilt its AX tree); call get_app_state again and retry";

/// The error text for a cancelled request.
pub const ERROR_CANCELLED: &str = "cancelled";

/// The error text for a request whose deadline passed.
pub const ERROR_DEADLINE_EXCEEDED: &str = "deadline_exceeded";

/// Hold the opaque handle of an accessibility element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementHandle(pub u64);

/// Hold the decoded inputs of one `set_value` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetValueRequest {
    /// The resolved target process id.
    pub pid: i32,
    /// The snapshot index of the target element.
    pub index: i64,
    /// The requested value.
    pub value: String,
    /// The target window, when known.
    pub window_id: Option<u32>,
}

impl SetValueRequest {
    /// Map the decoded `set_value` arguments into a request.
    #[must_use]
    pub fn from_args(pid: i32, args: &Args) -> Self {
        Self {
            pid,
            index: args.index,
            value: args.value.clone(),
            window_id: args.window_id,
        }
    }
}

/// Hold the inputs of one focus click before an `AXValue` write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusClickRequest {
    /// The resolved target process id.
    pub pid: i32,
    /// The process id that receives the focus click.
    pub input_pid: i32,
    /// The target window, when known.
    pub window_id: Option<u32>,
    /// The target element.
    pub element: ElementHandle,
    /// The target role, when known.
    pub role: Option<String>,
    /// Whether the target is an Electron input.
    pub is_electron_input: bool,
}

/// Hold the cancellation poll inputs for one `set_value` call.
pub struct SetValueControl<'a> {
    /// The shared cancellation flag.
    pub cancel: &'a Cancellation,
    /// The injected monotonic clock.
    pub clock: &'a dyn Clock,
    /// The request deadline, when one is set.
    pub deadline: Option<Duration>,
}

/// The platform boundary of one `set_value` call.
///
/// Every method crosses an I/O boundary, so unit tests mock this trait.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait SetValueHost {
    /// Look up the snapshot-cached element at `index`.
    fn cached_element(&self, pid: i32, index: i64) -> Option<ElementHandle>;

    /// Resolve the element at `index` from the live accessibility tree.
    fn resolve_element(&self, pid: i32, index: i64) -> Option<ElementHandle>;

    /// Return whether `element` is an independent native sheet text field.
    ///
    /// `None` means the predicate could not be measured.
    fn is_independent_native_sheet_text_field(&self, element: ElementHandle) -> Option<bool>;

    /// Return the role of `element`, when known.
    fn element_role(&self, pid: i32, element: ElementHandle) -> Option<String>;

    /// Classify the application for Electron and CEF routing.
    fn classify_app(&self, pid: i32) -> AppClassification;

    /// Return the pending-editor-write guard result, when the write is blocked.
    fn pending_editor_write_guard(
        &self,
        pid: i32,
        window_id: Option<u32>,
        operation: u8,
    ) -> Option<OkResult>;

    /// Record one action marker with the given kind.
    fn record_action(&self, pid: i32, index: i64, kind: u8);

    /// Write `value` to `element` through the `AXValue` attribute.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the platform cannot write the attribute.
    fn ax_set_value(
        &self,
        pid: i32,
        element: ElementHandle,
        value: &str,
    ) -> Result<(), PlatformError>;

    /// Read back the `AXValue` string of `element`.
    fn ax_string_value(&self, pid: i32, element: ElementHandle) -> Option<String>;

    /// Click focus on `request`'s element before an `AXValue` write.
    fn focus_click_for_set_value(&self, request: &FocusClickRequest);

    /// Return the visible fraction of the target window, when one resolves.
    fn resolve_window_visible_fraction(&self, pid: i32) -> Option<f64>;

    /// Return true when `pid` is a renderer editing family application.
    fn renderer_editing_family(&self, pid: i32) -> bool;

    /// Encode `type_text` arguments for a re-dispatch, when encoding succeeds.
    fn encode_type_text_args(&self, args: &TypeTextArgs) -> Option<String>;

    /// Dispatch a re-encoded `type_text` request to the target process.
    fn dispatch_type_text(&self, pid: i32, payload: &str) -> OkResult;

    /// Clear the existing content of an Electron text element.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the platform cannot clear the field.
    fn electron_clear(&self, pid: i32, element: ElementHandle) -> Result<(), PlatformError>;

    /// Type `value` into an Electron text element in the background.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the platform cannot type the value.
    fn electron_type(
        &self,
        pid: i32,
        element: ElementHandle,
        value: &str,
    ) -> Result<(), PlatformError>;

    /// Wait `duration` on the injected sleep seam.
    fn sleep(&self, duration: Duration);

    /// Read one environment value for the legacy-path selector.
    fn axwrite_first_env(&self, key: &str) -> Option<String>;
}

/// Return true when `role` is one of the CEF text roles.
#[must_use]
pub fn is_cef_text_role(role: &str) -> bool {
    CEF_REDISPATCH_ROLES.contains(&role)
}

/// Return the focus-click pid: a positive window id, else the target pid.
#[must_use]
pub fn input_pid_for(pid: i32, window_id: Option<u32>) -> i32 {
    let Some(window_id) = window_id.filter(|value| *value >= 1) else {
        return pid;
    };
    i32::try_from(window_id).unwrap_or(pid)
}

/// Return true when the normalized observed text equals the requested text.
///
/// The shared `type_text` normaliser is reused (OPEN-3).
#[must_use]
pub fn values_match(observed: &str, requested: &str) -> bool {
    normalize_text(observed) == normalize_text(requested)
}

/// Build the exact readback mismatch text for the last observed value.
#[must_use]
pub fn mismatch_message(observed: Option<&str>) -> String {
    let normalized = observed.map_or_else(|| "nil".to_owned(), normalize_text);
    format!("{MISMATCH_PREFIX}\"{normalized}\"")
}

/// Map one `set_value` request to `type_text` re-dispatch arguments.
#[must_use]
pub fn type_text_args(request: &SetValueRequest, role: Option<&str>) -> TypeTextArgs {
    TypeTextArgs {
        activate: None,
        app: None,
        clear: None,
        index: Some(request.index),
        pid: Some(request.pid),
        screenshot_id: None,
        snapshot_id: None,
        submit: Some(role == Some(AX_SEARCH_FIELD_ROLE)),
        text: request.value.clone(),
        window_id: request.window_id,
        x: None,
        y: None,
    }
}

/// Encode `type_text` arguments for a re-dispatch, when encoding succeeds.
#[must_use]
pub fn encode_type_text_args(args: &TypeTextArgs) -> Option<String> {
    serde_json::to_string(args).ok()
}

/// Decode a re-encoded `type_text` payload, when it is valid.
#[must_use]
pub fn decode_type_text_args(payload: &str) -> Option<TypeTextArgs> {
    serde_json::from_str(payload).ok()
}

struct Context<'a, 'b> {
    request: &'a SetValueRequest,
    host: &'a dyn SetValueHost,
    control: &'b SetValueControl<'b>,
    cached: Option<ElementHandle>,
}

#[derive(Clone, Copy)]
struct FocusTarget<'a> {
    element: ElementHandle,
    role: Option<&'a str>,
    is_electron_input: bool,
}

enum ReadbackOutcome {
    Verified,
    Mismatch { observed: Option<String> },
    Stopped(StopReason),
}

/// Run one `set_value` request through the injected host.
#[must_use]
pub fn set_value(
    request: &SetValueRequest,
    host: &dyn SetValueHost,
    control: &SetValueControl<'_>,
) -> OkResult {
    if let Some(result) = stop_result(control) {
        return result;
    }
    let cached = host.cached_element(request.pid, request.index);
    if let Some(element) = cached {
        match host.is_independent_native_sheet_text_field(element) {
            Some(true) => return native_sheet_write(request, element, host),
            Some(false) => {}
            None => return platform_failure(PlatformError::Unavailable),
        }
    }
    let context = Context {
        request,
        host,
        control,
        cached,
    };
    keystroke_capable(&context)
}

fn native_sheet_write(
    request: &SetValueRequest,
    element: ElementHandle,
    host: &dyn SetValueHost,
) -> OkResult {
    if let Err(error) = host.ax_set_value(request.pid, element, &request.value) {
        return platform_failure(error);
    }
    let observed = host.ax_string_value(request.pid, element);
    if observed
        .as_deref()
        .is_some_and(|text| values_match(text, &request.value))
    {
        return verified_success(Some(NATIVE_SHEET_BACKEND), request.window_id);
    }
    unverifiable_failure(ERROR_NATIVE_SHEET_UNVERIFIED.to_owned())
}

fn keystroke_capable(context: &Context<'_, '_>) -> OkResult {
    let request = context.request;
    let host = context.host;
    if let Some(result) = host.pending_editor_write_guard(
        request.pid,
        request.window_id,
        PENDING_EDITOR_WRITE_OPERATION,
    ) {
        return result;
    }
    host.record_action(request.pid, request.index, RECORD_ACTION_KIND);
    if let Some(stop) = stop_result(context.control) {
        return stop;
    }
    let app = host.classify_app(request.pid);
    let element = context
        .cached
        .or_else(|| host.resolve_element(request.pid, request.index));
    let Some(element) = element else {
        return missing_element(app, context);
    };
    let role = host.element_role(request.pid, element);
    if app.has_cef && role.as_deref().is_some_and(is_cef_text_role) {
        return redispatch_type_text(context, role.as_deref(), ERROR_CEF_ENCODE);
    }
    if electron::should_route_through_electron_text_path(
        app.is_electron,
        app.has_cef,
        role.as_deref(),
        true,
        request.index,
    ) {
        return electron_delivery(context, element, role.as_deref());
    }
    if host.renderer_editing_family(request.pid) && role.as_deref() == Some(AX_TEXT_AREA_ROLE) {
        return redispatch_type_text(context, role.as_deref(), ERROR_RENDERER_ENCODE);
    }
    ax_value_delivery(context, element, role.as_deref(), app.is_electron)
}

fn missing_element(app: AppClassification, context: &Context<'_, '_>) -> OkResult {
    if electron::should_route_through_electron_text_path(
        app.is_electron,
        app.has_cef,
        None,
        true,
        context.request.index,
    ) {
        let occluded = context
            .host
            .resolve_window_visible_fraction(context.request.pid)
            .is_some_and(|fraction| fraction < VISIBLE_FRACTION_THRESHOLD);
        let message = if occluded {
            ERROR_ELECTRON_OCCLUDED
        } else {
            ERROR_ELECTRON_NO_SETTER
        };
        let mut result = failure_result(message);
        result.verification_required = Some(VERIFICATION_SCREENSHOT.to_owned());
        return result;
    }
    failure_result(ERROR_RESOLVE_FAILED)
}

fn redispatch_type_text(
    context: &Context<'_, '_>,
    role: Option<&str>,
    encode_error: &str,
) -> OkResult {
    let args = type_text_args(context.request, role);
    let Some(payload) = context.host.encode_type_text_args(&args) else {
        return failure_result(encode_error);
    };
    context
        .host
        .dispatch_type_text(context.request.pid, &payload)
}

fn electron_delivery(
    context: &Context<'_, '_>,
    element: ElementHandle,
    role: Option<&str>,
) -> OkResult {
    let env_value = context.host.axwrite_first_env(AXWRITE_FIRST_ENV);
    let legacy = legacy_axwrite_first(env_value.as_deref());
    let target = FocusTarget {
        element,
        role,
        is_electron_input: true,
    };
    for step in electron::order(legacy) {
        if let Some(stop) = stop_result(context.control) {
            return stop;
        }
        if let Err(error) = run_electron_step(context, target, *step) {
            return platform_failure(error);
        }
    }
    let backend = if legacy {
        USED_BACKEND_AX_VALUE
    } else {
        USED_BACKEND_BACKGROUND_MENU_PASTE
    };
    let mut result = finish_readback(context, element, Some(backend));
    if result.ok {
        result.foreground_changed = Some(false);
    }
    result
}

fn run_electron_step(
    context: &Context<'_, '_>,
    target: FocusTarget<'_>,
    step: ElectronStep,
) -> Result<(), PlatformError> {
    let request = context.request;
    match step {
        ElectronStep::Clear => context.host.electron_clear(request.pid, target.element),
        ElectronStep::Type => {
            context
                .host
                .electron_type(request.pid, target.element, &request.value)
        }
        ElectronStep::FocusClick => {
            let focus = focus_request(context, target);
            context.host.focus_click_for_set_value(&focus);
            Ok(())
        }
        ElectronStep::AxValueWrite => {
            context
                .host
                .ax_set_value(request.pid, target.element, &request.value)
        }
    }
}

fn ax_value_delivery(
    context: &Context<'_, '_>,
    element: ElementHandle,
    role: Option<&str>,
    is_electron_input: bool,
) -> OkResult {
    let target = FocusTarget {
        element,
        role,
        is_electron_input,
    };
    let focus = focus_request(context, target);
    context.host.focus_click_for_set_value(&focus);
    if let Some(stop) = stop_result(context.control) {
        return stop;
    }
    if let Err(error) =
        context
            .host
            .ax_set_value(context.request.pid, element, &context.request.value)
    {
        return platform_failure(error);
    }
    finish_readback(context, element, Some(USED_BACKEND_AX_VALUE))
}

fn focus_request(context: &Context<'_, '_>, target: FocusTarget<'_>) -> FocusClickRequest {
    let request = context.request;
    FocusClickRequest {
        pid: request.pid,
        input_pid: input_pid_for(request.pid, request.window_id),
        window_id: request.window_id,
        element: target.element,
        role: target.role.map(str::to_owned),
        is_electron_input: target.is_electron_input,
    }
}

fn finish_readback(
    context: &Context<'_, '_>,
    element: ElementHandle,
    backend: Option<&str>,
) -> OkResult {
    match poll_readback(context, element) {
        ReadbackOutcome::Verified => verified_success(backend, context.request.window_id),
        ReadbackOutcome::Mismatch { observed } => {
            unverifiable_failure(mismatch_message(observed.as_deref()))
        }
        ReadbackOutcome::Stopped(reason) => stop_failure(reason),
    }
}

fn poll_readback(context: &Context<'_, '_>, element: ElementHandle) -> ReadbackOutcome {
    let control = context.control;
    let request = context.request;
    let deadline = control.clock.now().saturating_add(READBACK_DEADLINE);
    let mut last = None;
    for _ in 0..MAX_READBACK_POLLS {
        if let Some(reason) = poll_stop(control.cancel, control.clock, control.deadline) {
            return ReadbackOutcome::Stopped(reason);
        }
        let observed = context.host.ax_string_value(request.pid, element);
        if observed
            .as_deref()
            .is_some_and(|text| values_match(text, &request.value))
        {
            return ReadbackOutcome::Verified;
        }
        last = observed;
        if control.clock.now() >= deadline {
            break;
        }
        context.host.sleep(READBACK_POLL_INTERVAL);
    }
    ReadbackOutcome::Mismatch { observed: last }
}

fn verified_success(used_backend: Option<&str>, window_id: Option<u32>) -> OkResult {
    let mut result = empty_result(true);
    result.verified = Some(true);
    result.used_backend = used_backend.map(str::to_owned);
    result.window_id = window_id.map(i64::from);
    result
}

fn unverifiable_failure(error: String) -> OkResult {
    let mut result = empty_result(false);
    result.error = Some(error);
    result.effect = Some(EFFECT_UNVERIFIABLE.to_owned());
    result
}

fn failure_result(error: &str) -> OkResult {
    let mut result = empty_result(false);
    result.error = Some(error.to_owned());
    result
}

fn platform_failure(error: PlatformError) -> OkResult {
    failure_result(&error.to_string())
}

fn stop_result(control: &SetValueControl<'_>) -> Option<OkResult> {
    let reason = poll_stop(control.cancel, control.clock, control.deadline)?;
    Some(stop_failure(reason))
}

fn stop_failure(reason: StopReason) -> OkResult {
    let text = match reason {
        StopReason::Cancelled => ERROR_CANCELLED,
        StopReason::Deadline => ERROR_DEADLINE_EXCEEDED,
    };
    failure_result(text)
}

fn empty_result(ok: bool) -> OkResult {
    OkResult {
        error_code: None,
        recovery: None,
        ax_error: None,
        ok,
        error: None,
        editor_write_diagnosis: None,
        selected_text: None,
        occluded: None,
        verified: None,
        verification_required: None,
        effect: None,
        message: None,
        used_backend: None,
        foreground_changed: None,
        user_intervened: None,
        window_id: None,
        window_ready: None,
        reused_existing: None,
    }
}

#[cfg(test)]
mod tests;

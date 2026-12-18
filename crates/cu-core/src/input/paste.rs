// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `paste` orchestration, refusal ladder and renderer-preparation gate
//! (RE4 RT43).
//!
//! The format is lowercased and allow-listed (`text`, `md`, `html`). The target
//! window resolves in the pinned order: explicit window id, explicit keyboard
//! window, window list plus preferred keyboard window, then resolve. Paste
//! requires a live text focus owned by the target window, snapshots `AXValue`
//! and the selected range before activation, prepares the renderer only when
//! the focus has an `AXWebArea` ancestor within depth 64, and revalidates the
//! focus identity and state after activation. Delivery itself is fixture-gated
//! by `input/paste-delivery.json` (U-32, Gap 43).

use std::time::Duration;

use crate::clock::Clock;
use crate::input::verify::EFFECT_UNVERIFIABLE;
use crate::input::{Cancellation, StopReason, poll_stop};
use crate::result::OkResult;
use crate::tools::paste::{Args, Format};

/// The plain-text format label.
pub const FORMAT_TEXT: &str = "text";

/// The Markdown format label.
pub const FORMAT_MD: &str = "md";

/// The HTML format label.
pub const FORMAT_HTML: &str = "html";

/// The accepted format labels.
pub const ALLOWED_FORMATS: [&str; 3] = [FORMAT_TEXT, FORMAT_MD, FORMAT_HTML];

/// The exact prefix of the unsupported-format message.
pub const FORMAT_ERROR_PREFIX: &str = "paste format ";

/// The exact suffix of the unsupported-format message.
pub const FORMAT_ERROR_SUFFIX: &str = " is unsupported; use text, md, or html";

/// The exact refusal when no target window resolves.
pub const ERROR_NO_WINDOW_FOR_PID: &str = "no window for pid";

/// The exact refusal when the first-pass focus belongs to another window.
pub const ERROR_FOCUS_NOT_OWNED: &str =
    "text focus does not belong to the target window; no input delivered";

/// The exact refusal when the focus-prep target is not bound.
pub const ERROR_FOCUS_PREP_UNBOUND: &str =
    "observe or explicitly select the input window before preparing text focus; no paste attempted";

/// The exact refusal when the post-activation focus is unusable.
pub const ERROR_LIVE_FOCUS_UNAVAILABLE: &str =
    "live text focus is unavailable in the target window; no paste attempted";

/// The exact refusal when background preparation changed the target state.
pub const ERROR_SNAPSHOT_CHANGED: &str =
    "background preparation changed the text target or selection; no paste attempted";

/// The exact delivery-layer refusal for empty text.
pub const ERROR_EMPTY_PASTE: &str = "empty paste; no input attempted";

/// The follow-up verification channel when paste completion was not observed.
pub const VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT: &str = "accessibility_or_screenshot";

/// The delivery backend label for a background clipboard paste.
pub const USED_BACKEND_BACKGROUND_CLIPBOARD_PASTE: &str = "background_clipboard_paste";

/// The exact message when paste completion was not observed.
pub const MESSAGE_UNOBSERVED: &str =
    "paste completion was not observed; temporary clipboard retained; observe before continuing";

/// The error text for a cancelled request.
pub const ERROR_CANCELLED: &str = "cancelled";

/// The error text for a request whose deadline passed.
pub const ERROR_DEADLINE_EXCEEDED: &str = "deadline_exceeded";

/// The ancestor role searched before renderer preparation.
pub const WEB_AREA_ROLE: &str = "AXWebArea";

/// The maximum ancestor depth for the `AXWebArea` search.
pub const MAX_WEB_AREA_DEPTH: usize = 64;

/// Hold the opaque handle of an accessibility element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementHandle(pub u64);

/// Hold a resolved window identity and owning pid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowInfo {
    /// The window-server id.
    pub window_id: u32,
    /// The owning process id.
    pub pid: i32,
}

/// Hold the effective target process id and window id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasteTarget {
    /// The effective target pid.
    pub pid: i32,
    /// The target window id.
    pub window_id: u32,
}

/// Identify one synthetic-activation span.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Activation {
    /// The target pid.
    pub pid: i32,
    /// The target window id.
    pub window_id: u32,
}

/// Hold one selected text range (location and length).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextRange {
    /// The selection start offset.
    pub location: usize,
    /// The selection length.
    pub length: usize,
}

/// Hold the pre-activation editor state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasteSnapshot {
    /// The `AXValue` string, when present.
    pub value: Option<String>,
    /// The selected text range, when present.
    pub selection: Option<TextRange>,
}

/// Hold the pending-editor-write operation payload for a paste.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingPasteOperation {
    /// The normalized format label.
    pub format: String,
    /// The requested paste text.
    pub text: String,
}

/// Hold the prepared delivery payload passed to the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedPaste {
    /// The normalized format label.
    pub format: String,
    /// The requested paste text.
    pub text: String,
    /// The revalidated focus element, when present.
    pub element: Option<ElementHandle>,
}

/// Hold the decoded inputs of one `paste` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasteRequest {
    /// The resolved target process id.
    pub pid: i32,
    /// The app name or bundle id filter.
    pub app: Option<String>,
    /// The raw clipboard format selector.
    pub format: String,
    /// The screenshot id anchor, when present.
    pub screenshot_id: Option<String>,
    /// The text to paste.
    pub text: String,
    /// The explicit window id, when present.
    pub window_id: Option<u32>,
}

impl PasteRequest {
    /// Map the decoded `paste` arguments into a request.
    #[must_use]
    pub fn from_args(pid: i32, args: &Args) -> Self {
        Self {
            pid,
            app: args.app.clone(),
            format: format_name(args.format).to_owned(),
            screenshot_id: args.screenshot_id.clone(),
            text: args.text.clone(),
            window_id: args.window_id,
        }
    }
}

/// Hold the cancellation poll inputs for one `paste` call.
pub struct PasteControl<'a> {
    /// The shared cancellation flag.
    pub cancel: &'a Cancellation,
    /// The injected monotonic clock.
    pub clock: &'a dyn Clock,
    /// The request deadline, when one is set.
    pub deadline: Option<Duration>,
}

/// The platform boundary of one `paste` call.
///
/// Every method crosses an I/O boundary, so unit tests mock this trait.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait PasteHost {
    /// Return the window selected by an explicit window id.
    fn explicit_action_window(&self, pid: i32, window_id: u32) -> Option<WindowInfo>;

    /// Return the last-known keyboard window.
    fn explicit_keyboard_window(&self, pid: i32) -> Option<WindowInfo>;

    /// Return the preferred keyboard window from the window list.
    fn preferred_window_from_list(&self, pid: i32) -> Option<WindowInfo>;

    /// Resolve a window for `pid` from the live tree.
    fn resolve_window(&self, pid: i32) -> Option<WindowInfo>;

    /// Return the pending-editor-write guard result when the paste is vetoed.
    fn pending_editor_write_guard(
        &self,
        target: &PasteTarget,
        operation: &PendingPasteOperation,
    ) -> Option<OkResult>;

    /// Return the live accessibility focus element for `pid`.
    fn focused_text_element(&self, pid: i32) -> Option<ElementHandle>;

    /// Return the native fallback focus element for the target window.
    fn focused_native_text_element(&self, target: &PasteTarget) -> Option<ElementHandle>;

    /// Return true when a focus-preparation target is bound.
    fn preparation_is_bound(&self, target: &PasteTarget) -> bool;

    /// Prepare and preserve an inactive text focus.
    ///
    /// Return `None` on success, or the failure result to return verbatim.
    fn preserve_inactive_text_focus(&self, target: &PasteTarget) -> Option<OkResult>;

    /// Return the host window id of `element`, when present.
    fn host_window_id(&self, element: ElementHandle) -> Option<u32>;

    /// Return the `AXValue` string of `element`, when present.
    fn string_value(&self, element: ElementHandle) -> Option<String>;

    /// Return the selected text range of `element`, when present.
    fn selected_text_range(&self, element: ElementHandle) -> Option<TextRange>;

    /// Return true when both handles name the same element.
    fn element_equal(&self, first: ElementHandle, second: ElementHandle) -> bool;

    /// Return true when `element` or an ancestor within `max_depth` is an
    /// `AXWebArea`.
    fn web_area_ancestor(&self, element: ElementHandle, max_depth: usize) -> bool;

    /// Complete renderer preparation for the target window.
    fn complete_renderer_preparation(&self, target: &PasteTarget);

    /// Begin a synthetic activation span; return whether it activated.
    fn begin_activation(&self, activation: &Activation) -> bool;

    /// End the synthetic activation span with its activation flag.
    fn end_activation(&self, activation: &Activation, activated: bool);

    /// Return true when the target application has terminated.
    fn app_terminated(&self, pid: i32) -> bool;

    /// Return the current frontmost application pid, when one exists.
    fn frontmost_pid(&self) -> Option<i32>;

    /// Run the prepared paste and return its result unchanged.
    fn run_prepared_paste(&self, target: &PasteTarget, prepared: &PreparedPaste) -> OkResult;
}

/// Return the exact unsupported-format message for `format`.
#[must_use]
pub fn format_unsupported(format: &str) -> String {
    format!("{FORMAT_ERROR_PREFIX}{format}{FORMAT_ERROR_SUFFIX}")
}

/// Normalize and validate the requested paste format.
///
/// An empty format takes the `text` default. Otherwise the value is
/// lowercased and must be one of `text`, `md` or `html`.
///
/// # Errors
///
/// Return the exact unsupported-format message with the lowercased value.
pub fn normalize_format(format: &str) -> Result<String, String> {
    if format.is_empty() {
        return Ok(FORMAT_TEXT.to_owned());
    }
    let lowered = format.to_lowercase();
    if ALLOWED_FORMATS.contains(&lowered.as_str()) {
        Ok(lowered)
    } else {
        Err(format_unsupported(&lowered))
    }
}

/// Return the wire format label for one decoded `Format`.
#[must_use]
pub fn format_name(format: Format) -> &'static str {
    match format {
        Format::Text => FORMAT_TEXT,
        Format::Md => FORMAT_MD,
        Format::Html => FORMAT_HTML,
    }
}

/// Return the fixture-pinned result for a paste whose completion was not
/// observed.
///
/// The temporary clipboard stays in place, so the caller re-observes before
/// continuing. Nil optionals are left unset.
#[must_use]
pub fn unobserved_delivery(window_id: u32) -> OkResult {
    let mut result = empty_result(true);
    result.verified = Some(false);
    result.verification_required = Some(VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT.to_owned());
    result.effect = Some(EFFECT_UNVERIFIABLE.to_owned());
    result.message = Some(MESSAGE_UNOBSERVED.to_owned());
    result.used_backend = Some(USED_BACKEND_BACKGROUND_CLIPBOARD_PASTE.to_owned());
    result.window_id = Some(i64::from(window_id));
    result
}

/// Return the effective target from the gate pid and resolved window.
///
/// A non-positive window pid falls back to the gate pid.
#[must_use]
pub fn paste_target(gate_pid: i32, window: WindowInfo) -> PasteTarget {
    let pid = if window.pid < 1 { gate_pid } else { window.pid };
    PasteTarget {
        pid,
        window_id: window.window_id,
    }
}

/// Return true when the focus ownership information matches the target.
///
/// An absent host window id does not refuse on the first pass; a present id
/// must equal the target window id.
#[must_use]
pub fn focus_owned_by_window(host_window_id: Option<u32>, target_window_id: u32) -> bool {
    match host_window_id {
        Some(window_id) => window_id == target_window_id,
        None => true,
    }
}

/// Resolve the target window in the pinned precedence order.
///
/// Explicit window id, then explicit keyboard window, then the window list
/// with the preferred keyboard choice, then live resolve.
#[must_use]
pub fn resolve_window(
    pid: i32,
    window_id: Option<u32>,
    host: &dyn PasteHost,
) -> Option<WindowInfo> {
    if let Some(window_id) = window_id {
        if let Some(window) = host.explicit_action_window(pid, window_id) {
            return Some(window);
        }
    }
    if let Some(window) = host.explicit_keyboard_window(pid) {
        return Some(window);
    }
    if let Some(window) = host.preferred_window_from_list(pid) {
        return Some(window);
    }
    host.resolve_window(pid)
}

/// Run one `paste` request through the injected host.
#[must_use]
pub fn paste(request: &PasteRequest, host: &dyn PasteHost, control: &PasteControl<'_>) -> OkResult {
    if let Some(result) = stop_result(control) {
        return result;
    }
    let format = match normalize_format(&request.format) {
        Ok(format) => format,
        Err(message) => return failure_result(&message),
    };
    let Some(window) = resolve_window(request.pid, request.window_id, host) else {
        return failure_result(ERROR_NO_WINDOW_FOR_PID);
    };
    let target = paste_target(request.pid, window);
    let operation = PendingPasteOperation {
        // Owned because the host operation is passed by reference across the seam.
        format: format.clone(),
        text: request.text.clone(),
    };
    if let Some(result) = host.pending_editor_write_guard(&target, &operation) {
        return result;
    }
    let state = match prepare_focus(&target, host) {
        FocusOutcome::Ready(state) => state,
        FocusOutcome::Refused(result) => return *result,
    };
    if let Some(result) = stop_result(control) {
        return result;
    }
    let run = PasteRun {
        host,
        target,
        control,
        format: &format,
        text: &request.text,
    };
    deliver_run(&run, state)
}

struct PasteRun<'a> {
    host: &'a dyn PasteHost,
    target: PasteTarget,
    control: &'a PasteControl<'a>,
    format: &'a str,
    text: &'a str,
}

struct RecordedSnapshot {
    element: ElementHandle,
    snapshot: PasteSnapshot,
}

struct InitialState {
    element: Option<ElementHandle>,
    snapshot: Option<RecordedSnapshot>,
}

enum FocusAcquisition {
    Existing(ElementHandle),
    Prepared(Option<ElementHandle>),
}

enum FocusOutcome {
    Ready(InitialState),
    Refused(Box<OkResult>),
}

enum AcquireOutcome {
    Acquired(FocusAcquisition),
    Refused(Box<OkResult>),
}

fn prepare_focus(target: &PasteTarget, host: &dyn PasteHost) -> FocusOutcome {
    let acquisition = match acquire_focus(target, host) {
        AcquireOutcome::Acquired(acquisition) => acquisition,
        AcquireOutcome::Refused(result) => return FocusOutcome::Refused(result),
    };
    match acquisition {
        FocusAcquisition::Existing(element) => {
            if let Some(result) = ownership_refusal(target, element, host) {
                return FocusOutcome::Refused(result);
            }
            let snapshot = capture_snapshot(element, host);
            FocusOutcome::Ready(InitialState {
                element: Some(element),
                snapshot: Some(RecordedSnapshot { element, snapshot }),
            })
        }
        FocusAcquisition::Prepared(element) => {
            if let Some(element) = element {
                if let Some(result) = ownership_refusal(target, element, host) {
                    return FocusOutcome::Refused(result);
                }
            }
            FocusOutcome::Ready(InitialState {
                element,
                snapshot: None,
            })
        }
    }
}

fn acquire_focus(target: &PasteTarget, host: &dyn PasteHost) -> AcquireOutcome {
    if let Some(element) = resolve_live_focus(target, host) {
        return AcquireOutcome::Acquired(FocusAcquisition::Existing(element));
    }
    if !host.preparation_is_bound(target) {
        return AcquireOutcome::Refused(Box::new(failure_result(ERROR_FOCUS_PREP_UNBOUND)));
    }
    if let Some(result) = host.preserve_inactive_text_focus(target) {
        return AcquireOutcome::Refused(Box::new(result));
    }
    AcquireOutcome::Acquired(FocusAcquisition::Prepared(resolve_live_focus(target, host)))
}

fn resolve_live_focus(target: &PasteTarget, host: &dyn PasteHost) -> Option<ElementHandle> {
    host.focused_text_element(target.pid)
        .or_else(|| host.focused_native_text_element(target))
}

fn ownership_refusal(
    target: &PasteTarget,
    element: ElementHandle,
    host: &dyn PasteHost,
) -> Option<Box<OkResult>> {
    if focus_owned_by_window(host.host_window_id(element), target.window_id) {
        None
    } else {
        Some(Box::new(failure_result(ERROR_FOCUS_NOT_OWNED)))
    }
}

fn deliver_run(run: &PasteRun<'_>, state: InitialState) -> OkResult {
    let activation = Activation {
        pid: run.target.pid,
        window_id: run.target.window_id,
    };
    let activated = run.host.begin_activation(&activation);
    let result = complete_activation(run, &state, activated);
    run.host.end_activation(&activation, activated);
    result
}

fn complete_activation(run: &PasteRun<'_>, state: &InitialState, activated: bool) -> OkResult {
    if let Some(result) = stop_result(run.control) {
        return result;
    }
    prepare_renderer(run, state.element, activated);
    let Some(current) = revalidate_focus(run) else {
        return failure_result(ERROR_LIVE_FOCUS_UNAVAILABLE);
    };
    if let Some(recorded) = &state.snapshot {
        if !snapshot_matches(current, recorded, run.host) {
            return failure_result(ERROR_SNAPSHOT_CHANGED);
        }
    }
    if let Some(result) = stop_result(run.control) {
        return result;
    }
    let prepared = PreparedPaste {
        // Owned because the host receives the prepared payload across the seam.
        format: run.format.to_owned(),
        text: run.text.to_owned(),
        element: Some(current),
    };
    run.host.run_prepared_paste(&run.target, &prepared)
}

fn prepare_renderer(run: &PasteRun<'_>, element: Option<ElementHandle>, activated: bool) {
    if !activated {
        return;
    }
    let Some(element) = element else {
        return;
    };
    if run.host.web_area_ancestor(element, MAX_WEB_AREA_DEPTH) {
        run.host.complete_renderer_preparation(&run.target);
    }
}

fn snapshot_matches(
    current: ElementHandle,
    recorded: &RecordedSnapshot,
    host: &dyn PasteHost,
) -> bool {
    host.element_equal(recorded.element, current)
        && capture_snapshot(current, host) == recorded.snapshot
}

fn capture_snapshot(element: ElementHandle, host: &dyn PasteHost) -> PasteSnapshot {
    PasteSnapshot {
        value: host.string_value(element),
        selection: host.selected_text_range(element),
    }
}

fn revalidate_focus(run: &PasteRun<'_>) -> Option<ElementHandle> {
    let element = resolve_live_focus(&run.target, run.host)?;
    let host_window = run.host.host_window_id(element)?;
    if !focus_owned_by_window(Some(host_window), run.target.window_id) {
        return None;
    }
    if run.host.app_terminated(run.target.pid) {
        return None;
    }
    if run.host.frontmost_pid() != Some(run.target.pid) {
        return None;
    }
    Some(element)
}

fn stop_result(control: &PasteControl<'_>) -> Option<OkResult> {
    let reason = poll_stop(control.cancel, control.clock, control.deadline)?;
    let text = match reason {
        StopReason::Cancelled => ERROR_CANCELLED,
        StopReason::Deadline => ERROR_DEADLINE_EXCEEDED,
    };
    Some(failure_result(text))
}

fn failure_result(error: &str) -> OkResult {
    let mut result = empty_result(false);
    result.error = Some(error.to_owned());
    result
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

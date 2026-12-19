// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `click` route: channel gate, order of routing stages, semantic helpers
//! and diagnostics (RE4 RT37, remediation task 4.9).
//!
//! The channel is validated before any input. An explicit channel skips the
//! automatic stages. The automatic order is release public click → menu
//! command → drop the cached AX element → indexed AX press unless
//! `web_text_focus` → anchor → burst validate → deliver. Diagnostics join with
//! a space-pipe-space separator, and a post-delivery title drift warns
//! without changing `ok`.

use std::collections::HashSet;
use std::time::Duration;

use crate::clock::Clock;
use crate::error::ToolFailure;
use crate::input::{Cancellation, StopReason, poll_stop};
use crate::observation::binding::BindingError;
use crate::platform::PlatformError;
use crate::result::OkResult;
use crate::tools::click::{
    Args as ClickArgs, Button, COUNT_MIN, Channel as ArgsChannel, HOLD_MS_DEFAULT,
};

use super::verify::{EFFECT_UNVERIFIABLE, normalize_delivery};

/// The exact 41-byte channel refusal text.
pub const ERROR_INVALID_CHANNEL: &str = "channel must be auto, skylight, or public";

/// The follow-up verification channel for a target click delivery.
pub const VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT: &str = "accessibility_or_screenshot";

/// The delivery backend label for a background pid-targeted click.
pub const USED_BACKEND_BACKGROUND_TARGETED: &str = "background_targeted";

/// The exact message for a posted click sequence whose effect was not observed.
pub const MESSAGE_UNVERIFIED: &str = "mouse sequence posted; effect is unverified; re-observe before deciding whether another click is needed; no automatic retry";

/// The separator between multiple delivery diagnostics.
pub const DIAGNOSTIC_SEPARATOR: &str = " | ";

/// The prefix of the post-delivery title drift warning.
pub const TITLE_DRIFT_PREFIX: &str = "window title changed since the anchor screenshot: \"";

/// The separator between the old and new window titles.
pub const TITLE_DRIFT_SEPARATOR: &str = "\" \u{2014} \"";

/// The suffix of the post-delivery title drift warning.
pub const TITLE_DRIFT_SUFFIX: &str =
    "\" \u{2014} the page may have changed; re-observe before trusting coordinates";

/// The error text for a cancelled request.
pub const ERROR_CANCELLED: &str = "cancelled";

/// The error text for a request whose deadline passed.
pub const ERROR_DEADLINE_EXCEEDED: &str = "deadline_exceeded";

/// The exact refusal for an unsupported semantic menu click shape (99 bytes).
pub const ERROR_MENU_CLICK_SHAPE: &str = "menu commands support a single semantic click; mouse timing and alternate buttons are not supported";

/// The exact modal-guard refusal (132 UTF-8 bytes).
pub const ERROR_MODAL_GUARD: &str = "active modal is open but the target is not a live AXPress button in that modal \u{2014} re-observe before acting; no mouse event was sent";

/// The exact disabled-target refusal (84 UTF-8 bytes).
pub const ERROR_DISABLED_TARGET: &str =
    "target element is disabled (AXEnabled=false) \u{2014} re-observe after it becomes enabled";

/// The exact degenerate-frame refusal (76 UTF-8 bytes).
pub const ERROR_DEGENERATE_FRAME: &str =
    "target element has a degenerate frame \u{2014} scroll it into view and re-observe";

/// The exact refusal when the target has no captured AX handle (61 UTF-8 bytes).
pub const ERROR_NO_CAPTURED_HANDLE: &str =
    "AX target has no captured handle \u{2014} call get_app_state again";

/// The exact postcondition-not-observed message (152 UTF-8 bytes).
pub const ERROR_POSTCONDITION_NOT_OBSERVED: &str = "click delivered but postcondition was not observed \u{2014} no automatic retry; re-observe with get_app_state before deciding whether another click is needed";

/// The exact user-intervention message (142 UTF-8 bytes).
pub const MESSAGE_USER_INTERVENED: &str = "user intervened (the real cursor moved during the action) \u{2014} target UI may mix synthetic and physical input; re-observe before assuming state";

/// The exact AXPress delivered message.
pub const MESSAGE_AX_PRESS_DELIVERED: &str = "AXPress delivered once";

/// The exact `used_backend` label for the modal guard.
pub const USED_BACKEND_MODAL_GUARD: &str = "modal_guard";

/// The exact `used_backend` label for a delivered AXPress.
pub const USED_BACKEND_AX_PRESS: &str = "ax_press";

/// The semantic action name.
pub const ACTION_AX_PRESS: &str = "AXPress";

/// The environment key that disables user-intervention annotation.
pub const FRAME_STRIP_HANDSHAKE_ENV: &str = "ANTON_CU_FRAME_STRIP_HANDSHAKE";

/// The cursor movement threshold in points for user-intervention annotation.
pub const USER_INTERVENTION_THRESHOLD: f64 = 5.0;

/// The verification poll delays after an indexed AXPress.
pub const VERIFY_POLL_DELAYS: [Duration; 4] = [
    Duration::from_millis(30),
    Duration::from_millis(70),
    Duration::from_millis(150),
    Duration::from_millis(300),
];

/// The exact no-cached-snapshot refusal (47 UTF-8 bytes).
pub const ERROR_NO_CACHED_SNAPSHOT: &str = "no cached snapshot \u{2014} call get_app_state first";

/// A validated click channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickChannel {
    /// Existing routing; the default.
    Auto,
    /// The SkyLight channel.
    Skylight,
    /// The public `postToPid` channel.
    Public,
}

/// Report an unsupported channel value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelError;

/// Validate a `channel` value before any input.
///
/// An absent or empty channel value selects [`ClickChannel::Auto`].
///
/// # Errors
///
/// Return [`ChannelError`] when the value is not empty, `auto`, `skylight` or
/// `public`.
pub fn parse_channel(channel: Option<&str>) -> Result<ClickChannel, ChannelError> {
    match channel {
        None | Some("") | Some("auto") => Ok(ClickChannel::Auto),
        Some("skylight") => Ok(ClickChannel::Skylight),
        Some("public") => Ok(ClickChannel::Public),
        Some(_) => Err(ChannelError),
    }
}

/// Return the failing result for an unsupported channel value.
#[must_use]
pub fn channel_error_result() -> OkResult {
    let mut result = empty_result(false);
    result.message = Some(ERROR_INVALID_CHANNEL.to_owned());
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

fn failure_error(text: &str) -> OkResult {
    let mut result = empty_result(false);
    result.error = Some(text.to_owned());
    result
}

fn platform_unavailable_result() -> OkResult {
    ToolFailure::preflight(PlatformError::Unavailable.to_string()).into_result()
}

/// Build the unconfirmed outcome of a posted target click sequence.
///
/// The result is `ok:true`, `verified:false`,
/// `verification_required:"accessibility_or_screenshot"`,
/// `effect:"unverifiable"`, the unverified delivery message,
/// `used_backend:"background_targeted"`, and the target window id when known.
#[must_use]
pub fn unconfirmed_delivery(window_id: Option<u32>) -> OkResult {
    let mut result = empty_result(true);
    result.verified = Some(false);
    result.verification_required = Some(VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT.to_owned());
    result.effect = Some(EFFECT_UNVERIFIABLE.to_owned());
    result.message = Some(MESSAGE_UNVERIFIED.to_owned());
    result.used_backend = Some(USED_BACKEND_BACKGROUND_TARGETED.to_owned());
    result.window_id = window_id.map(i64::from);
    result
}

/// Hold one mouse down or up step in a multi-click sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClickStep {
    /// The click state for this step, starting at 1.
    pub click_state: i64,
    /// Whether the button is pressed down.
    pub mouse_down: bool,
    /// The delay applied before this step, when one is requested.
    pub delay_before: Option<Duration>,
}

/// Expand a click request into ordered down and up steps.
///
/// The count is clamped to at least one. Each click state emits a down step
/// then an up step. The hover delay applies before the first down step only;
/// the hold delay applies before the down step of every later click.
#[must_use]
pub fn click_steps(count: u32, hold_ms: i64, hover_ms: Option<i64>) -> Vec<ClickStep> {
    let clicks = i64::from(count.max(COUNT_MIN));
    let hover = hover_ms.and_then(positive_millis);
    let hold = positive_millis(hold_ms);
    let mut steps = Vec::new();
    for click_state in 1..=clicks {
        let delay_before = if click_state == 1 { hover } else { hold };
        steps.push(ClickStep {
            click_state,
            mouse_down: true,
            delay_before,
        });
        steps.push(ClickStep {
            click_state,
            mouse_down: false,
            delay_before: None,
        });
    }
    steps
}

fn positive_millis(value: i64) -> Option<Duration> {
    let millis = u64::try_from(value).ok()?;
    (millis > 0).then(|| Duration::from_millis(millis))
}

/// Hold the cancellation poll inputs for one click route or delivery loop.
pub struct ClickControl<'a> {
    /// The shared cancellation flag.
    pub cancel: &'a Cancellation,
    /// The injected monotonic clock.
    pub clock: &'a dyn Clock,
    /// The request deadline, when one is set.
    pub deadline: Option<Duration>,
}

/// Report why a click delivery loop stopped early.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickLoopStop {
    /// Cancellation or the deadline stopped the loop.
    Stopped(StopReason),
    /// The event boundary failed while posting a state.
    Failed(PlatformError),
}

/// Hold one screen cursor point in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClickPoint {
    /// Horizontal coordinate.
    pub x: f64,
    /// Vertical coordinate.
    pub y: f64,
}

/// Hold the decoded and resolved click snapshot view used by the semantic
/// helper stages.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClickSnapshot {
    /// Whether the active surface reports an open modal.
    pub active_modal: bool,
    /// The captured nodes in depth-first pre-order; the position is the
    /// zero-based tool index.
    pub nodes: Vec<ClickSnapshotNode>,
}

/// Hold one captured node view used by the semantic helper stages.
#[derive(Debug, Clone, PartialEq)]
pub struct ClickSnapshotNode {
    /// The zero-based tree depth.
    pub depth: usize,
    /// The `AXRole` string.
    pub role: String,
    /// The supported accessibility actions.
    pub actions: Vec<String>,
    /// The `AXEnabled` tri-state, when measured.
    pub enabled: Option<bool>,
    /// The window-local position as `[x, y]`.
    pub position: Option<[f64; 2]>,
    /// The window-local size as `[width, height]`.
    pub size: Option<[f64; 2]>,
    /// The captured element handle token, when present.
    pub handle: Option<u64>,
}

/// Report the modal route for one indexed semantic AXPress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalIndexedActionRoute {
    /// No active modal applies; tag 0.
    NotApplicable,
    /// An allowed live AXPress button in the active modal; tag 1.
    Allowed,
    /// The modal guard refuses the target; tag 2.
    GuardRefusal,
}

/// The semantic helper seam over the snapshot store, permissions, action
/// dispatch, cursor witness and clock.
///
/// The trait sits at the I/O boundary so unit tests can prove every helper
/// branch without a live desktop.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait ClickAuxHost {
    /// Return the current decoded snapshot view for `pid`.
    fn snapshot(&self, pid: i32) -> Option<ClickSnapshot>;

    /// Return the snapshot-index error for `pid` and `index`, when present.
    fn snapshot_index_error(&self, pid: i32, index: i64) -> Option<String>;

    /// Return a permission-gate failure result, when the gate refuses.
    fn ax_gate(&self, pid: i32) -> Option<OkResult>;

    /// Return an explicit-action window failure result, when preflight refuses.
    fn prepare_action_window(&self, pid: i32, request: &ClickRouteRequest) -> Option<OkResult>;

    /// Run the semantic menu action and return its result; `None` when the
    /// platform seam is unavailable.
    fn perform_semantic_menu_action(
        &self,
        pid: i32,
        index: i64,
        action: &str,
        window_id: Option<u32>,
    ) -> Option<OkResult>;

    /// Perform one raw accessibility action on a captured handle.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the accessibility action fails.
    fn perform_action(&self, pid: i32, handle: u64, action: &str) -> Result<(), PlatformError>;

    /// Capture a fresh snapshot for `pid` and return its observable signature.
    fn fresh_snapshot_signature(&self, pid: i32) -> Option<String>;

    /// Return the current real cursor point, when measurable.
    fn cursor_position(&self) -> Option<ClickPoint>;

    /// Read one environment variable through the platform seam.
    fn env_value(&self, key: &str) -> Option<String>;

    /// Wait `duration` on the injected sleep seam.
    fn sleep(&self, duration: Duration);
}

/// Hold the validated and decoded inputs of one click route.
#[derive(Debug, Clone, PartialEq)]
pub struct ClickRouteRequest {
    /// The raw channel value, when present.
    pub channel: Option<String>,
    /// Whether the caller opted into postcondition verification.
    pub verify_after: bool,
    /// Whether the call originates from a web text-focus context.
    pub web_text_focus: bool,
    /// The screenshot pixel x coordinate.
    pub x: Option<f64>,
    /// The screenshot pixel y coordinate.
    pub y: Option<f64>,
    /// The target window id, when supplied.
    pub window_id: Option<u32>,
    /// The click count.
    pub count: u32,
    /// The resolved mouse button.
    pub button: Button,
    /// The press duration in milliseconds.
    pub hold_ms: i64,
    /// Whether the request explicitly supplied `hold_ms` in its arguments.
    pub hold_ms_present: bool,
    /// The pre-down hover dwell in milliseconds.
    pub hover_ms: Option<i64>,
    /// The node index from `get_app_state`, when supplied.
    pub index: Option<i64>,
    /// The screenshot anchor id, when supplied.
    pub screenshot_id: Option<String>,
}

impl Default for ClickRouteRequest {
    fn default() -> Self {
        Self {
            channel: None,
            verify_after: false,
            web_text_focus: false,
            x: None,
            y: None,
            window_id: None,
            count: COUNT_MIN,
            button: Button::Left,
            hold_ms: HOLD_MS_DEFAULT,
            hold_ms_present: false,
            hover_ms: None,
            index: None,
            screenshot_id: None,
        }
    }
}

impl ClickRouteRequest {
    /// Map the decoded `click` arguments into a route request.
    #[must_use]
    pub fn from_args(args: &ClickArgs) -> Self {
        Self {
            channel: args.channel.map(channel_name),
            verify_after: args.verify_after.unwrap_or(false),
            web_text_focus: false,
            x: args.x,
            y: args.y,
            window_id: args.window_id,
            count: args.count.unwrap_or(COUNT_MIN),
            button: args.mouse_button.or(args.button).unwrap_or(Button::Left),
            hold_ms: args.hold_ms,
            hold_ms_present: false,
            hover_ms: args.hover_ms,
            index: args.index,
            screenshot_id: args.screenshot_id.clone(),
        }
    }
}

fn channel_name(channel: ArgsChannel) -> String {
    match channel {
        ArgsChannel::Auto => "auto".to_owned(),
        ArgsChannel::Skylight => "skylight".to_owned(),
        ArgsChannel::Public => "public".to_owned(),
    }
}

/// Hold the screenshot anchor carried into burst validation and title drift.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClickAnchor {
    /// The anchored window id.
    pub window_id: u32,
    /// The window title captured with the anchor.
    pub title: String,
}

/// Hold the burst context returned by burst validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BurstActionContext {
    /// The burst window id, when known.
    pub window_id: Option<u32>,
}

/// Hold the delivery result and its pending diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClickDelivery {
    /// The delivery result.
    pub result: OkResult,
    /// The pending diagnostic written by delivery, when present.
    pub diagnostic: Option<String>,
}

/// The platform and router stages of one click route.
///
/// The trait sits at the I/O boundary so unit and functional tests can prove
/// the stage order and every short-circuit without a live desktop.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait ClickRouteHost {
    /// Release the public-click lease for `pid`.
    fn release_public_click(&self, pid: i32);

    /// Try the menu-command route; return `Some` to short-circuit.
    fn menu_command(&self, pid: i32, request: &ClickRouteRequest) -> Option<OkResult>;

    /// Release the context-menu state.
    fn release_context_menu(&self);

    /// Drop the cached AX element for `pid`.
    fn drop_cached_ax_element(&self, pid: i32);

    /// Try the indexed semantic AX press; return `Some` to short-circuit.
    fn indexed_ax_press(&self, pid: i32, request: &ClickRouteRequest) -> Option<OkResult>;

    /// Look up the screenshot anchor for `pid`.
    fn anchor(&self, pid: i32) -> Option<ClickAnchor>;

    /// Validate the burst context for the anchored window.
    fn burst_validate(
        &self,
        pid: i32,
        window_id: Option<u32>,
        verify_after: bool,
    ) -> Option<BurstActionContext>;

    /// Deliver the click and return its result and pending diagnostic.
    fn deliver(
        &self,
        pid: i32,
        request: &ClickRouteRequest,
        burst: Option<BurstActionContext>,
    ) -> ClickDelivery;

    /// Return the current title of `window_id` for the drift check.
    fn current_window_title(&self, pid: i32, window_id: u32) -> Option<String>;

    /// Deliver the click through an explicit channel.
    fn click_with_explicit_channel<'a>(
        &self,
        pid: i32,
        channel: ClickChannel,
        request: &ClickRouteRequest,
        control: Option<&'a ClickControl<'a>>,
    ) -> OkResult;
}

/// Route one click to `pid` through the injected host.
///
/// The channel is validated before any host call. An explicit channel calls
/// only `release_context_menu` and `click_with_explicit_channel`; the automatic
/// path runs the pinned stage order and joins diagnostics with `" | "`.
#[must_use]
pub fn route(
    pid: i32,
    request: &ClickRouteRequest,
    host: &(impl ClickRouteHost + ?Sized),
) -> OkResult {
    route_inner(pid, request, host, None)
}

/// Route one click while polling cancellation and the request deadline.
///
/// Cancellation and the deadline are polled before every automatic stage and
/// before delivery. A stopped request returns `cancelled` or
/// `deadline_exceeded` without running the remaining stages.
#[must_use]
pub fn route_with_control(
    pid: i32,
    request: &ClickRouteRequest,
    host: &(impl ClickRouteHost + ?Sized),
    control: &ClickControl<'_>,
) -> OkResult {
    route_inner(pid, request, host, Some(control))
}

fn route_inner(
    pid: i32,
    request: &ClickRouteRequest,
    host: &(impl ClickRouteHost + ?Sized),
    control: Option<&ClickControl<'_>>,
) -> OkResult {
    let channel = match parse_channel(request.channel.as_deref()) {
        Ok(channel) => channel,
        Err(ChannelError) => return channel_error_result(),
    };
    if channel != ClickChannel::Auto {
        if let Some(result) = check_stop(control) {
            return result;
        }
        host.release_context_menu();
        if let Some(result) = check_stop(control) {
            return result;
        }
        return host.click_with_explicit_channel(pid, channel, request, control);
    }
    if let Some(result) = check_stop(control) {
        return result;
    }
    host.release_public_click(pid);
    if let Some(result) = check_stop(control) {
        return result;
    }
    if let Some(result) = host.menu_command(pid, request) {
        return result;
    }
    if let Some(result) = check_stop(control) {
        return result;
    }
    host.release_context_menu();
    host.drop_cached_ax_element(pid);
    if let Some(result) = check_stop(control) {
        return result;
    }
    if !request.web_text_focus {
        if let Some(result) = host.indexed_ax_press(pid, request) {
            return result;
        }
    }
    if let Some(result) = check_stop(control) {
        return result;
    }
    let anchor = host.anchor(pid);
    let burst = host.burst_validate(
        pid,
        anchor.as_ref().map(|anchor| anchor.window_id),
        request.verify_after,
    );
    if let Some(result) = check_stop(control) {
        return result;
    }
    let delivery = host.deliver(pid, request, burst);
    finalize_delivery(pid, host, anchor.as_ref(), delivery)
}

fn check_stop(control: Option<&ClickControl<'_>>) -> Option<OkResult> {
    let control = control?;
    poll_stop(control.cancel, control.clock, control.deadline).map(stop_result)
}

fn stop_result(reason: StopReason) -> OkResult {
    let text = match reason {
        StopReason::Cancelled => ERROR_CANCELLED,
        StopReason::Deadline => ERROR_DEADLINE_EXCEEDED,
    };
    failure_error(text)
}

/// Deliver one click sequence while polling cancellation and the deadline.
///
/// Each click state is posted once, after its hover or hold delay. The stop
/// condition is polled before every delay, after every delay and before the
/// post, so cancellation during a delay stops before the next state is posted.
///
/// # Errors
///
/// Return [`ClickLoopStop::Stopped`] when cancellation or the deadline stops
/// the loop, or [`ClickLoopStop::Failed`] when the post callback fails.
pub fn deliver_click_states(
    count: u32,
    hold_ms: i64,
    hover_ms: Option<i64>,
    control: &ClickControl<'_>,
    mut sleep: impl FnMut(Duration),
    mut post: impl FnMut(&ClickStep) -> Result<(), PlatformError>,
) -> Result<(), ClickLoopStop> {
    let steps = click_steps(count, hold_ms, hover_ms);
    for step in steps.iter().filter(|step| step.mouse_down) {
        poll_loop(control)?;
        if let Some(delay) = step.delay_before {
            sleep(delay);
            poll_loop(control)?;
        }
        post(step).map_err(ClickLoopStop::Failed)?;
    }
    Ok(())
}

fn poll_loop(control: &ClickControl<'_>) -> Result<(), ClickLoopStop> {
    match poll_stop(control.cancel, control.clock, control.deadline) {
        Some(reason) => Err(ClickLoopStop::Stopped(reason)),
        None => Ok(()),
    }
}

fn finalize_delivery(
    pid: i32,
    host: &(impl ClickRouteHost + ?Sized),
    anchor: Option<&ClickAnchor>,
    delivery: ClickDelivery,
) -> OkResult {
    let ClickDelivery { result, diagnostic } = delivery;
    let mut result = normalize_delivery(result);
    let mut diagnostics = Vec::new();
    if let Some(diagnostic) = non_empty(diagnostic) {
        diagnostics.push(diagnostic);
    }
    if let Some(existing) = non_empty(result.message.take()) {
        diagnostics.push(existing);
    }
    append_title_drift_warning(&mut diagnostics, pid, host, anchor);
    if let Some(joined) = join_diagnostics(&diagnostics) {
        result.message = Some(joined);
    }
    result
}

fn non_empty(text: Option<String>) -> Option<String> {
    text.filter(|value| !value.is_empty())
}

fn append_title_drift_warning(
    diagnostics: &mut Vec<String>,
    pid: i32,
    host: &(impl ClickRouteHost + ?Sized),
    anchor: Option<&ClickAnchor>,
) {
    let Some(anchor) = anchor else {
        return;
    };
    let Some(current) = host.current_window_title(pid, anchor.window_id) else {
        return;
    };
    if anchor.title.is_empty() || current.is_empty() || current == anchor.title {
        return;
    }
    diagnostics.push(title_drift_warning(&anchor.title, &current));
}

/// Join diagnostics with the pinned space-pipe-space separator.
///
/// Empty parts are skipped; an all-empty list yields `None`.
#[must_use]
pub fn join_diagnostics(parts: &[String]) -> Option<String> {
    let joined = parts
        .iter()
        .filter(|part| !part.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(DIAGNOSTIC_SEPARATOR);
    (!joined.is_empty()).then_some(joined)
}

/// Build the post-delivery title drift warning.
#[must_use]
pub fn title_drift_warning(old_title: &str, new_title: &str) -> String {
    format!("{TITLE_DRIFT_PREFIX}{old_title}{TITLE_DRIFT_SEPARATOR}{new_title}{TITLE_DRIFT_SUFFIX}")
}

/// Return the snapshot-index error for `index`, when the snapshot is absent
/// or the index is out of range.
#[must_use]
pub fn snapshot_index_error(snapshot: Option<&ClickSnapshot>, index: i64) -> Option<String> {
    let Some(snapshot) = snapshot else {
        return Some(ERROR_NO_CACHED_SNAPSHOT.to_owned());
    };
    let in_range =
        index >= 0 && usize::try_from(index).is_ok_and(|position| position < snapshot.nodes.len());
    if in_range {
        return None;
    }
    // The 0.7.10 snapshotIndexError literal pieces are unverified
    // (`p4-select-text-helpers.md` §9); reuse the existing typed index refusal
    // instead of inventing bytes.
    Some(
        BindingError::IndexOutOfRange {
            index,
            node_count: snapshot.nodes.len(),
        }
        .to_string(),
    )
}

fn node_position(snapshot: &ClickSnapshot, index: i64) -> Option<usize> {
    let position = usize::try_from(index).ok()?;
    snapshot.nodes.get(position)?;
    Some(position)
}

fn parent_position(snapshot: &ClickSnapshot, position: usize) -> Option<usize> {
    let node = snapshot.nodes.get(position)?;
    snapshot
        .nodes
        .iter()
        .enumerate()
        .take(position)
        .rev()
        .find(|(_, candidate)| candidate.depth < node.depth)
        .map(|(parent, _)| parent)
}

fn node_path(snapshot: &ClickSnapshot, position: usize) -> Option<Vec<usize>> {
    let mut path = vec![position];
    let mut current = position;
    while snapshot.nodes.get(current)?.depth > 0 {
        let parent = parent_position(snapshot, current)?;
        path.push(parent);
        current = parent;
    }
    path.reverse();
    Some(path)
}

fn is_strict_prefix(prefix: &[usize], target: &[usize]) -> bool {
    prefix.len() < target.len() && target.starts_with(prefix)
}

/// Return whether `index` names a menu-bar item or lies in a menu-bar subtree.
#[must_use]
pub fn snapshot_index_is_menu_bar_target(snapshot: &ClickSnapshot, index: i64) -> bool {
    let Some(position) = node_position(snapshot, index) else {
        return false;
    };
    let Some(target) = snapshot.nodes.get(position) else {
        return false;
    };
    let Some(target_path) = node_path(snapshot, position) else {
        return false;
    };
    if target.role == "AXMenuBarItem" {
        if let Some((_, parent_path)) = target_path.split_last() {
            let has_bar_parent = snapshot.nodes.iter().enumerate().any(|(candidate, node)| {
                node.role == "AXMenuBar"
                    && node_path(snapshot, candidate).is_some_and(|path| path == parent_path)
            });
            if has_bar_parent {
                return true;
            }
        }
    }
    snapshot.nodes.iter().enumerate().any(|(candidate, node)| {
        (node.role == "AXMenuBar" || node.role == "AXMenuBarItem")
            && node_path(snapshot, candidate)
                .is_some_and(|path| is_strict_prefix(&path, &target_path))
    })
}

/// Return the position of the deepest captured `AXMenu` ancestor of `index`.
///
/// The closed-menu predicate is not in the recovered helper note; this returns
/// the deepest captured `AXMenu` root without inventing a closed-state check.
#[must_use]
pub fn snapshot_context_menu_root(snapshot: &ClickSnapshot, index: i64) -> Option<usize> {
    let position = node_position(snapshot, index)?;
    let target = snapshot.nodes.get(position)?;
    if target.role != "AXMenu" && target.role != "AXMenuItem" {
        return None;
    }
    if snapshot_index_is_menu_bar_target(snapshot, index) {
        return None;
    }
    let target_path = node_path(snapshot, position)?;
    snapshot
        .nodes
        .iter()
        .enumerate()
        .filter(|(candidate, node)| {
            node.role == "AXMenu"
                && node_path(snapshot, *candidate)
                    .is_some_and(|path| is_strict_prefix(&path, &target_path))
        })
        .max_by_key(|(candidate, _)| node_path(snapshot, *candidate).map_or(0, |path| path.len()))
        .map(|(candidate, _)| candidate)
}

fn has_action(node: &ClickSnapshotNode, action: &str) -> bool {
    node.actions.iter().any(|candidate| candidate == action)
}

fn left_single_no_timing(request: &ClickRouteRequest) -> bool {
    request.button == Button::Left
        && request.count == 1
        && request.hover_ms.is_none()
        && !request.hold_ms_present
}

/// Classify the modal route for one indexed semantic AXPress.
///
/// The recovered helper note does not give the `modalActionRoot` lookup, so an
/// active modal with a live `AXPress` button uses the documented button,
/// count and timing guards instead of guessing a root path.
#[must_use]
pub fn modal_indexed_action_route(
    snapshot: &ClickSnapshot,
    index: i64,
    request: &ClickRouteRequest,
) -> ModalIndexedActionRoute {
    if !snapshot.active_modal {
        return ModalIndexedActionRoute::NotApplicable;
    }
    let Some(position) = node_position(snapshot, index) else {
        return ModalIndexedActionRoute::NotApplicable;
    };
    let Some(node) = snapshot.nodes.get(position) else {
        return ModalIndexedActionRoute::NotApplicable;
    };
    if node.role != "AXButton" {
        return ModalIndexedActionRoute::NotApplicable;
    }
    if !left_single_no_timing(request) || !has_action(node, ACTION_AX_PRESS) {
        return ModalIndexedActionRoute::GuardRefusal;
    }
    ModalIndexedActionRoute::Allowed
}

fn is_ancestor_barrier(role: &str) -> bool {
    matches!(role, "AXWebArea" | "AXWindow" | "AXApplication")
}

/// Walk the ancestor chain of an `AXStaticText` target and return the position
/// of the nearest pressable `AXButton` ancestor.
#[must_use]
pub fn indexed_static_text_ax_press_ancestor(
    snapshot: &ClickSnapshot,
    index: i64,
    request: &ClickRouteRequest,
) -> Option<usize> {
    if !left_single_no_timing(request) || snapshot.active_modal {
        return None;
    }
    let position = node_position(snapshot, index)?;
    let target = snapshot.nodes.get(position)?;
    if target.role != "AXStaticText" || target.enabled == Some(false) {
        return None;
    }
    let mut visited = HashSet::new();
    let mut current = position;
    visited.insert(current);
    loop {
        let parent = parent_position(snapshot, current)?;
        if !visited.insert(parent) {
            return None;
        }
        let node = snapshot.nodes.get(parent)?;
        if is_ancestor_barrier(&node.role) {
            return None;
        }
        if node.role == "AXButton" && has_action(node, ACTION_AX_PRESS) {
            return Some(parent);
        }
        current = parent;
    }
}

/// Return whether a `press_node` target is eligible for indexed AXPress.
///
/// The recovered helper note lists native-window-control, native-file-panel
/// and editor-toolbar exclusions without their predicates; this keeps the
/// documented button/action/count/timing guard and the modal route.
#[must_use]
pub fn should_use_indexed_button_ax_press(
    snapshot: &ClickSnapshot,
    index: i64,
    request: &ClickRouteRequest,
) -> bool {
    if !left_single_no_timing(request) {
        return false;
    }
    let Some(position) = node_position(snapshot, index) else {
        return false;
    };
    let Some(node) = snapshot.nodes.get(position) else {
        return false;
    };
    if node.role != "AXButton" || !has_action(node, ACTION_AX_PRESS) {
        return false;
    }
    modal_indexed_action_route(snapshot, index, request) == ModalIndexedActionRoute::Allowed
        || !snapshot.active_modal
}

/// Return whether a captured node frame is degenerate or non-finite.
///
/// The exact `shouldRejectDegenerateSizeIndexClick` predicate is not recovered;
/// reject only a non-finite or non-positive extent (no invented tolerance).
#[must_use]
pub fn should_reject_degenerate_frame(node: &ClickSnapshotNode) -> bool {
    let Some([width, height]) = node.size else {
        return false;
    };
    !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0
}

/// Return the observable state signature of a snapshot.
///
/// The 0.7.10 `observableAXStateSignature` body is not recovered; this stable
/// debug representation distinguishes the same observable node fields.
#[must_use]
pub fn observable_ax_state_signature(snapshot: &ClickSnapshot) -> String {
    format!("{snapshot:?}")
}

/// Run the menu-command semantic stage for one click.
///
/// Return `None` when the target is not a menu-bar or context-menu target.
/// Return `Some` with the semantic result or a typed refusal otherwise.
#[must_use]
pub fn click_menu_command_if_needed(
    pid: i32,
    request: &ClickRouteRequest,
    host: &impl ClickAuxHost,
) -> Option<OkResult> {
    let index = request.index?;
    let snapshot = host.snapshot(pid)?;
    let hit = snapshot_index_is_menu_bar_target(&snapshot, index)
        || snapshot_context_menu_root(&snapshot, index).is_some();
    if !hit {
        return None;
    }
    if !left_single_no_timing(request) {
        return Some(failure_error(ERROR_MENU_CLICK_SHAPE));
    }
    if let Some(failure) = host.ax_gate(pid) {
        return Some(failure);
    }
    if let Some(failure) = host.prepare_action_window(pid, request) {
        return Some(failure);
    }
    let result = host
        .perform_semantic_menu_action(pid, index, ACTION_AX_PRESS, request.window_id)
        .unwrap_or_else(platform_unavailable_result);
    Some(result)
}

/// Run the indexed semantic AXPress stage for one click.
///
/// Return `None` when the click is not handled by this stage. Return `Some`
/// with a delivered, verified or refused result otherwise.
#[must_use]
pub fn click_indexed_semantic_ax_press(
    pid: i32,
    request: &ClickRouteRequest,
    host: &impl ClickAuxHost,
) -> Option<OkResult> {
    if request.x.is_some() || request.y.is_some() {
        return None;
    }
    let index = request.index?;
    if let Some(message) = host.snapshot_index_error(pid, index) {
        return Some(failure_error(&message));
    }
    let snapshot = host.snapshot(pid)?;
    if modal_indexed_action_route(&snapshot, index, request)
        == ModalIndexedActionRoute::GuardRefusal
    {
        return Some(modal_guard_result());
    }
    let target_position = match indexed_static_text_ax_press_ancestor(&snapshot, index, request) {
        Some(ancestor) => ancestor,
        None => {
            if !should_use_indexed_button_ax_press(&snapshot, index, request) {
                return None;
            }
            node_position(&snapshot, index)?
        }
    };
    if let Some(failure) = host.prepare_action_window(pid, request) {
        return Some(failure);
    }
    if let Some(failure) = host.ax_gate(pid) {
        return Some(failure);
    }
    finish_indexed_press(pid, request, &snapshot, index, target_position, host)
}

fn finish_indexed_press(
    pid: i32,
    request: &ClickRouteRequest,
    snapshot: &ClickSnapshot,
    index: i64,
    target_position: usize,
    host: &impl ClickAuxHost,
) -> Option<OkResult> {
    let args_position = node_position(snapshot, index)?;
    let args_node = snapshot.nodes.get(args_position)?;
    let target_node = snapshot.nodes.get(target_position)?;
    if args_node.enabled == Some(false) || target_node.enabled == Some(false) {
        return Some(failure_error(ERROR_DISABLED_TARGET));
    }
    if should_reject_degenerate_frame(target_node) {
        return Some(failure_error(ERROR_DEGENERATE_FRAME));
    }
    let Some(handle) = target_node.handle else {
        return Some(failure_error(ERROR_NO_CAPTURED_HANDLE));
    };
    let before = host.cursor_position();
    let mut result = deliver_indexed_ax_press(host, pid, handle);
    if result.ok && request.verify_after {
        result = verify_indexed_press(snapshot, pid, host, result);
    }
    let strip = host.env_value(FRAME_STRIP_HANDSHAKE_ENV);
    let current = host.cursor_position();
    Some(annotate_user_intervention(
        result,
        before,
        current,
        strip.as_deref(),
    ))
}

fn modal_guard_result() -> OkResult {
    let mut result = failure_error(ERROR_MODAL_GUARD);
    result.used_backend = Some(USED_BACKEND_MODAL_GUARD.to_owned());
    result
}

fn deliver_indexed_ax_press(host: &impl ClickAuxHost, pid: i32, handle: u64) -> OkResult {
    let mut result = empty_result(true);
    result.verified = Some(false);
    result.verification_required = Some(VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT.to_owned());
    result.effect = Some(EFFECT_UNVERIFIABLE.to_owned());
    result.message = Some(MESSAGE_AX_PRESS_DELIVERED.to_owned());
    result.used_backend = Some(USED_BACKEND_AX_PRESS.to_owned());
    match host.perform_action(pid, handle, ACTION_AX_PRESS) {
        Ok(()) => result,
        Err(error) => {
            // The PlatformError seam does not distinguish AXActionError
            // `cannotComplete`; report the thrown error shape instead.
            let mut failure = failure_error(&error.to_string());
            failure.used_backend = Some(USED_BACKEND_AX_PRESS.to_owned());
            failure
        }
    }
}

fn verify_indexed_press(
    snapshot: &ClickSnapshot,
    pid: i32,
    host: &impl ClickAuxHost,
    result: OkResult,
) -> OkResult {
    let before = observable_ax_state_signature(snapshot);
    let mut changed = false;
    for delay in VERIFY_POLL_DELAYS {
        host.sleep(delay);
        if let Some(after) = host.fresh_snapshot_signature(pid) {
            if after != before {
                changed = true;
                break;
            }
        }
    }
    recording_verification(result, changed)
}

/// Apply the postcondition-verification outcome to an AXPress result.
#[must_use]
pub fn recording_verification(mut result: OkResult, changed: bool) -> OkResult {
    if !result.ok {
        return result;
    }
    if changed {
        result.verified = Some(true);
        result.verification_required = None;
        if result
            .effect
            .as_deref()
            .is_none_or(|effect| effect == EFFECT_UNVERIFIABLE)
        {
            result.effect = None;
        }
        return result;
    }
    result.effect = Some(EFFECT_UNVERIFIABLE.to_owned());
    result.verification_required = Some(VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT.to_owned());
    result.verified = Some(false);
    result.message = Some(join_message(
        result.message.as_deref(),
        ERROR_POSTCONDITION_NOT_OBSERVED,
    ));
    result
}

/// Annotate a delivered AXPress result when the real cursor moved more than
/// the 5.0 pt threshold during the action.
#[must_use]
pub fn annotate_user_intervention(
    mut result: OkResult,
    before: Option<ClickPoint>,
    current: Option<ClickPoint>,
    strip_env: Option<&str>,
) -> OkResult {
    if strip_env == Some("0") {
        return result;
    }
    let (Some(before), Some(current)) = (before, current) else {
        return result;
    };
    let distance = (current.x - before.x).hypot(current.y - before.y);
    if distance > USER_INTERVENTION_THRESHOLD {
        result.user_intervened = Some(true);
        result.message = Some(join_message(
            result.message.as_deref(),
            MESSAGE_USER_INTERVENED,
        ));
    }
    result
}

fn join_message(existing: Option<&str>, extra: &str) -> String {
    match existing {
        Some(existing) => format!("{existing}{DIAGNOSTIC_SEPARATOR}{extra}"),
        None => extra.to_owned(),
    }
}

#[cfg(test)]
mod tests;

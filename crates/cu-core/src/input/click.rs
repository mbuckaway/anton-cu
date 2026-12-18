// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `click` route: channel gate, order of routing stages, and diagnostics
//! (RE4 RT37).
//!
//! The channel is validated before any input. An explicit channel skips the
//! automatic stages. The automatic order is release public click → menu
//! command → drop the cached AX element → indexed AX press unless
//! `web_text_focus` → anchor → burst validate → deliver. Diagnostics join with
//! a space-pipe-space separator, and a post-delivery title drift warns
//! without changing `ok`.

use std::time::Duration;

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
pub const TITLE_DRIFT_SEPARATOR: &str = "\" — \"";

/// The suffix of the post-delivery title drift warning.
pub const TITLE_DRIFT_SUFFIX: &str =
    "\" — the page may have changed; re-observe before trusting coordinates";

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
    /// The pre-down hover dwell in milliseconds.
    pub hover_ms: Option<i64>,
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
            hover_ms: None,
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
            hover_ms: args.hover_ms,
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
    fn menu_command(&self, pid: i32) -> Option<OkResult>;

    /// Release the context-menu state.
    fn release_context_menu(&self);

    /// Drop the cached AX element for `pid`.
    fn drop_cached_ax_element(&self, pid: i32);

    /// Try the indexed semantic AX press; return `Some` to short-circuit.
    fn indexed_ax_press(&self, pid: i32) -> Option<OkResult>;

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
    fn click_with_explicit_channel(
        &self,
        pid: i32,
        channel: ClickChannel,
        request: &ClickRouteRequest,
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
    let channel = match parse_channel(request.channel.as_deref()) {
        Ok(channel) => channel,
        Err(ChannelError) => return channel_error_result(),
    };
    if channel != ClickChannel::Auto {
        host.release_context_menu();
        return host.click_with_explicit_channel(pid, channel, request);
    }
    host.release_public_click(pid);
    if let Some(result) = host.menu_command(pid) {
        return result;
    }
    host.release_context_menu();
    host.drop_cached_ax_element(pid);
    if !request.web_text_focus {
        if let Some(result) = host.indexed_ax_press(pid) {
            return result;
        }
    }
    let anchor = host.anchor(pid);
    let burst = host.burst_validate(
        pid,
        anchor.as_ref().map(|anchor| anchor.window_id),
        request.verify_after,
    );
    let delivery = host.deliver(pid, request, burst);
    finalize_delivery(pid, host, anchor.as_ref(), delivery)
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

#[cfg(test)]
mod tests;

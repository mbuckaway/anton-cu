// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `press_key` route: Unicode-whitespace tokenisation, single/batch
//! routing by token count, and the per-token shortcut paths (RE4 RT39).
//!
//! `keys` splits on Unicode whitespace with empty fields dropped. Fewer than
//! two tokens take the single-key path, which captures an open-panel baseline
//! first. Two or more tokens take the ordered batch path, which records a
//! dispatch timestamp per token and returns the fixture-pinned batch delivery
//! message when the last token was dispatched. Menu-command shortcuts are
//! pressed as menu items, `ctrl+a` uses a verified Select All on a focused
//! text target, `space` spells the space key, background delivery is the
//! default and `activate:true` is the only raise path. The loop polls the
//! shared RT36 cancellation flag and posts nothing after a stop.

use std::time::Duration;

use crate::clock::Clock;
use crate::input::verify::{VERIFICATION_SCREENSHOT, unverifiable};
use crate::input::{Cancellation, StopReason, poll_stop};
use crate::platform::PlatformError;
use crate::result::OkResult;
use crate::tools::press_key::Args;

/// The error text for a cancelled request.
pub const ERROR_CANCELLED: &str = "cancelled";

/// The error text for a request whose deadline passed.
pub const ERROR_DEADLINE_EXCEEDED: &str = "deadline_exceeded";

/// The hold between a batch key-down and its key-up (U-30,
/// `input/key-batch-timing.json`).
pub const KEY_HOLD: Duration = Duration::from_millis(100);

/// The gap between batch tokens, applied after each key-up (U-30,
/// `input/key-batch-timing.json`).
pub const INTER_KEY_GAP: Duration = Duration::from_millis(70);

/// The token spelling that names the space key.
pub const KEY_SPACE: &str = "space";

/// The open-panel witness shortcut literal.
pub const OPEN_PANEL_SHORTCUT: &str = "cmd+o";

/// Hold the modifier set of one key spec.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    /// Whether Command is held.
    pub cmd: bool,
    /// Whether Control is held.
    pub ctrl: bool,
    /// Whether Option is held.
    pub alt: bool,
    /// Whether Shift is held.
    pub shift: bool,
}

/// Hold one parsed key chord.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeySpec {
    /// The parsed modifier set.
    pub modifiers: Modifiers,
    /// The lowercased key name; `space` is spelled `space`.
    pub key: String,
}

impl KeySpec {
    /// Parse one key token into its modifiers and key name.
    #[must_use]
    pub fn parse(token: &str) -> Self {
        let mut parts = token.split('+');
        let key_part = parts.next_back().unwrap_or_default();
        let mut modifiers = Modifiers::default();
        for part in parts {
            match part.to_ascii_lowercase().as_str() {
                "cmd" | "command" | "meta" => modifiers.cmd = true,
                "ctrl" | "control" => modifiers.ctrl = true,
                "alt" | "opt" | "option" => modifiers.alt = true,
                "shift" => modifiers.shift = true,
                _ => {}
            }
        }
        Self {
            modifiers,
            key: key_part.to_ascii_lowercase(),
        }
    }

    /// Return true when this token is the `ctrl+a` select-all chord.
    #[must_use]
    pub fn is_select_all(&self) -> bool {
        self.modifiers.ctrl
            && !self.modifiers.cmd
            && !self.modifiers.alt
            && !self.modifiers.shift
            && self.key.eq_ignore_ascii_case("a")
    }
}

/// Split `keys` on Unicode whitespace, dropping empty fields.
#[must_use]
pub fn tokenize_keys(keys: &str) -> Vec<String> {
    keys.split_whitespace().map(str::to_owned).collect()
}

/// Hold the open-panel baseline captured before a single-key press.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OpenPanelBaseline(pub u64);

/// Name a focused text target for a verified Select All.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextTarget(pub u64);

/// Report the outcome of a verified Select All attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectAllOutcome {
    /// The selection was positively verified.
    Verified,
    /// The selection could not be verified.
    NotVerified,
}

/// Hold one token ready for dispatch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyDispatch {
    /// The original token text.
    pub token: String,
    /// The parsed key chord.
    pub spec: KeySpec,
    /// Whether delivery stays in the background.
    pub background: bool,
    /// The open-panel baseline on the single-key path, when captured.
    pub panel_baseline: Option<OpenPanelBaseline>,
    /// The batch dispatch timestamp, when this is a batch token.
    pub dispatch_at: Option<Duration>,
}

/// Hold the decoded inputs of one `press_key` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PressKeyRequest {
    /// The resolved target process id.
    pub pid: i32,
    /// The raw `keys` string.
    pub keys: String,
    /// Whether to raise the app as the foreground fallback.
    pub activate: bool,
    /// The target window, when known.
    pub window_id: Option<u32>,
    /// The screenshot id anchor, when present.
    pub screenshot_id: Option<String>,
}

impl PressKeyRequest {
    /// Map the decoded `press_key` arguments into a request.
    #[must_use]
    pub fn from_args(pid: i32, args: &Args) -> Self {
        Self {
            pid,
            keys: args.keys.clone(),
            activate: args.activate.unwrap_or(false),
            window_id: args.window_id,
            screenshot_id: args.screenshot_id.clone(),
        }
    }
}

/// Hold the cancellation poll inputs for one `press_key` call.
pub struct PressKeyControl<'a> {
    /// The shared cancellation flag.
    pub cancel: &'a Cancellation,
    /// The injected monotonic clock.
    pub clock: &'a dyn Clock,
    /// The request deadline, when one is set.
    pub deadline: Option<Duration>,
}

/// The platform boundary of one `press_key` call.
///
/// Every method crosses an I/O boundary, so unit tests mock this trait.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait PressKeyHost {
    /// Capture the open-panel baseline before the single-key press.
    fn capture_open_panel_baseline(&self, pid: i32) -> OpenPanelBaseline;

    /// Press a menu-command shortcut as its menu item; `None` when no item
    /// matches.
    fn menu_command(&self, pid: i32, shortcut: &str) -> Option<OkResult>;

    /// Return the focused text target for a verified Select All, when one
    /// exists.
    fn focused_text_target(&self, pid: i32) -> Option<TextTarget>;

    /// Perform a verified Select All on the focused text target.
    fn verified_select_all(&self, pid: i32, target: &TextTarget) -> SelectAllOutcome;

    /// Deliver one parsed key token to `pid`.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the platform cannot deliver the key.
    fn deliver_key(&self, pid: i32, dispatch: &KeyDispatch) -> Result<(), PlatformError>;

    /// Raise the target application for the `activate:true` fallback.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the application cannot be raised.
    fn raise_app(&self, pid: i32) -> Result<(), PlatformError>;
}

enum TokenResult {
    Handled(Box<OkResult>),
    Dispatched,
}

/// Run one `press_key` request through the injected host.
///
/// Fewer than two tokens route to the single-key path; two or more route to
/// the ordered batch path. A cancelled or expired request returns a failing
/// result before any host call.
#[must_use]
pub fn press_key(
    request: &PressKeyRequest,
    host: &dyn PressKeyHost,
    control: &PressKeyControl<'_>,
) -> OkResult {
    if let Some(result) = stop_result(control) {
        return result;
    }
    let tokens = tokenize_keys(&request.keys);
    if tokens.len() < 2 {
        return press_single(request, host, control);
    }
    deliver_batch(request, &tokens, host, control)
}

fn press_single(
    request: &PressKeyRequest,
    host: &dyn PressKeyHost,
    control: &PressKeyControl<'_>,
) -> OkResult {
    let baseline = host.capture_open_panel_baseline(request.pid);
    if request.activate {
        if let Err(error) = host.raise_app(request.pid) {
            return failure_result(error.to_string());
        }
    }
    if let Some(result) = stop_result(control) {
        return result;
    }
    let dispatch = KeyDispatch {
        token: request.keys.clone(),
        spec: KeySpec::parse(&request.keys),
        background: !request.activate,
        panel_baseline: Some(baseline),
        dispatch_at: None,
    };
    match route_token(request.pid, &dispatch, host) {
        Ok(TokenResult::Handled(result)) => *result,
        Ok(TokenResult::Dispatched) => unverifiable(),
        Err(error) => failure_result(error.to_string()),
    }
}

fn deliver_batch(
    request: &PressKeyRequest,
    tokens: &[String],
    host: &dyn PressKeyHost,
    control: &PressKeyControl<'_>,
) -> OkResult {
    if request.activate {
        if let Err(error) = host.raise_app(request.pid) {
            return failure_result(error.to_string());
        }
    }
    let mut last_result: Option<OkResult> = None;
    for token in tokens {
        if let Some(result) = stop_result(control) {
            return result;
        }
        let at = control.clock.now();
        let dispatch = KeyDispatch {
            token: token.clone(),
            spec: KeySpec::parse(token),
            background: !request.activate,
            panel_baseline: None,
            dispatch_at: Some(at),
        };
        match route_token(request.pid, &dispatch, host) {
            Ok(TokenResult::Handled(result)) => {
                if !result.ok {
                    return *result;
                }
                last_result = Some(*result);
            }
            Ok(TokenResult::Dispatched) => last_result = None,
            Err(error) => return failure_result(error.to_string()),
        }
    }
    last_result.unwrap_or_else(|| batch_delivery_result(tokens))
}

/// Build the delivered batch result pinned by the U-30 runtime fixture.
///
/// The result is `ok:true`, `verified:false`,
/// `verification_required:"screenshot"` and the ordered token message; it has
/// no `effect` or `used_backend` field.
#[must_use]
pub fn batch_delivery_result(tokens: &[String]) -> OkResult {
    let mut result = empty_result(true);
    result.verified = Some(false);
    result.verification_required = Some(VERIFICATION_SCREENSHOT.to_owned());
    result.message = Some(format!(
        "delivered {} keys in order: {}",
        tokens.len(),
        tokens.join(" ")
    ));
    result
}

fn route_token(
    pid: i32,
    dispatch: &KeyDispatch,
    host: &dyn PressKeyHost,
) -> Result<TokenResult, PlatformError> {
    if dispatch.spec.is_select_all() {
        if let Some(target) = host.focused_text_target(pid) {
            let outcome = host.verified_select_all(pid, &target);
            return Ok(TokenResult::Handled(Box::new(select_all_result(outcome))));
        }
    }
    if let Some(result) = host.menu_command(pid, &dispatch.token) {
        return Ok(TokenResult::Handled(Box::new(result)));
    }
    host.deliver_key(pid, dispatch)?;
    Ok(TokenResult::Dispatched)
}

fn select_all_result(outcome: SelectAllOutcome) -> OkResult {
    match outcome {
        SelectAllOutcome::Verified => {
            let mut result = empty_result(true);
            result.verified = Some(true);
            result
        }
        SelectAllOutcome::NotVerified => unverifiable(),
    }
}

fn stop_result(control: &PressKeyControl<'_>) -> Option<OkResult> {
    let reason = poll_stop(control.cancel, control.clock, control.deadline)?;
    let text = match reason {
        StopReason::Cancelled => ERROR_CANCELLED,
        StopReason::Deadline => ERROR_DEADLINE_EXCEEDED,
    };
    Some(failure_result(text.to_owned()))
}

fn failure_result(error: String) -> OkResult {
    let mut result = empty_result(false);
    result.error = Some(error);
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

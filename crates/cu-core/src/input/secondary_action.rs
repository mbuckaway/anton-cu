// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `perform_secondary_action` match, guards, recovery arm and menu
//! verification (RE4 RT42).
//!
//! The action selector resolves in three passes: exact raw action -> display
//! name -> canonical raw action, defaulting to `AXShowMenu`. Menu-bar targets
//! and targets outside a captured context menu go to the semantic menu path.
//! Context-menu targets enforce the native-sheet guard and same-window
//! ownership, arm the RT46 recovery seam, deliver once and poll up to
//! 5 x 0.08 s (about 400 ms) for the open menu. A menu that is not observed
//! returns the non-fatal `unverifiable` outcome with the exact delivered-once
//! message.

use std::time::Duration;

use crate::clock::Clock;
use crate::error::{ObservedErrorCode, ToolFailure};
use crate::input::context_menu::{
    ContextMenuOwner, ContextMenuRecovery, MAINTAIN_INTERVAL, arm_context_menu, native_sheet_guard,
    same_window_ownership, stop_context_menu,
};
use crate::input::verify::unverifiable;
use crate::input::{Cancellation, StopReason, poll_stop};
use crate::platform::PlatformError;
use crate::result::OkResult;
use crate::tools::secondary_action::Args;

pub use crate::tools::secondary_action::DEFAULT_ACTION;

/// The exact menu-not-observed message.
pub const MESSAGE_MENU_NOT_OBSERVED: &str =
    "AXShowMenu delivered once; menu not observed \u{2014} re-observe before continuing";

/// The exact message when no cached snapshot exists for the pid.
pub const ERROR_NO_CACHED_SNAPSHOT: &str = "no cached snapshot \u{2014} call get_app_state first";

/// The exact message when the target has no captured accessibility handle.
pub const ERROR_NO_CAPTURED_HANDLE: &str =
    "AX target has no captured handle \u{2014} call get_app_state again";

/// The error text for a cancelled request.
pub const ERROR_CANCELLED: &str = "cancelled";

/// The error text for a request whose deadline passed.
pub const ERROR_DEADLINE_EXCEEDED: &str = "deadline_exceeded";

/// The maximum number of open-menu observation polls.
pub const MENU_VERIFY_ATTEMPTS: usize = 5;

/// The wait before each open-menu observation poll (0.08 s).
pub const MENU_VERIFY_INTERVAL: Duration = Duration::from_millis(80);

/// The total menu-observation budget (5 x 0.08 s = 400 ms).
pub const MENU_VERIFY_BUDGET: Duration = Duration::from_millis(400);

/// The refusal when the native-sheet guard cannot be measured.
pub const MESSAGE_NATIVE_SHEET_GUARD_UNAVAILABLE: &str =
    "the native-sheet guard could not be measured; refusing the action";

/// The failure when the open-menu probe cannot be measured.
pub const ERROR_MENU_OBSERVATION_UNAVAILABLE: &str =
    "the open-menu probe is unavailable; re-observe before continuing";

/// The number of 20 ms maintenance ticks inside one 80 ms menu poll.
pub const MAINTENANCE_TICKS_PER_POLL: usize = 4;

/// The `recordAction` kind for `perform_secondary_action`.
pub const RECORD_ACTION_KIND: u8 = 9;

/// Hold the opaque handle of an accessibility element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementHandle(pub u64);

/// Hold the cached target facts of one secondary-action call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedTarget {
    /// The target element handle.
    pub element: ElementHandle,
    /// The raw accessibility actions supported by the element.
    pub actions: Vec<String>,
    /// Whether the target is a menu-bar item.
    pub menu_bar_target: bool,
    /// Whether the target sits inside a captured context menu.
    pub context_menu_root: bool,
}

/// Report the cached-target lookup result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetLookup {
    /// The target was found.
    Target(CachedTarget),
    /// The index is not in the cached snapshot.
    IndexError(String),
    /// No cached snapshot exists for the pid.
    MissingSnapshot,
    /// The target has no captured accessibility handle.
    MissingHandle,
}

/// Hold the decoded inputs of one `perform_secondary_action` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecondaryActionRequest {
    /// The resolved target process id.
    pub pid: i32,
    /// The snapshot index of the target element.
    pub index: i64,
    /// The requested action name; default `AXShowMenu`.
    pub action: Option<String>,
    /// The target window, when known.
    pub window_id: Option<u32>,
    /// The screenshot id anchor, when present.
    pub screenshot_id: Option<String>,
    /// The decoded snapshot id.
    pub snapshot_id: Option<String>,
    /// The recovery owner for this request.
    pub owner: ContextMenuOwner,
}

impl SecondaryActionRequest {
    /// Map the decoded `perform_secondary_action` arguments into a request.
    #[must_use]
    pub fn from_args(pid: i32, args: &Args) -> Self {
        Self {
            pid,
            index: args.index,
            action: Some(args.action.clone()),
            window_id: args.window_id,
            screenshot_id: args.screenshot_id.clone(),
            snapshot_id: args.snapshot_id.clone(),
            owner: ContextMenuOwner::default(),
        }
    }
}

/// Hold the cancellation poll inputs for one secondary-action call.
pub struct SecondaryActionControl<'a> {
    /// The shared cancellation flag.
    pub cancel: &'a Cancellation,
    /// The injected monotonic clock.
    pub clock: &'a dyn Clock,
    /// The request deadline, when one is set.
    pub deadline: Option<Duration>,
}

/// The platform boundary of one `perform_secondary_action` call.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait SecondaryActionHost {
    /// Look up the cached target at `index`.
    fn lookup_target(&self, pid: i32, index: i64) -> TargetLookup;

    /// Record one action marker of `kind`.
    fn record_action(&self, pid: i32, index: i64, kind: u8);

    /// Release the retained context menu for `pid`.
    fn release_context_menu(&self, pid: i32);

    /// Return whether the target is blocked by an attached child sheet.
    ///
    /// `None` means the guard could not be measured.
    fn native_sheet_blocked(&self, pid: i32, index: i64, element: ElementHandle) -> Option<bool>;

    /// Return the valid host window id of `element`, when present.
    fn host_window_id(&self, pid: i32, element: ElementHandle) -> Option<u32>;

    /// Invalidate burst coalescing for `pid`.
    fn burst_invalidate(&self, pid: i32);

    /// Perform one raw accessibility action on `element`.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the accessibility action fails.
    fn perform_action(
        &self,
        pid: i32,
        element: ElementHandle,
        action: &str,
    ) -> Result<(), PlatformError>;

    /// Perform the semantic menu action and return its own result.
    fn perform_semantic_menu_action(
        &self,
        pid: i32,
        index: i64,
        action: &str,
        window_id: Option<u32>,
    ) -> OkResult;

    /// Observe whether an open menu is present for `pid`.
    ///
    /// `None` means the probe could not be measured.
    fn observe_open_menu(&self, pid: i32) -> Option<bool>;

    /// Wait `duration` on the injected sleep seam.
    fn sleep(&self, duration: Duration);
}

/// Return the display name of one raw accessibility action.
#[must_use]
pub fn ax_action_display_name(action: &str) -> String {
    let Some(rest) = action.strip_prefix("AX") else {
        return action.to_owned();
    };
    if rest.is_empty() {
        return action.to_owned();
    }
    let mut display = String::with_capacity(rest.len() + 4);
    for (index, ch) in rest.char_indices() {
        if index > 0 && ch.is_ascii_uppercase() {
            display.push(' ');
        }
        display.push(ch);
    }
    display
}

/// Resolve the requested action against the element's raw action list.
///
/// Three passes run in order: exact raw selector, display name, canonical raw
/// selector (case-insensitive). No hit returns the `AXShowMenu` default.
#[must_use]
pub fn match_action(requested: &str, actions: &[String]) -> String {
    if let Some(raw) = actions.iter().find(|raw| raw.as_str() == requested) {
        return (*raw).clone();
    }
    if let Some(raw) = actions
        .iter()
        .find(|raw| ax_action_display_name(raw.as_str()) == requested)
    {
        return (*raw).clone();
    }
    if let Some(raw) = actions
        .iter()
        .find(|raw| raw.eq_ignore_ascii_case(requested))
    {
        return (*raw).clone();
    }
    DEFAULT_ACTION.to_owned()
}

/// Return true when the delivered action must be verified by observing a menu.
#[must_use]
pub fn should_verify_menu_result(requested: Option<&str>, resolved: &str) -> bool {
    requested == Some(DEFAULT_ACTION) || resolved == DEFAULT_ACTION
}

/// Run one `perform_secondary_action` request through the injected host.
#[must_use]
pub fn perform_secondary_action(
    request: &SecondaryActionRequest,
    host: &dyn SecondaryActionHost,
    recovery: Option<&dyn ContextMenuRecovery>,
    control: &SecondaryActionControl<'_>,
) -> OkResult {
    if let Some(result) = stop_result(control) {
        return result;
    }
    let target = match host.lookup_target(request.pid, request.index) {
        TargetLookup::Target(target) => target,
        TargetLookup::IndexError(message) => return failure_result(&message),
        TargetLookup::MissingSnapshot => return failure_result(ERROR_NO_CACHED_SNAPSHOT),
        TargetLookup::MissingHandle => return failure_result(ERROR_NO_CAPTURED_HANDLE),
    };
    host.record_action(request.pid, request.index, RECORD_ACTION_KIND);
    if let Some(result) = stop_result(control) {
        return result;
    }
    let requested = request.action.as_deref();
    let resolved = match_action(requested.unwrap_or(DEFAULT_ACTION), &target.actions);
    if target.menu_bar_target || !target.context_menu_root {
        return host.perform_semantic_menu_action(
            request.pid,
            request.index,
            &resolved,
            request.window_id,
        );
    }
    host.release_context_menu(request.pid);
    let Some(blocked) = host.native_sheet_blocked(request.pid, request.index, target.element)
    else {
        return ToolFailure::observed(
            ObservedErrorCode::NativeSheetGuard,
            MESSAGE_NATIVE_SHEET_GUARD_UNAVAILABLE,
        )
        .into_result();
    };
    if let Err(failure) = native_sheet_guard(blocked) {
        return failure.into_result();
    }
    let host_window_id = host.host_window_id(request.pid, target.element);
    if let Err(failure) = same_window_ownership(host_window_id, request.window_id) {
        return failure.into_result();
    }
    let Some(recovery) = recovery else {
        return unavailable_result();
    };
    if let Some(window_id) = host_window_id.or(request.window_id) {
        host.burst_invalidate(request.pid);
        if let Err(failure) =
            arm_context_menu(recovery, request.pid, window_id, request.owner.clone())
        {
            return failure.into_result();
        }
    }
    match host.perform_action(request.pid, target.element, &resolved) {
        Ok(()) => finish_after_action(requested, &resolved, request.pid, host, recovery, control),
        Err(error) => {
            stop_context_menu(recovery);
            if is_show_menu_action(requested, &resolved) {
                menu_not_observed_result()
            } else {
                failure_result(&error.to_string())
            }
        }
    }
}

fn finish_after_action(
    requested: Option<&str>,
    resolved: &str,
    pid: i32,
    host: &dyn SecondaryActionHost,
    recovery: &dyn ContextMenuRecovery,
    control: &SecondaryActionControl<'_>,
) -> OkResult {
    if !should_verify_menu_result(requested, resolved) {
        return ok_result();
    }
    match wait_for_open_menu(pid, host, recovery, control) {
        MenuWait::Observed => {
            stop_context_menu(recovery);
            ok_result()
        }
        MenuWait::NotObserved => {
            stop_context_menu(recovery);
            menu_not_observed_result()
        }
        MenuWait::Stopped(reason) => {
            stop_context_menu(recovery);
            stop_failure(reason)
        }
        MenuWait::MaintenanceFailed(failure) => {
            stop_context_menu(recovery);
            failure.into_result()
        }
        MenuWait::ObservationUnavailable => {
            stop_context_menu(recovery);
            failure_result(ERROR_MENU_OBSERVATION_UNAVAILABLE)
        }
    }
}

enum MenuWait {
    Observed,
    NotObserved,
    ObservationUnavailable,
    Stopped(StopReason),
    MaintenanceFailed(ToolFailure),
}

fn wait_for_open_menu(
    pid: i32,
    host: &dyn SecondaryActionHost,
    recovery: &dyn ContextMenuRecovery,
    control: &SecondaryActionControl<'_>,
) -> MenuWait {
    for _ in 0..MENU_VERIFY_ATTEMPTS {
        if let Some(reason) = poll_stop(control.cancel, control.clock, control.deadline) {
            return MenuWait::Stopped(reason);
        }
        for _ in 0..MAINTENANCE_TICKS_PER_POLL {
            host.sleep(MAINTAIN_INTERVAL);
            if let Err(failure) = recovery.maintain(control.clock.now()) {
                return MenuWait::MaintenanceFailed(failure);
            }
        }
        match host.observe_open_menu(pid) {
            None => return MenuWait::ObservationUnavailable,
            Some(true) => return MenuWait::Observed,
            Some(false) => {}
        }
        if recovery.pending_token().is_some() {
            return MenuWait::Observed;
        }
    }
    MenuWait::NotObserved
}

fn is_show_menu_action(requested: Option<&str>, resolved: &str) -> bool {
    requested == Some(DEFAULT_ACTION) || resolved == DEFAULT_ACTION
}

fn menu_not_observed_result() -> OkResult {
    let mut result = unverifiable();
    result.message = Some(MESSAGE_MENU_NOT_OBSERVED.to_owned());
    result
}

fn ok_result() -> OkResult {
    empty_result(true)
}

fn failure_result(error: &str) -> OkResult {
    let mut result = empty_result(false);
    result.error = Some(error.to_owned());
    result
}

fn unavailable_result() -> OkResult {
    ToolFailure::preflight(PlatformError::Unavailable.to_string()).into_result()
}

fn stop_result(control: &SecondaryActionControl<'_>) -> Option<OkResult> {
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

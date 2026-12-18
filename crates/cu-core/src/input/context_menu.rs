// SPDX-License-Identifier: LicenseRef-Proprietary

//! The context-menu recovery seam (RE4 RT42, completed by RT46).
//!
//! `secondary_action` enforces the native-sheet guard and same-window
//! ownership, then arms the recovery seam before delivering a context-menu
//! action. RT42 defines the seam, its guards and the method signatures; RT46
//! implements the state machine behind the trait.

use std::time::Duration;

use crate::error::{ObservedErrorCode, ToolFailure};

/// The exact `error_code` for a target blocked by an attached child sheet.
pub const ERROR_CODE_NATIVE_SHEET_GUARD: &str = "native_sheet_guard";

/// The exact refusal text for a target blocked by an attached child sheet.
pub const MESSAGE_NATIVE_SHEET_BLOCKED: &str = "target is blocked by an attached child sheet; dismiss the innermost sheet first and observe again. No action was delivered";

/// The exact refusal text for a target owned by another window.
pub const ERROR_OTHER_WINDOW: &str =
    "AXShowMenu target belongs to another window \u{2014} re-observe that window";

/// Name the session and request that own one recovery arm (RT46 dedupe).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContextMenuOwner {
    /// The owning session id, when present.
    pub session: Option<String>,
    /// The owning request id, when present.
    pub request: Option<String>,
}

/// The recovery seam that `perform_secondary_action` arms before delivering
/// an action aimed at a captured context menu.
///
/// RT46 implements the state machine and the macOS tap behind this trait; the
/// RT42 tests mock it with `mockall`.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait ContextMenuRecovery {
    /// Arm recovery for `pid`'s window `window_id` under `owner`.
    ///
    /// # Errors
    ///
    /// Return the typed [`ToolFailure`] when the arm cannot be recorded.
    fn arm(&self, pid: i32, window_id: u32, owner: ContextMenuOwner) -> Result<(), ToolFailure>;

    /// Start the armed recovery.
    ///
    /// # Errors
    ///
    /// Return the typed [`ToolFailure`] when the recovery cannot start.
    fn start(&self) -> Result<(), ToolFailure>;

    /// Run one maintenance tick at `now`.
    ///
    /// # Errors
    ///
    /// Return the typed [`ToolFailure`] when the tick aborts the recovery.
    fn maintain(&self, now: Duration) -> Result<(), ToolFailure>;

    /// Stop the recovery; idempotent.
    ///
    /// # Errors
    ///
    /// Return the typed [`ToolFailure`] when teardown reports a failure.
    fn stop(&self) -> Result<(), ToolFailure>;
}

/// Refuse a context-menu target that is blocked by an attached child sheet.
///
/// # Errors
///
/// Return [`ObservedErrorCode::NativeSheetGuard`] with the exact refused text
/// when `blocked` is true.
pub fn native_sheet_guard(blocked: bool) -> Result<(), ToolFailure> {
    if blocked {
        return Err(ToolFailure::observed(
            ObservedErrorCode::NativeSheetGuard,
            MESSAGE_NATIVE_SHEET_BLOCKED,
        ));
    }
    Ok(())
}

/// Refuse a target element whose host window differs from the observed window.
///
/// An absent host window or an absent expected window has no owner mismatch.
///
/// # Errors
///
/// Return [`ERROR_OTHER_WINDOW`] when both ids are present and differ.
pub fn same_window_ownership(
    host_window_id: Option<u32>,
    expected_window_id: Option<u32>,
) -> Result<(), ToolFailure> {
    match (host_window_id, expected_window_id) {
        (Some(host), Some(expected)) if host != expected => {
            Err(ToolFailure::preflight(ERROR_OTHER_WINDOW))
        }
        _ => Ok(()),
    }
}

/// Arm and start one context-menu recovery.
///
/// # Errors
///
/// Return the arm or start failure unchanged.
pub fn arm_context_menu(
    recovery: &(impl ContextMenuRecovery + ?Sized),
    pid: i32,
    window_id: u32,
    owner: ContextMenuOwner,
) -> Result<(), ToolFailure> {
    recovery.arm(pid, window_id, owner)?;
    recovery.start()
}

/// Stop one context-menu recovery on a cleanup path, ignoring its error.
pub fn stop_context_menu(recovery: &(impl ContextMenuRecovery + ?Sized)) {
    let _ = recovery.stop();
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The context-menu recovery seam (RE4 RT42, completed by RT46).
//!
//! `secondary_action` enforces the native-sheet guard and same-window
//! ownership, then arms the recovery seam before delivering a context-menu
//! action. RT42 defines the seam, its guards and the method signatures; RT46
//! implements the state machine behind the trait.

use std::fmt;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use crate::clock::Clock;
use crate::error::{ObservedErrorCode, ToolFailure};

/// The construction deadline margin in monotonic uptime (2.5 s).
pub const RECOVERY_DEADLINE: Duration = Duration::from_millis(2500);

/// The maintenance tick interval (20 ms).
pub const MAINTAIN_INTERVAL: Duration = Duration::from_millis(20);

/// The cursor movement threshold in points that aborts recovery (1.0 pt).
pub const CURSOR_MOVEMENT_THRESHOLD: f64 = 1.0;

/// The generic refusal text logged for every failed initial gate.
pub const MESSAGE_MISSING_INITIAL_IDENTITY: &str = "menu-recovery missing initial identity/focus";

/// The refusal text when another recovery is already started.
pub const MESSAGE_RECOVERY_ACTIVE: &str = "menu-recovery already active";

/// The refusal text when a maintenance tick reaches the 2.5 s deadline.
pub const MESSAGE_DEADLINE_EXCEEDED: &str = "menu-recovery deadline exceeded";

/// The refusal text when the identity or user guard changes.
pub const MESSAGE_GUARD_CHANGED: &str = "menu-recovery restore guard changed";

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

    /// Return the accepted annotated-session window token, when present.
    fn pending_token(&self) -> Option<u32> {
        None
    }
}

/// Hold a screen cursor position in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CursorPoint {
    /// Horizontal coordinate.
    pub x: f64,
    /// Vertical coordinate.
    pub y: f64,
}

/// Hold one live process identity and its launch date bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessIdentity {
    /// The process id.
    pub pid: i32,
    /// The launch date seconds as bit pattern.
    pub launch_date: u64,
}

/// The platform observations and actions of one context-menu recovery.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait ContextMenuHost {
    /// Return whether the SkyLight key-focus SPI is available.
    fn spi_available(&self) -> bool;

    /// Return the target process identity when it is alive.
    fn running_identity(&self, pid: i32) -> Option<ProcessIdentity>;

    /// Return the frontmost process identity when present.
    fn frontmost_identity(&self) -> Option<ProcessIdentity>;

    /// Return the focused window id of `pid`, when resolvable.
    fn focused_window_id(&self, pid: i32) -> Option<u32>;

    /// Return the current cursor position, when readable.
    fn cursor_position(&self) -> Option<CursorPoint>;

    /// Return true when any physical mouse button is held.
    fn any_mouse_button_down(&self) -> bool;

    /// Return the owner pid of `window_id`, when present.
    fn window_owner(&self, window_id: u32) -> Option<i32>;

    /// Return the on-screen window ids front to back.
    fn on_screen_order(&self) -> Vec<u32>;

    /// Return the three HID mouse-down counters.
    fn click_counters(&self) -> [u32; 3];
}

/// The listen-only annotated-session tap seam.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait TapSource {
    /// Install the tap for `pid`.
    ///
    /// # Errors
    ///
    /// Return the typed [`ToolFailure`] when the tap cannot be installed.
    fn install(&self, pid: i32) -> Result<(), ToolFailure>;

    /// Remove the tap; idempotent.
    fn uninstall(&self);

    /// Return the accepted annotated-session window token, when present.
    fn accepted_token(&self) -> Option<u32>;
}

/// Return the initial-order failure message with both indexes.
#[must_use]
pub fn initial_order_message(target_index: i64, front_index: i64) -> String {
    format!("menu-recovery initial order target={target_index} front={front_index}")
}

/// Return true when the cursor moved at least 1.0 pt.
#[must_use]
pub fn cursor_moved(from: CursorPoint, to: CursorPoint) -> bool {
    (to.x - from.x).hypot(to.y - from.y) >= CURSOR_MOVEMENT_THRESHOLD
}

#[derive(Debug, Clone)]
struct Armed {
    pid: i32,
    window_id: u32,
    deadline: Duration,
    target: ProcessIdentity,
    front: ProcessIdentity,
    cursor: CursorPoint,
    clicks: [u32; 3],
    owner: ContextMenuOwner,
}

enum Phase {
    Idle,
    Armed(Armed),
    Started(Armed),
    Stopped,
}

struct State {
    phase: Phase,
}

/// The context-menu recovery state machine behind the RT42 seam.
pub struct ContextMenuStateMachine<C, H, T> {
    clock: C,
    host: H,
    tap: T,
    state: Mutex<State>,
}

impl<C, H, T> fmt::Debug for ContextMenuStateMachine<C, H, T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ContextMenuStateMachine")
            .finish_non_exhaustive()
    }
}

impl<C, H, T> ContextMenuStateMachine<C, H, T> {
    /// Build a machine over the injected clock, host and tap source.
    #[must_use]
    pub fn new(clock: C, host: H, tap: T) -> Self {
        Self {
            clock,
            host,
            tap,
            state: Mutex::new(State { phase: Phase::Idle }),
        }
    }

    #[expect(clippy::expect_used, reason = "a poisoned lock is a bug")]
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("a poisoned lock is a bug")
    }
}

impl<C: Clock, H: ContextMenuHost, T> ContextMenuStateMachine<C, H, T> {
    fn build_snapshot(
        &self,
        pid: i32,
        window_id: u32,
        owner: ContextMenuOwner,
    ) -> Result<Armed, ToolFailure> {
        let deadline = self.clock.now() + RECOVERY_DEADLINE;
        let (target, front, front_window_id) = self.initial_identities(pid)?;
        let cursor = self.initial_cursor_and_owner(pid, window_id)?;
        self.check_initial_order(window_id, front_window_id)?;
        let clicks = self.host.click_counters();
        Ok(Armed {
            pid,
            window_id,
            deadline,
            target,
            front,
            cursor,
            clicks,
            owner,
        })
    }

    fn initial_identities(
        &self,
        pid: i32,
    ) -> Result<(ProcessIdentity, ProcessIdentity, u32), ToolFailure> {
        if !self.host.spi_available() {
            return Err(missing_initial_identity());
        }
        let target = self
            .host
            .running_identity(pid)
            .ok_or_else(missing_initial_identity)?;
        let front = self
            .host
            .frontmost_identity()
            .ok_or_else(missing_initial_identity)?;
        if front.pid == pid {
            return Err(missing_initial_identity());
        }
        let front_window_id = self
            .host
            .focused_window_id(front.pid)
            .ok_or_else(missing_initial_identity)?;
        if front_window_id == 0 {
            return Err(missing_initial_identity());
        }
        Ok((target, front, front_window_id))
    }

    fn initial_cursor_and_owner(
        &self,
        pid: i32,
        window_id: u32,
    ) -> Result<CursorPoint, ToolFailure> {
        let cursor = self
            .host
            .cursor_position()
            .ok_or_else(missing_initial_identity)?;
        if self.host.any_mouse_button_down() {
            return Err(missing_initial_identity());
        }
        if self.host.window_owner(window_id) != Some(pid) {
            return Err(missing_initial_identity());
        }
        Ok(cursor)
    }

    fn check_initial_order(&self, window_id: u32, front_window_id: u32) -> Result<(), ToolFailure> {
        let order = self.host.on_screen_order();
        let target_index = order_index(&order, window_id);
        let front_index = order_index(&order, front_window_id);
        if front_window_id == window_id || target_index < 0 || front_index < 0 {
            return Err(ToolFailure::preflight(initial_order_message(
                target_index,
                front_index,
            )));
        }
        Ok(())
    }

    fn guard_holds(&self, armed: &Armed) -> bool {
        if self.host.running_identity(armed.pid) != Some(armed.target) {
            return false;
        }
        if self.host.window_owner(armed.window_id) != Some(armed.pid) {
            return false;
        }
        if self.host.frontmost_identity() != Some(armed.front) {
            return false;
        }
        let Some(cursor) = self.host.cursor_position() else {
            return false;
        };
        if cursor_moved(cursor, armed.cursor) {
            return false;
        }
        if self.host.any_mouse_button_down() {
            return false;
        }
        self.host.click_counters() == armed.clicks
    }
}

impl<C: Clock, H: ContextMenuHost, T: TapSource> ContextMenuRecovery
    for ContextMenuStateMachine<C, H, T>
{
    fn arm(&self, pid: i32, window_id: u32, owner: ContextMenuOwner) -> Result<(), ToolFailure> {
        {
            let state = self.state();
            let active_owner = match &state.phase {
                Phase::Started(armed) | Phase::Armed(armed) => Some(&armed.owner),
                Phase::Idle | Phase::Stopped => None,
            };
            if let Some(active_owner) = active_owner {
                if *active_owner == owner {
                    return Ok(());
                }
                return Err(ToolFailure::preflight(MESSAGE_RECOVERY_ACTIVE));
            }
        }
        let armed = self.build_snapshot(pid, window_id, owner)?;
        let mut state = self.state();
        state.phase = Phase::Armed(armed);
        Ok(())
    }

    fn start(&self) -> Result<(), ToolFailure> {
        let armed = {
            let state = self.state();
            match &state.phase {
                Phase::Started(_) => return Ok(()),
                Phase::Armed(armed) => armed.clone(),
                Phase::Idle | Phase::Stopped => {
                    return Err(missing_initial_identity());
                }
            }
        };
        if let Err(failure) = self.tap.install(armed.pid) {
            let mut state = self.state();
            state.phase = Phase::Stopped;
            return Err(failure);
        }
        let mut state = self.state();
        state.phase = Phase::Started(armed);
        Ok(())
    }

    fn maintain(&self, now: Duration) -> Result<(), ToolFailure> {
        let armed = {
            let state = self.state();
            match &state.phase {
                Phase::Started(armed) => armed.clone(),
                Phase::Idle | Phase::Armed(_) | Phase::Stopped => return Ok(()),
            }
        };
        if now >= armed.deadline {
            return self.abort(MESSAGE_DEADLINE_EXCEEDED);
        }
        if !self.guard_holds(&armed) {
            return self.abort(MESSAGE_GUARD_CHANGED);
        }
        Ok(())
    }

    fn stop(&self) -> Result<(), ToolFailure> {
        let was_started = {
            let mut state = self.state();
            let previous = std::mem::replace(&mut state.phase, Phase::Stopped);
            match previous {
                Phase::Started(_) => true,
                Phase::Idle | Phase::Armed(_) => false,
                Phase::Stopped => return Ok(()),
            }
        };
        if was_started {
            self.tap.uninstall();
        }
        Ok(())
    }

    fn pending_token(&self) -> Option<u32> {
        let active = {
            let state = self.state();
            matches!(&state.phase, Phase::Started(_))
        };
        if active {
            self.tap.accepted_token()
        } else {
            None
        }
    }
}

impl<C, H, T: TapSource> ContextMenuStateMachine<C, H, T> {
    fn abort(&self, message: &str) -> Result<(), ToolFailure> {
        {
            let mut state = self.state();
            state.phase = Phase::Stopped;
        }
        self.tap.uninstall();
        Err(ToolFailure::preflight(message))
    }
}

fn missing_initial_identity() -> ToolFailure {
    ToolFailure::preflight(MESSAGE_MISSING_INITIAL_IDENTITY)
}

fn order_index(order: &[u32], window_id: u32) -> i64 {
    order
        .iter()
        .position(|id| *id == window_id)
        .map_or(-1, |index| index as i64)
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

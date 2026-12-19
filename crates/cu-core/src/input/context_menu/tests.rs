// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the context-menu recovery seam and its guard helpers
//! (RE4 RT42).

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;

use mockall::predicate::eq;

use crate::clock::MockClock;
use crate::error::{ObservedErrorCode, ToolFailure};

use super::{
    CURSOR_MOVEMENT_THRESHOLD, ContextMenuOwner, ContextMenuRecovery, ContextMenuStateMachine,
    CursorPoint, ERROR_CODE_NATIVE_SHEET_GUARD, ERROR_OTHER_WINDOW, MAINTAIN_INTERVAL,
    MESSAGE_DEADLINE_EXCEEDED, MESSAGE_GUARD_CHANGED, MESSAGE_MISSING_INITIAL_IDENTITY,
    MESSAGE_NATIVE_SHEET_BLOCKED, MESSAGE_RECOVERY_ACTIVE, MockContextMenuHost,
    MockContextMenuRecovery, MockTapSource, ProcessIdentity, RECOVERY_DEADLINE, arm_context_menu,
    cursor_moved, initial_order_message, native_sheet_guard, same_window_ownership,
    stop_context_menu,
};

#[test]
fn test_context_menu_constants_match_recovered_values() {
    // Arrange / Act
    let code = ERROR_CODE_NATIVE_SHEET_GUARD;
    let message = MESSAGE_NATIVE_SHEET_BLOCKED;
    let other = ERROR_OTHER_WINDOW;
    let owner = ContextMenuOwner::default();

    // Assert
    assert_eq!(code, "native_sheet_guard");
    assert_eq!(code.len(), 18);
    assert_eq!(
        message,
        "target is blocked by an attached child sheet; dismiss the innermost sheet first and observe again. No action was delivered"
    );
    assert_eq!(message.len(), 122);
    assert_eq!(
        other,
        "AXShowMenu target belongs to another window \u{2014} re-observe that window"
    );
    assert_eq!(other.len(), 70);
    assert_eq!(owner.session, None);
    assert_eq!(owner.request, None);
}

#[test]
fn test_context_menu_native_sheet_guard_refuses_only_when_blocked() {
    // Arrange / Act
    let clear = native_sheet_guard(false);
    let blocked = native_sheet_guard(true);

    // Assert
    assert_eq!(clear, Ok(()));
    assert_eq!(
        blocked,
        Err(ToolFailure::observed(
            ObservedErrorCode::NativeSheetGuard,
            MESSAGE_NATIVE_SHEET_BLOCKED
        ))
    );
    assert_eq!(
        blocked.map_err(ToolFailure::into_result).err(),
        Some(
            ToolFailure::observed(
                ObservedErrorCode::NativeSheetGuard,
                MESSAGE_NATIVE_SHEET_BLOCKED
            )
            .into_result()
        )
    );
}

#[test]
fn test_context_menu_same_window_ownership_accepts_matching_and_absent_ids() {
    // Arrange / Act
    let both_absent = same_window_ownership(None, None);
    let matching = same_window_ownership(Some(9), Some(9));
    let host_only = same_window_ownership(Some(9), None);
    let expected_only = same_window_ownership(None, Some(9));

    // Assert
    assert_eq!(both_absent, Ok(()));
    assert_eq!(matching, Ok(()));
    assert_eq!(host_only, Ok(()));
    assert_eq!(expected_only, Ok(()));
}

#[test]
fn test_context_menu_same_window_ownership_refuses_a_foreign_window() {
    // Arrange / Act
    let mismatch = same_window_ownership(Some(7), Some(9));

    // Assert
    assert_eq!(mismatch, Err(ToolFailure::preflight(ERROR_OTHER_WINDOW)));
}

#[test]
fn test_context_menu_arm_context_menu_arms_then_starts() {
    // Arrange
    let owner = ContextMenuOwner {
        session: Some("session-1".to_owned()),
        request: Some("request-1".to_owned()),
    };
    let mut recovery = MockContextMenuRecovery::new();
    recovery
        .expect_arm()
        .with(
            mockall::predicate::eq(42),
            mockall::predicate::eq(9),
            mockall::predicate::eq(owner.clone()),
        )
        .times(1)
        .returning(|_, _, _| Ok(()));
    recovery.expect_start().times(1).returning(|| Ok(()));

    // Act
    let result = arm_context_menu(&recovery, 42, 9, owner);

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn test_context_menu_arm_context_menu_propagates_arm_failure() {
    // Arrange
    let mut recovery = MockContextMenuRecovery::new();
    recovery
        .expect_arm()
        .times(1)
        .returning(|_, _, _| Err(ToolFailure::preflight("arm refused")));
    recovery.expect_start().times(0);

    // Act
    let result = arm_context_menu(&recovery, 42, 9, ContextMenuOwner::default());

    // Assert
    assert_eq!(result, Err(ToolFailure::preflight("arm refused")));
}

#[test]
fn test_context_menu_arm_context_menu_propagates_start_failure() {
    // Arrange
    let mut recovery = MockContextMenuRecovery::new();
    recovery.expect_arm().times(1).returning(|_, _, _| Ok(()));
    recovery
        .expect_start()
        .times(1)
        .returning(|| Err(ToolFailure::preflight("start refused")));

    // Act
    let result = arm_context_menu(&recovery, 42, 9, ContextMenuOwner::default());

    // Assert
    assert_eq!(result, Err(ToolFailure::preflight("start refused")));
}

#[test]
fn test_context_menu_stop_context_menu_stops_once_and_ignores_errors() {
    // Arrange
    let mut ok = MockContextMenuRecovery::new();
    ok.expect_stop().times(1).returning(|| Ok(()));
    let mut failed = MockContextMenuRecovery::new();
    failed
        .expect_stop()
        .times(1)
        .returning(|| Err(ToolFailure::preflight("stop refused")));

    // Act
    stop_context_menu(&ok);
    stop_context_menu(&failed);

    // Assert: both calls completed and the tail is the maintain seam.
    let mut tick = MockContextMenuRecovery::new();
    tick.expect_maintain()
        .with(mockall::predicate::eq(Duration::from_millis(20)))
        .times(1)
        .returning(|_| Ok(()));
    assert_eq!(tick.maintain(Duration::from_millis(20)), Ok(()));
}

const PID: i32 = 4242;
const FRONT_PID: i32 = 5151;
const OTHER_PID: i32 = 6262;
const WINDOW_ID: u32 = 9;
const FRONT_WINDOW_ID: u32 = 12;
const CLICKS: [u32; 3] = [1, 2, 3];
const START_MS: u64 = 1000;

type Machine = ContextMenuStateMachine<MockClock, MockContextMenuHost, MockTapSource>;

fn target_identity() -> ProcessIdentity {
    ProcessIdentity {
        pid: PID,
        launch_date: 100,
    }
}

fn front_identity() -> ProcessIdentity {
    ProcessIdentity {
        pid: FRONT_PID,
        launch_date: 200,
    }
}

fn cursor_point() -> CursorPoint {
    CursorPoint { x: 10.0, y: 20.0 }
}

fn arm_clock() -> MockClock {
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(START_MS));
    clock
}

fn silent_clock() -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    clock
}

fn expect_arm_only_gates(host: &mut MockContextMenuHost) {
    host.expect_spi_available().times(1).return_const(true);
    host.expect_focused_window_id()
        .with(eq(FRONT_PID))
        .times(1)
        .return_const(Some(FRONT_WINDOW_ID));
    host.expect_on_screen_order()
        .times(1)
        .return_const(vec![FRONT_WINDOW_ID, WINDOW_ID]);
}

fn expect_unchanged_guard_calls(host: &mut MockContextMenuHost, calls: usize) {
    host.expect_running_identity()
        .with(eq(PID))
        .times(calls)
        .return_const(Some(target_identity()));
    host.expect_frontmost_identity()
        .times(calls)
        .return_const(Some(front_identity()));
    host.expect_cursor_position()
        .times(calls)
        .return_const(Some(cursor_point()));
    host.expect_any_mouse_button_down()
        .times(calls)
        .return_const(false);
    host.expect_window_owner()
        .with(eq(WINDOW_ID))
        .times(calls)
        .return_const(Some(PID));
    host.expect_click_counters()
        .times(calls)
        .return_const(CLICKS);
}

fn expect_arm_guard_once(host: &mut MockContextMenuHost) {
    host.expect_running_identity()
        .with(eq(PID))
        .times(1)
        .return_const(Some(target_identity()));
    host.expect_frontmost_identity()
        .times(1)
        .return_const(Some(front_identity()));
    host.expect_cursor_position()
        .times(1)
        .return_const(Some(cursor_point()));
    host.expect_any_mouse_button_down()
        .times(1)
        .return_const(false);
    host.expect_window_owner()
        .with(eq(WINDOW_ID))
        .times(1)
        .return_const(Some(PID));
    host.expect_click_counters().times(1).return_const(CLICKS);
}

fn expect_tap_install() -> MockTapSource {
    let mut tap = MockTapSource::new();
    tap.expect_install()
        .with(eq(PID))
        .times(1)
        .returning(|_| Ok(()));
    tap
}

fn tap_install_and_uninstall() -> MockTapSource {
    let mut tap = expect_tap_install();
    tap.expect_uninstall().times(1).return_const(());
    tap
}

fn started_machine(host: MockContextMenuHost, tap: MockTapSource) -> Machine {
    let machine = ContextMenuStateMachine::new(arm_clock(), host, tap);
    assert_eq!(
        machine.arm(PID, WINDOW_ID, ContextMenuOwner::default()),
        Ok(())
    );
    assert_eq!(machine.start(), Ok(()));
    machine
}

#[test]
fn test_context_menu_state_machine_constants_match_contract() {
    // Act / Assert
    assert_eq!(RECOVERY_DEADLINE, Duration::from_millis(2500));
    assert_eq!(MAINTAIN_INTERVAL, Duration::from_millis(20));
    assert_eq!(CURSOR_MOVEMENT_THRESHOLD, 1.0);
    assert_eq!(
        MESSAGE_MISSING_INITIAL_IDENTITY,
        "menu-recovery missing initial identity/focus"
    );
    assert_eq!(
        initial_order_message(2, -1),
        "menu-recovery initial order target=2 front=-1"
    );
    assert_eq!(MESSAGE_DEADLINE_EXCEEDED, "menu-recovery deadline exceeded");
    assert_eq!(MESSAGE_GUARD_CHANGED, "menu-recovery restore guard changed");
    assert_eq!(MESSAGE_RECOVERY_ACTIVE, "menu-recovery already active");
}

#[test]
fn test_context_menu_cursor_moved_threshold_is_one_point() {
    // Arrange
    let origin = cursor_point();

    // Act / Assert
    assert!(!cursor_moved(origin, origin));
    assert!(!cursor_moved(origin, CursorPoint { x: 10.99, y: 20.0 }));
    assert!(cursor_moved(origin, CursorPoint { x: 11.0, y: 20.0 }));
    assert!(cursor_moved(origin, CursorPoint { x: 10.0, y: 19.0 }));
    assert!(cursor_moved(origin, CursorPoint { x: 10.6, y: 20.8 }));
}

#[test]
fn test_context_menu_arm_requires_spi() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    host.expect_spi_available().times(1).return_const(false);
    let machine = Machine::new(arm_clock(), host, MockTapSource::new());

    // Act
    let result = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(MESSAGE_MISSING_INITIAL_IDENTITY))
    );
}

#[test]
fn test_context_menu_arm_rejects_missing_target_identity() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    host.expect_spi_available().times(1).return_const(true);
    host.expect_running_identity()
        .with(eq(PID))
        .times(1)
        .return_const(None);
    let machine = Machine::new(arm_clock(), host, MockTapSource::new());

    // Act
    let result = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(MESSAGE_MISSING_INITIAL_IDENTITY))
    );
}

#[test]
fn test_context_menu_arm_rejects_missing_frontmost_identity() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    host.expect_spi_available().times(1).return_const(true);
    host.expect_running_identity()
        .with(eq(PID))
        .times(1)
        .return_const(Some(target_identity()));
    host.expect_frontmost_identity().times(1).return_const(None);
    let machine = Machine::new(arm_clock(), host, MockTapSource::new());

    // Act
    let result = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(MESSAGE_MISSING_INITIAL_IDENTITY))
    );
}

#[test]
fn test_context_menu_arm_rejects_same_front_pid() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    host.expect_spi_available().times(1).return_const(true);
    host.expect_running_identity()
        .with(eq(PID))
        .times(1)
        .return_const(Some(target_identity()));
    host.expect_frontmost_identity()
        .times(1)
        .return_const(Some(target_identity()));
    let machine = Machine::new(arm_clock(), host, MockTapSource::new());

    // Act
    let result = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(MESSAGE_MISSING_INITIAL_IDENTITY))
    );
}

#[test]
fn test_context_menu_arm_rejects_missing_front_window() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    host.expect_spi_available().times(1).return_const(true);
    host.expect_running_identity()
        .with(eq(PID))
        .times(1)
        .return_const(Some(target_identity()));
    host.expect_frontmost_identity()
        .times(1)
        .return_const(Some(front_identity()));
    host.expect_focused_window_id()
        .with(eq(FRONT_PID))
        .times(1)
        .return_const(None);
    let machine = Machine::new(arm_clock(), host, MockTapSource::new());

    // Act
    let result = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(MESSAGE_MISSING_INITIAL_IDENTITY))
    );
}

#[test]
fn test_context_menu_arm_rejects_zero_front_window() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    host.expect_spi_available().times(1).return_const(true);
    host.expect_running_identity()
        .with(eq(PID))
        .times(1)
        .return_const(Some(target_identity()));
    host.expect_frontmost_identity()
        .times(1)
        .return_const(Some(front_identity()));
    host.expect_focused_window_id()
        .with(eq(FRONT_PID))
        .times(1)
        .return_const(Some(0));
    let machine = Machine::new(arm_clock(), host, MockTapSource::new());

    // Act
    let result = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(MESSAGE_MISSING_INITIAL_IDENTITY))
    );
}

#[test]
fn test_context_menu_arm_rejects_unreadable_cursor() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    host.expect_spi_available().times(1).return_const(true);
    host.expect_running_identity()
        .with(eq(PID))
        .times(1)
        .return_const(Some(target_identity()));
    host.expect_frontmost_identity()
        .times(1)
        .return_const(Some(front_identity()));
    host.expect_focused_window_id()
        .with(eq(FRONT_PID))
        .times(1)
        .return_const(Some(FRONT_WINDOW_ID));
    host.expect_cursor_position().times(1).return_const(None);
    let machine = Machine::new(arm_clock(), host, MockTapSource::new());

    // Act
    let result = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(MESSAGE_MISSING_INITIAL_IDENTITY))
    );
}

#[test]
fn test_context_menu_arm_rejects_held_button() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    host.expect_spi_available().times(1).return_const(true);
    host.expect_running_identity()
        .with(eq(PID))
        .times(1)
        .return_const(Some(target_identity()));
    host.expect_frontmost_identity()
        .times(1)
        .return_const(Some(front_identity()));
    host.expect_focused_window_id()
        .with(eq(FRONT_PID))
        .times(1)
        .return_const(Some(FRONT_WINDOW_ID));
    host.expect_cursor_position()
        .times(1)
        .return_const(Some(cursor_point()));
    host.expect_any_mouse_button_down()
        .times(1)
        .return_const(true);
    let machine = Machine::new(arm_clock(), host, MockTapSource::new());

    // Act
    let result = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(MESSAGE_MISSING_INITIAL_IDENTITY))
    );
}

#[test]
fn test_context_menu_arm_rejects_foreign_window_owner() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    host.expect_spi_available().times(1).return_const(true);
    host.expect_running_identity()
        .with(eq(PID))
        .times(1)
        .return_const(Some(target_identity()));
    host.expect_frontmost_identity()
        .times(1)
        .return_const(Some(front_identity()));
    host.expect_focused_window_id()
        .with(eq(FRONT_PID))
        .times(1)
        .return_const(Some(FRONT_WINDOW_ID));
    host.expect_cursor_position()
        .times(1)
        .return_const(Some(cursor_point()));
    host.expect_any_mouse_button_down()
        .times(1)
        .return_const(false);
    host.expect_window_owner()
        .with(eq(WINDOW_ID))
        .times(1)
        .return_const(Some(OTHER_PID));
    let machine = Machine::new(arm_clock(), host, MockTapSource::new());

    // Act
    let result = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(MESSAGE_MISSING_INITIAL_IDENTITY))
    );
}

#[test]
fn test_context_menu_arm_rejects_equal_front_window() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    host.expect_spi_available().times(1).return_const(true);
    host.expect_running_identity()
        .with(eq(PID))
        .times(1)
        .return_const(Some(target_identity()));
    host.expect_frontmost_identity()
        .times(1)
        .return_const(Some(front_identity()));
    host.expect_focused_window_id()
        .with(eq(FRONT_PID))
        .times(1)
        .return_const(Some(WINDOW_ID));
    host.expect_cursor_position()
        .times(1)
        .return_const(Some(cursor_point()));
    host.expect_any_mouse_button_down()
        .times(1)
        .return_const(false);
    host.expect_window_owner()
        .with(eq(WINDOW_ID))
        .times(1)
        .return_const(Some(PID));
    host.expect_on_screen_order()
        .times(1)
        .return_const(vec![WINDOW_ID]);
    let machine = Machine::new(arm_clock(), host, MockTapSource::new());

    // Act
    let result = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(
            "menu-recovery initial order target=0 front=0"
        ))
    );
}

#[test]
fn test_context_menu_arm_rejects_missing_target_in_order() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    host.expect_spi_available().times(1).return_const(true);
    host.expect_running_identity()
        .with(eq(PID))
        .times(1)
        .return_const(Some(target_identity()));
    host.expect_frontmost_identity()
        .times(1)
        .return_const(Some(front_identity()));
    host.expect_focused_window_id()
        .with(eq(FRONT_PID))
        .times(1)
        .return_const(Some(FRONT_WINDOW_ID));
    host.expect_cursor_position()
        .times(1)
        .return_const(Some(cursor_point()));
    host.expect_any_mouse_button_down()
        .times(1)
        .return_const(false);
    host.expect_window_owner()
        .with(eq(WINDOW_ID))
        .times(1)
        .return_const(Some(PID));
    host.expect_on_screen_order()
        .times(1)
        .return_const(vec![FRONT_WINDOW_ID]);
    let machine = Machine::new(arm_clock(), host, MockTapSource::new());

    // Act
    let result = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(
            "menu-recovery initial order target=-1 front=0"
        ))
    );
}

#[test]
fn test_context_menu_arm_rejects_missing_front_in_order() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    host.expect_spi_available().times(1).return_const(true);
    host.expect_running_identity()
        .with(eq(PID))
        .times(1)
        .return_const(Some(target_identity()));
    host.expect_frontmost_identity()
        .times(1)
        .return_const(Some(front_identity()));
    host.expect_focused_window_id()
        .with(eq(FRONT_PID))
        .times(1)
        .return_const(Some(FRONT_WINDOW_ID));
    host.expect_cursor_position()
        .times(1)
        .return_const(Some(cursor_point()));
    host.expect_any_mouse_button_down()
        .times(1)
        .return_const(false);
    host.expect_window_owner()
        .with(eq(WINDOW_ID))
        .times(1)
        .return_const(Some(PID));
    host.expect_on_screen_order()
        .times(1)
        .return_const(vec![WINDOW_ID]);
    let machine = Machine::new(arm_clock(), host, MockTapSource::new());

    // Act
    let result = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(
            "menu-recovery initial order target=0 front=-1"
        ))
    );
}

#[test]
fn test_context_menu_arm_accepts_valid_snapshot() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    expect_arm_guard_once(&mut host);
    let machine = Machine::new(arm_clock(), host, MockTapSource::new());

    // Act
    let result = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn test_context_menu_start_installs_tap_once_and_dedupes_same_owner_rearm() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    expect_arm_guard_once(&mut host);
    let mut tap = expect_tap_install();
    tap.expect_uninstall().times(0);
    let machine = Machine::new(arm_clock(), host, tap);

    // Act
    let armed = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());
    let first = machine.start();
    let second = machine.start();
    let rearm = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());

    // Assert
    assert_eq!(armed, Ok(()));
    assert_eq!(first, Ok(()));
    assert_eq!(second, Ok(()));
    assert_eq!(rearm, Ok(()));
}

#[test]
fn test_context_menu_arm_with_different_owner_refuses_while_active() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    expect_arm_guard_once(&mut host);
    let machine = Machine::new(arm_clock(), host, expect_tap_install());

    // Act
    let armed = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());
    let active = machine.start();
    let other = machine.arm(
        PID,
        WINDOW_ID,
        ContextMenuOwner {
            session: Some("other".to_owned()),
            request: None,
        },
    );

    // Assert
    assert_eq!(armed, Ok(()));
    assert_eq!(active, Ok(()));
    assert_eq!(other, Err(ToolFailure::preflight(MESSAGE_RECOVERY_ACTIVE)));
}

#[test]
fn test_context_menu_start_before_arm_refuses() {
    // Arrange
    let machine = Machine::new(silent_clock(), MockContextMenuHost::new(), {
        let mut tap = MockTapSource::new();
        tap.expect_install().times(0);
        tap
    });

    // Act
    let result = machine.start();

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(MESSAGE_MISSING_INITIAL_IDENTITY))
    );
}

#[test]
fn test_context_menu_start_after_stop_refuses() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    expect_arm_guard_once(&mut host);
    let mut tap = MockTapSource::new();
    tap.expect_install().times(0);
    tap.expect_uninstall().times(0);
    let machine = Machine::new(arm_clock(), host, tap);

    // Act
    let armed = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());
    let stopped = machine.stop();
    let started = machine.start();

    // Assert
    assert_eq!(armed, Ok(()));
    assert_eq!(stopped, Ok(()));
    assert_eq!(
        started,
        Err(ToolFailure::preflight(MESSAGE_MISSING_INITIAL_IDENTITY))
    );
}

#[test]
fn test_context_menu_start_tap_failure_stops_recovery() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    expect_arm_guard_once(&mut host);
    let mut tap = MockTapSource::new();
    tap.expect_install()
        .with(eq(PID))
        .times(1)
        .returning(|_| Err(ToolFailure::preflight("tap refused")));
    tap.expect_uninstall().times(0);
    let machine = Machine::new(arm_clock(), host, tap);

    // Act
    let armed = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());
    let first = machine.start();
    let second = machine.start();
    let stopped = machine.stop();

    // Assert
    assert_eq!(armed, Ok(()));
    assert_eq!(first, Err(ToolFailure::preflight("tap refused")));
    assert_eq!(
        second,
        Err(ToolFailure::preflight(MESSAGE_MISSING_INITIAL_IDENTITY))
    );
    assert_eq!(stopped, Ok(()));
}

#[test]
fn test_context_menu_stop_before_arm_is_idempotent() {
    // Arrange
    let mut tap = MockTapSource::new();
    tap.expect_install().times(0);
    tap.expect_uninstall().times(0);
    let machine = Machine::new(silent_clock(), MockContextMenuHost::new(), tap);

    // Act
    let first = machine.stop();
    let second = machine.stop();

    // Assert
    assert_eq!(first, Ok(()));
    assert_eq!(second, Ok(()));
}

#[test]
fn test_context_menu_stop_after_start_uninstalls_once() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    expect_arm_guard_once(&mut host);
    let machine = started_machine(host, tap_install_and_uninstall());

    // Act
    let first = machine.stop();
    let second = machine.stop();

    // Assert
    assert_eq!(first, Ok(()));
    assert_eq!(second, Ok(()));
}

#[test]
fn test_context_menu_maintain_idle_is_noop() {
    // Arrange
    let machine = Machine::new(silent_clock(), MockContextMenuHost::new(), {
        let mut tap = MockTapSource::new();
        tap.expect_install().times(0);
        tap
    });

    // Act
    let result = machine.maintain(Duration::from_millis(1500));

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn test_context_menu_maintain_armed_is_noop() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    expect_arm_guard_once(&mut host);
    let mut tap = MockTapSource::new();
    tap.expect_install().times(0);
    tap.expect_uninstall().times(0);
    let machine = Machine::new(arm_clock(), host, tap);

    // Act
    let armed = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());
    let tick = machine.maintain(Duration::from_millis(1500));

    // Assert
    assert_eq!(armed, Ok(()));
    assert_eq!(tick, Ok(()));
}

#[test]
fn test_context_menu_maintain_unchanged_stays_running() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    expect_unchanged_guard_calls(&mut host, 3);
    let mut tap = expect_tap_install();
    tap.expect_uninstall().times(0);
    let machine = started_machine(host, tap);

    // Act
    let first = machine.maintain(Duration::from_millis(1500));
    let second = machine.maintain(Duration::from_millis(2000));

    // Assert
    assert_eq!(first, Ok(()));
    assert_eq!(second, Ok(()));
}

#[test]
fn test_context_menu_maintain_deadline_boundary_aborts() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    expect_unchanged_guard_calls(&mut host, 2);
    let machine = started_machine(host, tap_install_and_uninstall());

    // Act
    let before = machine.maintain(Duration::from_millis(3499));
    let at = machine.maintain(Duration::from_millis(3500));
    let after = machine.maintain(Duration::from_millis(3600));

    // Assert
    assert_eq!(before, Ok(()));
    assert_eq!(at, Err(ToolFailure::preflight(MESSAGE_DEADLINE_EXCEEDED)));
    assert_eq!(after, Ok(()));
}

#[test]
fn test_context_menu_maintain_rejects_target_identity_change() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    let mut identities = VecDeque::from([
        target_identity(),
        ProcessIdentity {
            pid: PID,
            launch_date: 101,
        },
    ]);
    host.expect_running_identity()
        .with(eq(PID))
        .times(2)
        .returning(move |_| identities.pop_front());
    host.expect_frontmost_identity()
        .times(1)
        .return_const(Some(front_identity()));
    host.expect_cursor_position()
        .times(1)
        .return_const(Some(cursor_point()));
    host.expect_any_mouse_button_down()
        .times(1)
        .return_const(false);
    host.expect_window_owner()
        .with(eq(WINDOW_ID))
        .times(1)
        .return_const(Some(PID));
    host.expect_click_counters().times(1).return_const(CLICKS);
    let machine = started_machine(host, tap_install_and_uninstall());

    // Act
    let result = machine.maintain(Duration::from_millis(1500));

    // Assert
    assert_eq!(result, Err(ToolFailure::preflight(MESSAGE_GUARD_CHANGED)));
}

#[test]
fn test_context_menu_maintain_rejects_window_owner_change() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    host.expect_running_identity()
        .with(eq(PID))
        .times(2)
        .return_const(Some(target_identity()));
    let mut owners = VecDeque::from([PID, OTHER_PID]);
    host.expect_window_owner()
        .with(eq(WINDOW_ID))
        .times(2)
        .returning(move |_| owners.pop_front());
    host.expect_frontmost_identity()
        .times(1)
        .return_const(Some(front_identity()));
    host.expect_cursor_position()
        .times(1)
        .return_const(Some(cursor_point()));
    host.expect_any_mouse_button_down()
        .times(1)
        .return_const(false);
    host.expect_click_counters().times(1).return_const(CLICKS);
    let machine = started_machine(host, tap_install_and_uninstall());

    // Act
    let result = machine.maintain(Duration::from_millis(1500));

    // Assert
    assert_eq!(result, Err(ToolFailure::preflight(MESSAGE_GUARD_CHANGED)));
}

#[test]
fn test_context_menu_maintain_rejects_frontmost_change() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    host.expect_running_identity()
        .with(eq(PID))
        .times(2)
        .return_const(Some(target_identity()));
    host.expect_window_owner()
        .with(eq(WINDOW_ID))
        .times(2)
        .return_const(Some(PID));
    let mut fronts = VecDeque::from([
        front_identity(),
        ProcessIdentity {
            pid: FRONT_PID,
            launch_date: 201,
        },
    ]);
    host.expect_frontmost_identity()
        .times(2)
        .returning(move || fronts.pop_front());
    host.expect_cursor_position()
        .times(1)
        .return_const(Some(cursor_point()));
    host.expect_any_mouse_button_down()
        .times(1)
        .return_const(false);
    host.expect_click_counters().times(1).return_const(CLICKS);
    let machine = started_machine(host, tap_install_and_uninstall());

    // Act
    let result = machine.maintain(Duration::from_millis(1500));

    // Assert
    assert_eq!(result, Err(ToolFailure::preflight(MESSAGE_GUARD_CHANGED)));
}

#[test]
fn test_context_menu_maintain_rejects_unreadable_cursor() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    host.expect_running_identity()
        .with(eq(PID))
        .times(2)
        .return_const(Some(target_identity()));
    host.expect_window_owner()
        .with(eq(WINDOW_ID))
        .times(2)
        .return_const(Some(PID));
    host.expect_frontmost_identity()
        .times(2)
        .return_const(Some(front_identity()));
    let mut cursors = VecDeque::from([Some(cursor_point()), None]);
    host.expect_cursor_position()
        .times(2)
        .returning(move || cursors.pop_front().flatten());
    host.expect_any_mouse_button_down()
        .times(1)
        .return_const(false);
    host.expect_click_counters().times(1).return_const(CLICKS);
    let machine = started_machine(host, tap_install_and_uninstall());

    // Act
    let result = machine.maintain(Duration::from_millis(1500));

    // Assert
    assert_eq!(result, Err(ToolFailure::preflight(MESSAGE_GUARD_CHANGED)));
}

#[test]
fn test_context_menu_maintain_rejects_one_point_cursor_move() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    host.expect_running_identity()
        .with(eq(PID))
        .times(2)
        .return_const(Some(target_identity()));
    host.expect_window_owner()
        .with(eq(WINDOW_ID))
        .times(2)
        .return_const(Some(PID));
    host.expect_frontmost_identity()
        .times(2)
        .return_const(Some(front_identity()));
    let mut cursors = VecDeque::from([cursor_point(), CursorPoint { x: 11.0, y: 20.0 }]);
    host.expect_cursor_position()
        .times(2)
        .returning(move || cursors.pop_front());
    host.expect_any_mouse_button_down()
        .times(1)
        .return_const(false);
    host.expect_click_counters().times(1).return_const(CLICKS);
    let machine = started_machine(host, tap_install_and_uninstall());

    // Act
    let result = machine.maintain(Duration::from_millis(1500));

    // Assert
    assert_eq!(result, Err(ToolFailure::preflight(MESSAGE_GUARD_CHANGED)));
}

#[test]
fn test_context_menu_maintain_rejects_button_down() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    host.expect_running_identity()
        .with(eq(PID))
        .times(2)
        .return_const(Some(target_identity()));
    host.expect_window_owner()
        .with(eq(WINDOW_ID))
        .times(2)
        .return_const(Some(PID));
    host.expect_frontmost_identity()
        .times(2)
        .return_const(Some(front_identity()));
    host.expect_cursor_position()
        .times(2)
        .return_const(Some(cursor_point()));
    let mut buttons = VecDeque::from([false, true]);
    host.expect_any_mouse_button_down()
        .times(2)
        .returning(move || buttons.pop_front().unwrap_or(false));
    host.expect_click_counters().times(1).return_const(CLICKS);
    let machine = started_machine(host, tap_install_and_uninstall());

    // Act
    let result = machine.maintain(Duration::from_millis(1500));

    // Assert
    assert_eq!(result, Err(ToolFailure::preflight(MESSAGE_GUARD_CHANGED)));
}

#[test]
fn test_context_menu_maintain_rejects_click_counter_change() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    host.expect_running_identity()
        .with(eq(PID))
        .times(2)
        .return_const(Some(target_identity()));
    host.expect_window_owner()
        .with(eq(WINDOW_ID))
        .times(2)
        .return_const(Some(PID));
    host.expect_frontmost_identity()
        .times(2)
        .return_const(Some(front_identity()));
    host.expect_cursor_position()
        .times(2)
        .return_const(Some(cursor_point()));
    host.expect_any_mouse_button_down()
        .times(2)
        .return_const(false);
    let mut clicks = VecDeque::from([CLICKS, [1, 2, 4]]);
    host.expect_click_counters()
        .times(2)
        .returning(move || clicks.pop_front().unwrap_or(CLICKS));
    let machine = started_machine(host, tap_install_and_uninstall());

    // Act
    let result = machine.maintain(Duration::from_millis(1500));

    // Assert
    assert_eq!(result, Err(ToolFailure::preflight(MESSAGE_GUARD_CHANGED)));
}

#[test]
fn test_context_menu_maintain_accepts_sub_threshold_cursor_move() {
    // Arrange
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    host.expect_running_identity()
        .with(eq(PID))
        .times(2)
        .return_const(Some(target_identity()));
    host.expect_window_owner()
        .with(eq(WINDOW_ID))
        .times(2)
        .return_const(Some(PID));
    host.expect_frontmost_identity()
        .times(2)
        .return_const(Some(front_identity()));
    let mut cursors = VecDeque::from([cursor_point(), CursorPoint { x: 10.99, y: 20.0 }]);
    host.expect_cursor_position()
        .times(2)
        .returning(move || cursors.pop_front());
    host.expect_any_mouse_button_down()
        .times(2)
        .return_const(false);
    host.expect_click_counters().times(2).return_const(CLICKS);
    let machine = started_machine(host, expect_tap_install());

    // Act
    let result = machine.maintain(Duration::from_millis(1500));

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn test_context_menu_state_machine_debug_has_type_name() {
    // Arrange
    let machine = Machine::new(
        silent_clock(),
        MockContextMenuHost::new(),
        MockTapSource::new(),
    );

    // Act
    let debug = format!("{machine:?}");

    // Assert
    assert!(debug.contains("ContextMenuStateMachine"));
}

#[test]
fn test_context_menu_pending_token_only_reads_when_started() {
    // Arrange
    let mut tap = expect_tap_install();
    tap.expect_accepted_token().times(1).return_const(Some(9));
    let mut host = MockContextMenuHost::new();
    expect_arm_only_gates(&mut host);
    expect_arm_guard_once(&mut host);
    let machine = ContextMenuStateMachine::new(arm_clock(), host, tap);

    // Act
    let before = machine.pending_token();
    let armed = machine.arm(PID, WINDOW_ID, ContextMenuOwner::default());
    let armed_token = machine.pending_token();
    let started = machine.start();
    let after = machine.pending_token();

    // Assert
    assert_eq!(before, None);
    assert_eq!(armed, Ok(()));
    assert_eq!(armed_token, None);
    assert_eq!(started, Ok(()));
    assert_eq!(after, Some(9));
}

fn poison<T: Send>(mutex: &Mutex<T>) {
    std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            let _guard = mutex
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            panic!("poison the lock");
        });
        assert!(handle.join().is_err(), "the helper thread poisons the lock");
    });
}

#[test]
fn test_context_menu_state_machine_recovers_after_poisoned_state_lock() {
    // Arrange
    let machine = Machine::new(
        silent_clock(),
        MockContextMenuHost::new(),
        MockTapSource::new(),
    );
    poison(&machine.state);

    // Act
    let token = machine.pending_token();
    let stopped = machine.stop();

    // Assert
    assert_eq!(token, None);
    assert_eq!(stopped, Ok(()));
}

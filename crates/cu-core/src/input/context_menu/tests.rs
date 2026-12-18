// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the context-menu recovery seam and its guard helpers
//! (RE4 RT42).

use std::time::Duration;

use crate::error::{ObservedErrorCode, ToolFailure};

use super::{
    ContextMenuOwner, ContextMenuRecovery, ERROR_CODE_NATIVE_SHEET_GUARD, ERROR_OTHER_WINDOW,
    MESSAGE_NATIVE_SHEET_BLOCKED, MockContextMenuRecovery, arm_context_menu, native_sheet_guard,
    same_window_ownership, stop_context_menu,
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

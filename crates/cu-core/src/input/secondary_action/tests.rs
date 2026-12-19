// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `perform_secondary_action` match, guards, recovery
//! seam and menu verification (RE4 RT42).

use std::time::Duration;

use mockall::predicate::eq;

use crate::clock::MockClock;
use crate::error::ToolFailure;
use crate::input::Cancellation;
use crate::input::context_menu::MAINTAIN_INTERVAL;
use crate::input::context_menu::{
    ContextMenuOwner, ERROR_CODE_NATIVE_SHEET_GUARD, ERROR_OTHER_WINDOW,
    MESSAGE_NATIVE_SHEET_BLOCKED, MockContextMenuRecovery,
};
use crate::input::secondary_action::{
    CachedTarget, DEFAULT_ACTION, ERROR_CANCELLED, ERROR_DEADLINE_EXCEEDED,
    ERROR_NO_CACHED_SNAPSHOT, ERROR_NO_CAPTURED_HANDLE, ElementHandle, MAINTENANCE_TICKS_PER_POLL,
    MENU_VERIFY_ATTEMPTS, MENU_VERIFY_BUDGET, MENU_VERIFY_INTERVAL, MESSAGE_MENU_NOT_OBSERVED,
    MESSAGE_NATIVE_SHEET_GUARD_UNAVAILABLE, MockSecondaryActionHost, RECORD_ACTION_KIND,
    SecondaryActionControl, SecondaryActionRequest, TargetLookup, ax_action_display_name,
    match_action, perform_secondary_action, should_verify_menu_result,
};
use crate::input::verify::unverifiable;
use crate::platform::PlatformError;
use crate::tools::secondary_action::Args as SecondaryArgs;

const TARGET_PID: i32 = 4242;
const INDEX: i64 = 5;
const WINDOW_ID: u32 = 9;
const ELEMENT: ElementHandle = ElementHandle(77);

fn request(action: Option<&str>, window_id: Option<u32>) -> SecondaryActionRequest {
    SecondaryActionRequest {
        pid: TARGET_PID,
        index: INDEX,
        action: action.map(str::to_owned),
        window_id,
        screenshot_id: None,
        snapshot_id: None,
        owner: ContextMenuOwner::default(),
    }
}

fn control<'a>(
    cancel: &'a Cancellation,
    clock: &'a dyn crate::clock::Clock,
) -> SecondaryActionControl<'a> {
    SecondaryActionControl {
        cancel,
        clock,
        deadline: None,
    }
}

fn no_clock() -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    clock
}

fn sequence_clock(values: Vec<Duration>) -> MockClock {
    let mut clock = MockClock::new();
    let mut iter = values.into_iter();
    clock
        .expect_now()
        .times(iter.len())
        .returning(move || iter.next().unwrap_or(Duration::MAX));
    clock
}

fn wait_clock(calls: usize) -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(calls).return_const(Duration::ZERO);
    clock
}

fn target(menu_bar: bool, context_root: bool, actions: &[&str]) -> CachedTarget {
    CachedTarget {
        element: ELEMENT,
        actions: actions.iter().map(|action| (*action).to_owned()).collect(),
        menu_bar_target: menu_bar,
        context_menu_root: context_root,
    }
}

fn context_host(action: &str) -> MockSecondaryActionHost {
    let mut host = MockSecondaryActionHost::new();
    host.expect_lookup_target()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(TargetLookup::Target(target(false, true, &[action])));
    host.expect_record_action()
        .with(eq(TARGET_PID), eq(INDEX), eq(RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    host.expect_release_context_menu()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    host.expect_native_sheet_blocked()
        .with(eq(TARGET_PID), eq(INDEX), eq(ELEMENT))
        .times(1)
        .return_const(Some(false));
    host.expect_host_window_id()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .return_const(Some(WINDOW_ID));
    host
}

fn armed_recovery() -> MockContextMenuRecovery {
    let mut recovery = MockContextMenuRecovery::new();
    recovery
        .expect_arm()
        .with(
            eq(TARGET_PID),
            eq(WINDOW_ID),
            eq(ContextMenuOwner::default()),
        )
        .times(1)
        .returning(|_, _, _| Ok(()));
    recovery.expect_start().times(1).returning(|| Ok(()));
    recovery
}

#[test]
fn test_secondary_action_constants_match_recovered_values() {
    // Arrange / Act
    let message = MESSAGE_MENU_NOT_OBSERVED;

    // Assert
    assert_eq!(DEFAULT_ACTION, "AXShowMenu");
    assert_eq!(RECORD_ACTION_KIND, 9);
    assert_eq!(MENU_VERIFY_ATTEMPTS, 5);
    assert_eq!(MENU_VERIFY_INTERVAL, Duration::from_millis(80));
    assert_eq!(MENU_VERIFY_BUDGET, Duration::from_millis(400));
    assert_eq!(
        message,
        "AXShowMenu delivered once; menu not observed \u{2014} re-observe before continuing"
    );
    assert_eq!(message.len(), 77);
    assert_eq!(
        ERROR_NO_CACHED_SNAPSHOT,
        "no cached snapshot \u{2014} call get_app_state first"
    );
    assert_eq!(
        ERROR_NO_CAPTURED_HANDLE,
        "AX target has no captured handle \u{2014} call get_app_state again"
    );
    assert_eq!(ERROR_CANCELLED, "cancelled");
    assert_eq!(ERROR_DEADLINE_EXCEEDED, "deadline_exceeded");
}

#[test]
fn test_secondary_action_display_name_strips_ax_prefix_and_splits_camel_case() {
    // Arrange / Act
    let show_menu = ax_action_display_name("AXShowMenu");
    let press = ax_action_display_name("AXPress");
    let custom = ax_action_display_name("Zoom");
    let bare = ax_action_display_name("AX");

    // Assert
    assert_eq!(show_menu, "Show Menu");
    assert_eq!(press, "Press");
    assert_eq!(custom, "Zoom");
    assert_eq!(bare, "AX");
}

#[test]
fn test_secondary_action_match_action_runs_three_passes_then_defaults() {
    // Arrange
    let actions = vec!["AXPress".to_owned(), "AXShowMenu".to_owned()];

    // Act
    let raw = match_action("AXPress", &actions);
    let display = match_action("Show Menu", &actions);
    let canonical = match_action("axshowmenu", &actions);
    let unknown = match_action("AXUnknown", &actions);
    let empty = match_action("AXPress", &[]);

    // Assert
    assert_eq!(raw, "AXPress");
    assert_eq!(display, "AXShowMenu");
    assert_eq!(canonical, "AXShowMenu");
    assert_eq!(unknown, "AXShowMenu");
    assert_eq!(empty, "AXShowMenu");
}

#[test]
fn test_secondary_action_should_verify_menu_result_truth_table() {
    // Arrange / Act
    let requested_show = should_verify_menu_result(Some("AXShowMenu"), "AXPress");
    let resolved_show = should_verify_menu_result(Some("AXPress"), "AXShowMenu");
    let absent_resolved_show = should_verify_menu_result(None, "AXShowMenu");
    let neither = should_verify_menu_result(Some("AXPress"), "AXPress");
    let absent_other = should_verify_menu_result(None, "AXPress");

    // Assert
    assert!(requested_show);
    assert!(resolved_show);
    assert!(absent_resolved_show);
    assert!(!neither);
    assert!(!absent_other);
}

#[test]
fn test_secondary_action_request_from_args_maps_fields() {
    // Arrange
    let args = SecondaryArgs {
        action: "AXPress".to_owned(),
        app: None,
        index: INDEX,
        pid: None,
        screenshot_id: Some("shot-1".to_owned()),
        snapshot_id: Some("snap-1".to_owned()),
        window_id: Some(WINDOW_ID),
    };

    // Act
    let mapped = SecondaryActionRequest::from_args(TARGET_PID, &args);

    // Assert
    assert_eq!(
        mapped,
        SecondaryActionRequest {
            pid: TARGET_PID,
            index: INDEX,
            action: Some("AXPress".to_owned()),
            window_id: Some(WINDOW_ID),
            screenshot_id: Some("shot-1".to_owned()),
            snapshot_id: Some("snap-1".to_owned()),
            owner: ContextMenuOwner::default(),
        }
    );
}

#[test]
fn test_secondary_action_lookup_index_error_returns_its_message() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockSecondaryActionHost::new();
    host.expect_lookup_target()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(TargetLookup::IndexError(
            "index 5 is not in the cached snapshot".to_owned(),
        ));
    host.expect_record_action().times(0);

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        None,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("index 5 is not in the cached snapshot")
    );
}

#[test]
fn test_secondary_action_lookup_missing_snapshot_returns_exact_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockSecondaryActionHost::new();
    host.expect_lookup_target()
        .times(1)
        .return_const(TargetLookup::MissingSnapshot);
    host.expect_record_action().times(0);

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        None,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_NO_CACHED_SNAPSHOT));
}

#[test]
fn test_secondary_action_lookup_missing_handle_returns_exact_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockSecondaryActionHost::new();
    host.expect_lookup_target()
        .times(1)
        .return_const(TargetLookup::MissingHandle);
    host.expect_record_action().times(0);

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        None,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_NO_CAPTURED_HANDLE));
}

#[test]
fn test_secondary_action_menu_bar_target_goes_semantic() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockSecondaryActionHost::new();
    host.expect_lookup_target()
        .times(1)
        .return_const(TargetLookup::Target(target(
            true,
            true,
            &["AXPress", "AXShowMenu"],
        )));
    host.expect_record_action()
        .with(eq(TARGET_PID), eq(INDEX), eq(RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    let mut marker = unverifiable();
    marker.message = Some("semantic".to_owned());
    host.expect_perform_semantic_menu_action()
        .with(
            eq(TARGET_PID),
            eq(INDEX),
            eq("AXShowMenu"),
            eq(Some(WINDOW_ID)),
        )
        .times(1)
        .return_const(marker.clone());
    host.expect_release_context_menu().times(0);
    host.expect_perform_action().times(0);
    let mut recovery = MockContextMenuRecovery::new();
    recovery.expect_arm().times(0);

    // Act
    let result = perform_secondary_action(
        &request(None, Some(WINDOW_ID)),
        &host,
        Some(&recovery),
        &control(&cancel, &clock),
    );

    // Assert
    assert_eq!(result, marker);
}

#[test]
fn test_secondary_action_no_context_root_goes_semantic() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockSecondaryActionHost::new();
    host.expect_lookup_target()
        .times(1)
        .return_const(TargetLookup::Target(target(false, false, &["AXShowMenu"])));
    host.expect_record_action().times(1).return_const(());
    let mut marker = unverifiable();
    marker.message = Some("semantic".to_owned());
    host.expect_perform_semantic_menu_action()
        .with(
            eq(TARGET_PID),
            eq(INDEX),
            eq("AXShowMenu"),
            eq(Some(WINDOW_ID)),
        )
        .times(1)
        .return_const(marker.clone());
    host.expect_release_context_menu().times(0);
    let mut recovery = MockContextMenuRecovery::new();
    recovery.expect_arm().times(0);

    // Act
    let result = perform_secondary_action(
        &request(Some("Show Menu"), Some(WINDOW_ID)),
        &host,
        Some(&recovery),
        &control(&cancel, &clock),
    );

    // Assert
    assert_eq!(result, marker);
}

#[test]
fn test_secondary_action_context_target_native_sheet_guard_refuses() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockSecondaryActionHost::new();
    host.expect_lookup_target()
        .times(1)
        .return_const(TargetLookup::Target(target(false, true, &["AXShowMenu"])));
    host.expect_record_action().times(1).return_const(());
    host.expect_release_context_menu()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    host.expect_native_sheet_blocked()
        .with(eq(TARGET_PID), eq(INDEX), eq(ELEMENT))
        .times(1)
        .return_const(Some(true));
    host.expect_host_window_id().times(0);
    host.expect_burst_invalidate().times(0);
    host.expect_perform_action().times(0);
    let mut recovery = MockContextMenuRecovery::new();
    recovery.expect_arm().times(0);

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        Some(&recovery),
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error_code.as_deref(),
        Some(ERROR_CODE_NATIVE_SHEET_GUARD)
    );
    assert_eq!(result.error.as_deref(), Some(MESSAGE_NATIVE_SHEET_BLOCKED));
}

#[test]
fn test_secondary_action_context_target_foreign_window_refuses() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockSecondaryActionHost::new();
    host.expect_lookup_target()
        .times(1)
        .return_const(TargetLookup::Target(target(false, true, &["AXShowMenu"])));
    host.expect_record_action().times(1).return_const(());
    host.expect_release_context_menu().times(1).return_const(());
    host.expect_native_sheet_blocked()
        .times(1)
        .return_const(Some(false));
    host.expect_host_window_id().times(1).return_const(Some(7));
    host.expect_burst_invalidate().times(0);
    host.expect_perform_action().times(0);
    let mut recovery = MockContextMenuRecovery::new();
    recovery.expect_arm().times(0);

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        Some(&recovery),
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_OTHER_WINDOW));
}

#[test]
fn test_secondary_action_context_target_without_recovery_returns_unavailable() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = context_host("AXShowMenu");
    host.expect_burst_invalidate().times(0);
    host.expect_perform_action().times(0);

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        None,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("platform service unavailable")
    );
}

#[test]
fn test_secondary_action_context_target_arm_failure_returns_failure() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = context_host("AXShowMenu");
    host.expect_burst_invalidate()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    host.expect_perform_action().times(0);
    let mut recovery = MockContextMenuRecovery::new();
    recovery
        .expect_arm()
        .with(
            eq(TARGET_PID),
            eq(WINDOW_ID),
            eq(ContextMenuOwner::default()),
        )
        .times(1)
        .returning(|_, _, _| Err(ToolFailure::preflight("arm refused")));
    recovery.expect_start().times(0);

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        Some(&recovery),
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("arm refused"));
}

#[test]
fn test_secondary_action_context_target_start_failure_returns_failure() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = context_host("AXShowMenu");
    host.expect_burst_invalidate()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    host.expect_perform_action().times(0);
    let mut recovery = MockContextMenuRecovery::new();
    recovery.expect_arm().times(1).returning(|_, _, _| Ok(()));
    recovery
        .expect_start()
        .times(1)
        .returning(|| Err(ToolFailure::preflight("start refused")));
    recovery.expect_stop().times(0);

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        Some(&recovery),
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("start refused"));
}

#[test]
fn test_secondary_action_context_target_without_window_skips_arming() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockSecondaryActionHost::new();
    host.expect_lookup_target()
        .times(1)
        .return_const(TargetLookup::Target(target(false, true, &["AXPress"])));
    host.expect_record_action().times(1).return_const(());
    host.expect_release_context_menu().times(1).return_const(());
    host.expect_native_sheet_blocked()
        .times(1)
        .return_const(Some(false));
    host.expect_host_window_id().times(1).return_const(None);
    host.expect_burst_invalidate().times(0);
    host.expect_perform_action()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("AXPress"))
        .times(1)
        .return_const(Ok(()));
    host.expect_observe_open_menu().times(0);
    let mut recovery = MockContextMenuRecovery::new();
    recovery.expect_arm().times(0);
    recovery.expect_start().times(0);
    recovery.expect_stop().times(0);

    // Act
    let result = perform_secondary_action(
        &request(Some("AXPress"), None),
        &host,
        Some(&recovery),
        &control(&cancel, &clock),
    );

    // Assert
    assert!(result.ok);
    assert_eq!(
        serde_json::to_string(&result).unwrap_or_default(),
        "{\"ok\":true}"
    );
}

#[test]
fn test_secondary_action_context_target_falls_back_to_request_window() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockSecondaryActionHost::new();
    host.expect_lookup_target()
        .times(1)
        .return_const(TargetLookup::Target(target(false, true, &["AXPress"])));
    host.expect_record_action().times(1).return_const(());
    host.expect_release_context_menu().times(1).return_const(());
    host.expect_native_sheet_blocked()
        .times(1)
        .return_const(Some(false));
    host.expect_host_window_id().times(1).return_const(None);
    host.expect_burst_invalidate()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    host.expect_perform_action()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("AXPress"))
        .times(1)
        .return_const(Ok(()));
    host.expect_observe_open_menu().times(0);
    let mut recovery = MockContextMenuRecovery::new();
    recovery
        .expect_arm()
        .with(
            eq(TARGET_PID),
            eq(WINDOW_ID),
            eq(ContextMenuOwner::default()),
        )
        .times(1)
        .returning(|_, _, _| Ok(()));
    recovery.expect_start().times(1).returning(|| Ok(()));
    recovery.expect_stop().times(0);

    // Act
    let result = perform_secondary_action(
        &request(Some("AXPress"), Some(WINDOW_ID)),
        &host,
        Some(&recovery),
        &control(&cancel, &clock),
    );

    // Assert
    assert!(result.ok);
}

#[test]
fn test_secondary_action_perform_action_error_other_action_returns_tool_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = context_host("AXPress");
    host.expect_burst_invalidate()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    host.expect_perform_action()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("AXPress"))
        .times(1)
        .return_const(Err(PlatformError::Denied));
    let mut recovery = armed_recovery();
    recovery.expect_stop().times(1).returning(|| Ok(()));

    // Act
    let result = perform_secondary_action(
        &request(Some("AXPress"), Some(WINDOW_ID)),
        &host,
        Some(&recovery),
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("permission denied"));
    assert_eq!(result.effect, None);
}

#[test]
fn test_secondary_action_perform_action_error_show_menu_returns_unverifiable() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = context_host("AXShowMenu");
    host.expect_burst_invalidate()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    host.expect_perform_action()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("AXShowMenu"))
        .times(1)
        .return_const(Err(PlatformError::Unavailable));
    let mut recovery = armed_recovery();
    recovery.expect_stop().times(1).returning(|| Ok(()));

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        Some(&recovery),
        &control(&cancel, &clock),
    );

    // Assert
    assert!(result.ok);
    assert_eq!(result.effect.as_deref(), Some("unverifiable"));
    assert_eq!(result.message.as_deref(), Some(MESSAGE_MENU_NOT_OBSERVED));
}

#[test]
fn test_secondary_action_menu_probe_unavailable_refuses_typed() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = wait_clock(MAINTENANCE_TICKS_PER_POLL);
    let mut host = context_host("AXShowMenu");
    host.expect_burst_invalidate()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    host.expect_perform_action()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("AXShowMenu"))
        .times(1)
        .return_const(Ok(()));
    host.expect_sleep()
        .with(eq(MAINTAIN_INTERVAL))
        .times(MAINTENANCE_TICKS_PER_POLL)
        .return_const(());
    host.expect_observe_open_menu()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(None);
    let mut recovery = armed_recovery();
    recovery
        .expect_maintain()
        .times(MAINTENANCE_TICKS_PER_POLL)
        .returning(|_| Ok(()));
    recovery.expect_stop().times(1).returning(|| Ok(()));

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        Some(&recovery),
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some(crate::input::secondary_action::ERROR_MENU_OBSERVATION_UNAVAILABLE)
    );
}

#[test]
fn test_secondary_action_menu_observed_stops_recovery() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = wait_clock(MAINTENANCE_TICKS_PER_POLL);
    let mut host = context_host("AXShowMenu");
    host.expect_burst_invalidate()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    host.expect_perform_action()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("AXShowMenu"))
        .times(1)
        .return_const(Ok(()));
    host.expect_sleep()
        .with(eq(MAINTAIN_INTERVAL))
        .times(MAINTENANCE_TICKS_PER_POLL)
        .return_const(());
    host.expect_observe_open_menu()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(true));
    let mut recovery = armed_recovery();
    recovery
        .expect_maintain()
        .times(MAINTENANCE_TICKS_PER_POLL)
        .returning(|_| Ok(()));
    recovery.expect_stop().times(1).returning(|| Ok(()));

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        Some(&recovery),
        &control(&cancel, &clock),
    );

    // Assert
    assert!(result.ok);
    assert_eq!(
        serde_json::to_string(&result).unwrap_or_default(),
        "{\"ok\":true}"
    );
}

#[test]
fn test_secondary_action_menu_not_observed_polls_five_times_and_stops() {
    // Arrange
    let cancel = Cancellation::new();
    let ticks = MAINTENANCE_TICKS_PER_POLL * MENU_VERIFY_ATTEMPTS;
    let clock = wait_clock(ticks);
    let mut host = context_host("AXShowMenu");
    host.expect_burst_invalidate()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    host.expect_perform_action()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("AXShowMenu"))
        .times(1)
        .return_const(Ok(()));
    host.expect_sleep()
        .with(eq(MAINTAIN_INTERVAL))
        .times(ticks)
        .return_const(());
    host.expect_observe_open_menu()
        .with(eq(TARGET_PID))
        .times(MENU_VERIFY_ATTEMPTS)
        .return_const(Some(false));
    let mut recovery = armed_recovery();
    recovery
        .expect_maintain()
        .times(ticks)
        .returning(|_| Ok(()));
    recovery
        .expect_pending_token()
        .times(MENU_VERIFY_ATTEMPTS)
        .return_const(None);
    recovery.expect_stop().times(1).returning(|| Ok(()));

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        Some(&recovery),
        &control(&cancel, &clock),
    );

    // Assert
    assert!(result.ok);
    assert_eq!(result.effect.as_deref(), Some("unverifiable"));
    assert_eq!(result.message.as_deref(), Some(MESSAGE_MENU_NOT_OBSERVED));
}

#[test]
fn test_secondary_action_cancelled_during_menu_wait_stops_recovery() {
    // Arrange
    let cancel = Cancellation::new();
    let flag = cancel.clone();
    let clock = wait_clock(MAINTENANCE_TICKS_PER_POLL);
    let mut host = context_host("AXShowMenu");
    host.expect_burst_invalidate()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    host.expect_perform_action().times(1).return_const(Ok(()));
    host.expect_sleep()
        .with(eq(MAINTAIN_INTERVAL))
        .times(MAINTENANCE_TICKS_PER_POLL)
        .return_const(());
    host.expect_observe_open_menu()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(move |_| {
            flag.cancel();
            Some(false)
        });
    let mut recovery = armed_recovery();
    recovery
        .expect_maintain()
        .times(MAINTENANCE_TICKS_PER_POLL)
        .returning(|_| Ok(()));
    recovery.expect_pending_token().times(1).return_const(None);
    recovery.expect_stop().times(1).returning(|| Ok(()));

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        Some(&recovery),
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_secondary_action_deadline_during_menu_wait_stops_recovery() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = sequence_clock(vec![
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
        Duration::from_millis(10),
    ]);
    let deadline_control = SecondaryActionControl {
        cancel: &cancel,
        clock: &clock,
        deadline: Some(Duration::from_millis(5)),
    };
    let mut host = context_host("AXShowMenu");
    host.expect_burst_invalidate()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    host.expect_perform_action().times(1).return_const(Ok(()));
    host.expect_sleep()
        .with(eq(MAINTAIN_INTERVAL))
        .times(MAINTENANCE_TICKS_PER_POLL)
        .return_const(());
    host.expect_observe_open_menu()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(false));
    let mut recovery = armed_recovery();
    recovery
        .expect_maintain()
        .times(MAINTENANCE_TICKS_PER_POLL)
        .returning(|_| Ok(()));
    recovery.expect_pending_token().times(1).return_const(None);
    recovery.expect_stop().times(1).returning(|| Ok(()));

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        Some(&recovery),
        &deadline_control,
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_DEADLINE_EXCEEDED));
}

#[test]
fn test_secondary_action_cancelled_before_work_returns_cancelled() {
    // Arrange
    let cancel = Cancellation::new();
    cancel.cancel();
    let clock = no_clock();
    let host = MockSecondaryActionHost::new();

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        None,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_secondary_action_deadline_before_work_returns_deadline_exceeded() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = sequence_clock(vec![Duration::from_millis(5)]);
    let deadline_control = SecondaryActionControl {
        cancel: &cancel,
        clock: &clock,
        deadline: Some(Duration::from_millis(5)),
    };
    let host = MockSecondaryActionHost::new();

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        None,
        &deadline_control,
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_DEADLINE_EXCEEDED));
}

#[test]
fn test_secondary_action_native_sheet_guard_unmeasured_refuses_typed() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockSecondaryActionHost::new();
    host.expect_lookup_target()
        .times(1)
        .return_const(TargetLookup::Target(target(false, true, &["AXShowMenu"])));
    host.expect_record_action().times(1).return_const(());
    host.expect_release_context_menu().times(1).return_const(());
    host.expect_native_sheet_blocked()
        .with(eq(TARGET_PID), eq(INDEX), eq(ELEMENT))
        .times(1)
        .return_const(None);
    host.expect_host_window_id().times(0);
    let mut recovery = MockContextMenuRecovery::new();
    recovery.expect_arm().times(0);

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        Some(&recovery),
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error_code.as_deref(),
        Some(ERROR_CODE_NATIVE_SHEET_GUARD)
    );
    assert_eq!(
        result.error.as_deref(),
        Some(MESSAGE_NATIVE_SHEET_GUARD_UNAVAILABLE)
    );
}

#[test]
fn test_secondary_action_maintenance_failure_stops_recovery() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = wait_clock(1);
    let mut host = context_host("AXShowMenu");
    host.expect_burst_invalidate().times(1).return_const(());
    host.expect_perform_action().times(1).return_const(Ok(()));
    host.expect_sleep()
        .with(eq(MAINTAIN_INTERVAL))
        .times(1)
        .return_const(());
    host.expect_observe_open_menu().times(0);
    let mut recovery = armed_recovery();
    recovery
        .expect_maintain()
        .times(1)
        .returning(|_| Err(ToolFailure::preflight("guard changed")));
    recovery.expect_stop().times(1).returning(|| Ok(()));

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        Some(&recovery),
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("guard changed"));
}

#[test]
fn test_secondary_action_pending_tap_token_counts_as_observed_menu() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = wait_clock(MAINTENANCE_TICKS_PER_POLL);
    let mut host = context_host("AXShowMenu");
    host.expect_burst_invalidate().times(1).return_const(());
    host.expect_perform_action().times(1).return_const(Ok(()));
    host.expect_sleep()
        .with(eq(MAINTAIN_INTERVAL))
        .times(MAINTENANCE_TICKS_PER_POLL)
        .return_const(());
    host.expect_observe_open_menu()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(false));
    let mut recovery = armed_recovery();
    recovery
        .expect_maintain()
        .times(MAINTENANCE_TICKS_PER_POLL)
        .returning(|_| Ok(()));
    recovery
        .expect_pending_token()
        .times(1)
        .return_const(Some(99));
    recovery.expect_stop().times(1).returning(|| Ok(()));

    // Act
    let result = perform_secondary_action(
        &request(Some("AXShowMenu"), Some(WINDOW_ID)),
        &host,
        Some(&recovery),
        &control(&cancel, &clock),
    );

    // Assert
    assert!(result.ok);
}

#[test]
fn test_secondary_action_cancel_during_record_action_returns_cancelled() {
    // Arrange
    let cancel = Cancellation::new();
    let flag = cancel.clone();
    let clock = no_clock();
    let mut host = MockSecondaryActionHost::new();
    host.expect_lookup_target()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(TargetLookup::Target(target(false, true, &["AXPress"])));
    host.expect_record_action()
        .with(eq(TARGET_PID), eq(INDEX), eq(RECORD_ACTION_KIND))
        .times(1)
        .returning(move |_, _, _| flag.cancel());
    host.expect_release_context_menu().times(0);

    // Act
    let result = perform_secondary_action(
        &request(Some("AXPress"), Some(WINDOW_ID)),
        &host,
        None,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `scroll` occlusion test, park guard and worker errors.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mockall::Sequence;
use mockall::predicate::eq;

use crate::clock::MockClock;
use crate::input::Cancellation;
use crate::input::scroll::{
    ERROR_CANCELLED, ERROR_DEADLINE_EXCEEDED, ERROR_MOVEMENT_UNVERIFIED, ERROR_NEEDS_TARGET,
    ERROR_NO_MOVEMENT, ERROR_NO_SCROLLABLE_ROWS, ERROR_NO_WINDOW_ROUTED_TARGET,
    ERROR_VISIBILITY_UNAVAILABLE, ElementHandle, FocusLease, MockScrollHost, NO_PARK_LOG_PREFIX,
    OCCLUDED_SUFFIX, PARK_LOG_PREFIX, PARK_SETTLE_DELAY, ParkHandle, Point, ScrollControl,
    ScrollRequest, VISIBLE_FRACTION_THRESHOLD, WindowInfo, decode_worker_body, has_scroll_target,
    is_occluded, no_park_log, parked_log, scroll, worker_error,
};
use crate::input::verify::unverifiable;
use crate::platform::PlatformError;
use crate::result::OkResult;
use crate::tools::scroll::Args;

const TARGET_PID: i32 = 4242;
const WINDOW_ID: u32 = 9;
const PARK: ParkHandle = ParkHandle(3);
const LEASE: FocusLease = FocusLease(11);
const ELEMENT: ElementHandle = ElementHandle(5);
const BODY: &str = "{\"pid\":4242,\"index\":5}";

fn window() -> WindowInfo {
    WindowInfo {
        window_id: WINDOW_ID,
        pid: TARGET_PID,
    }
}

fn request(index: Option<i64>, x: Option<f64>, y: Option<f64>) -> ScrollRequest {
    ScrollRequest {
        pid: TARGET_PID,
        index,
        x,
        y,
        window_id: Some(WINDOW_ID),
        body: BODY.to_owned(),
    }
}

fn indexed_request() -> ScrollRequest {
    request(Some(5), None, None)
}

fn coordinate_request() -> ScrollRequest {
    request(None, Some(12.0), Some(34.0))
}

fn no_clock() -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    clock
}

fn control<'a>(cancel: &'a Cancellation, clock: &'a dyn crate::clock::Clock) -> ScrollControl<'a> {
    ScrollControl {
        cancel,
        clock,
        deadline: None,
    }
}

fn parked_expectations(host: &mut MockScrollHost) {
    host.expect_resolve_window()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(window()));
    host.expect_window_visible_fraction()
        .with(eq(WINDOW_ID))
        .times(1)
        .return_const(Some(0.001));
    host.expect_park_window()
        .with(eq(TARGET_PID), eq(WINDOW_ID), eq(window()))
        .times(1)
        .return_const(Some(PARK));
}

#[test]
fn test_scroll_request_from_args_maps_fields_and_body() {
    // Arrange
    let args = Args {
        app: Some("Example".to_owned()),
        dx: Some(1),
        dy: Some(2),
        index: Some(5),
        page: Some(1),
        pid: Some(TARGET_PID),
        screenshot_id: Some("shot".to_owned()),
        snapshot_id: Some("snap".to_owned()),
        window_id: Some(WINDOW_ID),
        x: Some(12.0),
        y: Some(34.0),
    };

    // Act
    let mapped = ScrollRequest::from_args(TARGET_PID, &args, BODY);

    // Assert
    assert_eq!(
        mapped,
        ScrollRequest {
            pid: TARGET_PID,
            index: Some(5),
            x: Some(12.0),
            y: Some(34.0),
            window_id: Some(WINDOW_ID),
            body: BODY.to_owned(),
        }
    );
}

#[test]
fn test_scroll_has_scroll_target_accepts_index() {
    // Arrange / Act
    let with_index = has_scroll_target(Some(5), None, None);
    let with_index_and_point = has_scroll_target(Some(5), Some(1.0), Some(2.0));

    // Assert
    assert!(with_index);
    assert!(with_index_and_point);
}

#[test]
fn test_scroll_has_scroll_target_accepts_both_coordinates() {
    // Arrange / Act
    let coordinates = has_scroll_target(None, Some(1.0), Some(2.0));

    // Assert
    assert!(coordinates);
}

#[test]
fn test_scroll_has_scroll_target_rejects_partial_or_absent_target() {
    // Arrange / Act
    let absent = has_scroll_target(None, None, None);
    let x_only = has_scroll_target(None, Some(1.0), None);
    let y_only = has_scroll_target(None, None, Some(2.0));

    // Assert
    assert!(!absent);
    assert!(!x_only);
    assert!(!y_only);
}

#[test]
fn test_scroll_decode_worker_body_reads_args() {
    // Arrange
    let body = "{\"pid\":4242,\"index\":5}";

    // Act
    let decoded = decode_worker_body(body);

    // Assert
    assert_eq!(decoded.map(|args| args.index), Some(Some(5)));
}

#[test]
fn test_scroll_decode_worker_body_rejects_invalid_json() {
    // Arrange
    let body = "not json";

    // Act
    let decoded = decode_worker_body(body);

    // Assert
    assert_eq!(decoded, None);
}

#[test]
fn test_scroll_worker_error_sets_failure_text() {
    // Arrange
    let message = "scroll needs {index} or {x,y}";

    // Act
    let result = worker_error(message);

    // Assert
    assert_eq!(
        result,
        OkResult {
            ok: false,
            error: Some(message.to_owned()),
            ..unverifiable_ok_false()
        }
    );
}

fn unverifiable_ok_false() -> OkResult {
    let mut result = unverifiable();
    result.ok = false;
    result.verified = None;
    result.verification_required = None;
    result.effect = None;
    result
}

#[test]
fn test_scroll_is_occluded_uses_strict_threshold() {
    // Arrange / Act
    let zero = is_occluded(0.0);
    let below = is_occluded(0.001_999);
    let at = is_occluded(VISIBLE_FRACTION_THRESHOLD);
    let above = is_occluded(0.5);

    // Assert
    assert!(zero);
    assert!(below);
    assert!(!at);
    assert!(!above);
}

#[test]
fn test_scroll_log_strings_are_byte_exact() {
    // Arrange / Act
    let parked = parked_log(WINDOW_ID);
    let occluded = no_park_log(WINDOW_ID, true);
    let visible = no_park_log(WINDOW_ID, false);

    // Assert
    assert_eq!(parked, format!("{PARK_LOG_PREFIX}{WINDOW_ID}"));
    assert_eq!(parked, "scroll park dbg: parked win=9");
    assert_eq!(
        occluded,
        format!("{NO_PARK_LOG_PREFIX}{WINDOW_ID}{OCCLUDED_SUFFIX}true")
    );
    assert_eq!(visible, "scroll park dbg: no park win=9 occluded=false");
}

#[test]
fn test_scroll_constants_match_pinned_values() {
    // Arrange / Act / Assert
    assert_eq!(VISIBLE_FRACTION_THRESHOLD, 0.002);
    assert_eq!(PARK_SETTLE_DELAY, Duration::from_millis(800));
    assert_eq!(ERROR_NEEDS_TARGET, "scroll needs {index} or {x,y}");
    assert_eq!(ERROR_NO_MOVEMENT, "no scroll movement / already at end");
    assert_eq!(
        ERROR_NO_SCROLLABLE_ROWS,
        "no scrollable rows / already at end"
    );
    assert_eq!(
        ERROR_NO_WINDOW_ROUTED_TARGET,
        "no window-routed native scroll target"
    );
    assert_eq!(
        ERROR_MOVEMENT_UNVERIFIED,
        "scroll event was delivered but AX could not verify movement; call get_app_state and inspect the screenshot"
    );
}

#[test]
fn test_scroll_no_window_runs_worker_with_original_body() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let expected = unverifiable();
    let mut host = MockScrollHost::new();
    host.expect_resolve_window()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(None);
    host.expect_window_visible_fraction().times(0);
    host.expect_park_window().times(0);
    host.expect_debug_log().times(0);
    host.expect_scroll_worker()
        .with(eq(TARGET_PID), eq(BODY))
        .times(1)
        .return_const(Ok(expected.clone()));

    // Act
    let result = scroll(&indexed_request(), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, expected);
}

#[test]
fn test_scroll_unmeasurable_visibility_refuses_typed() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockScrollHost::new();
    host.expect_resolve_window()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(window()));
    host.expect_window_visible_fraction()
        .with(eq(WINDOW_ID))
        .times(1)
        .return_const(None);
    host.expect_park_window().times(0);
    host.expect_debug_log().times(0);
    host.expect_scroll_worker().times(0);

    // Act
    let result = scroll(&indexed_request(), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_VISIBILITY_UNAVAILABLE));
}

#[test]
fn test_scroll_visible_window_logs_no_park_and_runs_worker() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let expected = unverifiable();
    let mut host = MockScrollHost::new();
    host.expect_resolve_window()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(window()));
    host.expect_window_visible_fraction()
        .with(eq(WINDOW_ID))
        .times(1)
        .return_const(Some(0.5));
    host.expect_park_window().times(0);
    host.expect_debug_log()
        .with(eq("scroll park dbg: no park win=9 occluded=false"))
        .times(1)
        .return_const(());
    host.expect_scroll_worker()
        .with(eq(TARGET_PID), eq(BODY))
        .times(1)
        .return_const(Ok(expected.clone()));

    // Act
    let result = scroll(&indexed_request(), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, expected);
}

#[test]
fn test_scroll_at_threshold_is_not_occluded() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockScrollHost::new();
    host.expect_resolve_window()
        .times(1)
        .return_const(Some(window()));
    host.expect_window_visible_fraction()
        .with(eq(WINDOW_ID))
        .times(1)
        .return_const(Some(VISIBLE_FRACTION_THRESHOLD));
    host.expect_park_window().times(0);
    host.expect_debug_log()
        .with(eq("scroll park dbg: no park win=9 occluded=false"))
        .times(1)
        .return_const(());
    host.expect_scroll_worker()
        .times(1)
        .return_const(Ok(unverifiable()));

    // Act
    let result = scroll(&indexed_request(), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, unverifiable());
}

#[test]
fn test_scroll_occluded_park_failure_logs_true_and_runs_worker() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockScrollHost::new();
    host.expect_resolve_window()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(window()));
    host.expect_window_visible_fraction()
        .with(eq(WINDOW_ID))
        .times(1)
        .return_const(Some(0.001));
    host.expect_park_window()
        .with(eq(TARGET_PID), eq(WINDOW_ID), eq(window()))
        .times(1)
        .return_const(None);
    host.expect_debug_log()
        .with(eq("scroll park dbg: no park win=9 occluded=true"))
        .times(1)
        .return_const(());
    host.expect_scroll_worker()
        .with(eq(TARGET_PID), eq(BODY))
        .times(1)
        .return_const(Ok(unverifiable()));

    // Act
    let result = scroll(&indexed_request(), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, unverifiable());
}

#[test]
fn test_scroll_parked_index_focus_orders_sleep_scroll_release_and_unpark() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let expected = unverifiable();
    let mut sequence = Sequence::new();
    let mut host = MockScrollHost::new();
    host.expect_resolve_window()
        .with(eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(window()));
    host.expect_window_visible_fraction()
        .with(eq(WINDOW_ID))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(0.001));
    host.expect_park_window()
        .with(eq(TARGET_PID), eq(WINDOW_ID), eq(window()))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(PARK));
    host.expect_debug_log()
        .with(eq("scroll park dbg: parked win=9"))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_cached_element()
        .with(eq(TARGET_PID), eq(5))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(ELEMENT));
    host.expect_focus_element()
        .with(eq(ELEMENT))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_resolve_screenshot_coordinate().times(0);
    host.expect_text_element_at_point().times(0);
    host.expect_acquire_window_focus_without_raise()
        .with(eq(TARGET_PID), eq(WINDOW_ID))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(LEASE));
    host.expect_sleep()
        .with(eq(PARK_SETTLE_DELAY))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_scroll_worker()
        .with(eq(TARGET_PID), eq(BODY))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Ok(expected.clone()));
    host.expect_release_focus_lease()
        .with(eq(LEASE))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_unpark_window()
        .with(eq(PARK), eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());

    // Act
    let result = scroll(&indexed_request(), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, expected);
}

#[test]
fn test_scroll_parked_coordinate_focus_resolves_point_and_hits_text_element() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let point = Point { x: 12.0, y: 34.0 };
    let mut sequence = Sequence::new();
    let mut host = MockScrollHost::new();
    host.expect_resolve_window()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(window()));
    host.expect_window_visible_fraction()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(0.001));
    host.expect_park_window()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(PARK));
    host.expect_debug_log()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_cached_element().times(0);
    host.expect_resolve_screenshot_coordinate()
        .with(eq(TARGET_PID), eq(12.0), eq(34.0), eq(Some(WINDOW_ID)))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(point));
    host.expect_text_element_at_point()
        .with(eq(TARGET_PID), eq(point))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(ELEMENT));
    host.expect_focus_element()
        .with(eq(ELEMENT))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_acquire_window_focus_without_raise()
        .times(1)
        .return_const(Some(LEASE));
    host.expect_sleep().times(1).return_const(());
    host.expect_scroll_worker()
        .times(1)
        .return_const(Ok(unverifiable()));
    host.expect_release_focus_lease()
        .with(eq(LEASE))
        .times(1)
        .return_const(());
    host.expect_unpark_window()
        .with(eq(PARK), eq(TARGET_PID))
        .times(1)
        .return_const(());

    // Act
    let result = scroll(&coordinate_request(), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, unverifiable());
}

#[test]
fn test_scroll_parked_coordinate_miss_skips_focus_but_still_parks() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockScrollHost::new();
    parked_expectations(&mut host);
    host.expect_debug_log().times(1).return_const(());
    host.expect_cached_element().times(0);
    host.expect_resolve_screenshot_coordinate()
        .with(eq(TARGET_PID), eq(12.0), eq(34.0), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(None);
    host.expect_text_element_at_point().times(0);
    host.expect_focus_element().times(0);
    host.expect_acquire_window_focus_without_raise()
        .times(1)
        .return_const(Some(LEASE));
    host.expect_sleep().times(1).return_const(());
    host.expect_scroll_worker()
        .times(1)
        .return_const(Ok(unverifiable()));
    host.expect_release_focus_lease().times(1).return_const(());
    host.expect_unpark_window().times(1).return_const(());

    // Act
    let result = scroll(&coordinate_request(), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, unverifiable());
}

#[test]
fn test_scroll_parked_text_element_miss_skips_focus() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let point = Point { x: 12.0, y: 34.0 };
    let mut host = MockScrollHost::new();
    parked_expectations(&mut host);
    host.expect_debug_log().times(1).return_const(());
    host.expect_cached_element().times(0);
    host.expect_resolve_screenshot_coordinate()
        .times(1)
        .return_const(Some(point));
    host.expect_text_element_at_point()
        .with(eq(TARGET_PID), eq(point))
        .times(1)
        .return_const(None);
    host.expect_focus_element().times(0);
    host.expect_acquire_window_focus_without_raise()
        .times(1)
        .return_const(Some(LEASE));
    host.expect_sleep().times(1).return_const(());
    host.expect_scroll_worker()
        .times(1)
        .return_const(Ok(unverifiable()));
    host.expect_release_focus_lease().times(1).return_const(());
    host.expect_unpark_window().times(1).return_const(());

    // Act
    let result = scroll(&coordinate_request(), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, unverifiable());
}

#[test]
fn test_scroll_parked_without_target_skips_focus() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockScrollHost::new();
    parked_expectations(&mut host);
    host.expect_debug_log().times(1).return_const(());
    host.expect_cached_element().times(0);
    host.expect_resolve_screenshot_coordinate().times(0);
    host.expect_text_element_at_point().times(0);
    host.expect_focus_element().times(0);
    host.expect_acquire_window_focus_without_raise()
        .times(1)
        .return_const(Some(LEASE));
    host.expect_sleep().times(1).return_const(());
    host.expect_scroll_worker()
        .times(1)
        .return_const(Ok(unverifiable()));
    host.expect_release_focus_lease().times(1).return_const(());
    host.expect_unpark_window().times(1).return_const(());

    // Act
    let result = scroll(&request(None, None, None), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, unverifiable());
}

#[test]
fn test_scroll_parked_cached_element_miss_without_coordinates_skips_focus() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockScrollHost::new();
    parked_expectations(&mut host);
    host.expect_debug_log().times(1).return_const(());
    host.expect_cached_element()
        .with(eq(TARGET_PID), eq(5))
        .times(1)
        .return_const(None);
    host.expect_resolve_screenshot_coordinate().times(0);
    host.expect_text_element_at_point().times(0);
    host.expect_focus_element().times(0);
    host.expect_acquire_window_focus_without_raise()
        .times(1)
        .return_const(Some(LEASE));
    host.expect_sleep().times(1).return_const(());
    host.expect_scroll_worker()
        .times(1)
        .return_const(Ok(unverifiable()));
    host.expect_release_focus_lease().times(1).return_const(());
    host.expect_unpark_window().times(1).return_const(());

    // Act
    let result = scroll(&indexed_request(), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, unverifiable());
}

#[test]
fn test_scroll_parked_coordinate_requires_both_x_and_y() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockScrollHost::new();
    parked_expectations(&mut host);
    host.expect_debug_log().times(1).return_const(());
    host.expect_cached_element().times(0);
    host.expect_resolve_screenshot_coordinate().times(0);
    host.expect_text_element_at_point().times(0);
    host.expect_focus_element().times(0);
    host.expect_acquire_window_focus_without_raise()
        .times(1)
        .return_const(Some(LEASE));
    host.expect_sleep().times(1).return_const(());
    host.expect_scroll_worker()
        .times(1)
        .return_const(Ok(unverifiable()));
    host.expect_release_focus_lease().times(1).return_const(());
    host.expect_unpark_window().times(1).return_const(());

    // Act
    let result = scroll(
        &request(None, Some(12.0), None),
        &host,
        &control(&cancel, &clock),
    );

    // Assert
    assert_eq!(result, unverifiable());
}

#[test]
fn test_scroll_parked_window_pid_zero_uses_resolved_pid_for_lease_and_unpark() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let zero_pid_window = WindowInfo {
        window_id: WINDOW_ID,
        pid: 0,
    };
    let mut host = MockScrollHost::new();
    host.expect_resolve_window()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(zero_pid_window));
    host.expect_window_visible_fraction()
        .times(1)
        .return_const(Some(0.001));
    host.expect_park_window()
        .with(eq(TARGET_PID), eq(WINDOW_ID), eq(zero_pid_window))
        .times(1)
        .return_const(Some(PARK));
    host.expect_debug_log().times(1).return_const(());
    host.expect_cached_element()
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_focus_element().times(1).return_const(());
    host.expect_acquire_window_focus_without_raise()
        .with(eq(TARGET_PID), eq(WINDOW_ID))
        .times(1)
        .return_const(Some(LEASE));
    host.expect_sleep().times(1).return_const(());
    host.expect_scroll_worker()
        .times(1)
        .return_const(Ok(unverifiable()));
    host.expect_release_focus_lease().times(1).return_const(());
    host.expect_unpark_window()
        .with(eq(PARK), eq(TARGET_PID))
        .times(1)
        .return_const(());

    // Act
    let result = scroll(&indexed_request(), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, unverifiable());
}

#[test]
fn test_scroll_parked_without_lease_still_sleeps_scrolls_and_unparks() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockScrollHost::new();
    parked_expectations(&mut host);
    host.expect_debug_log().times(1).return_const(());
    host.expect_cached_element()
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_focus_element().times(1).return_const(());
    host.expect_acquire_window_focus_without_raise()
        .with(eq(TARGET_PID), eq(WINDOW_ID))
        .times(1)
        .return_const(None);
    host.expect_sleep()
        .with(eq(PARK_SETTLE_DELAY))
        .times(1)
        .return_const(());
    host.expect_scroll_worker()
        .times(1)
        .return_const(Ok(unverifiable()));
    host.expect_release_focus_lease().times(0);
    host.expect_unpark_window()
        .with(eq(PARK), eq(TARGET_PID))
        .times(1)
        .return_const(());

    // Act
    let result = scroll(&indexed_request(), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, unverifiable());
}

#[test]
fn test_scroll_parked_worker_error_still_releases_lease_and_unparks() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut sequence = Sequence::new();
    let mut host = MockScrollHost::new();
    host.expect_resolve_window()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(window()));
    host.expect_window_visible_fraction()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(0.001));
    host.expect_park_window()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(PARK));
    host.expect_debug_log()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_cached_element()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(ELEMENT));
    host.expect_focus_element()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_acquire_window_focus_without_raise()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(LEASE));
    host.expect_sleep()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_scroll_worker()
        .with(eq(TARGET_PID), eq(BODY))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Err(PlatformError::Unavailable));
    host.expect_release_focus_lease()
        .with(eq(LEASE))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_unpark_window()
        .with(eq(PARK), eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());

    // Act
    let result = scroll(&indexed_request(), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("platform service unavailable")
    );
}

#[test]
fn test_scroll_parked_cancel_during_sleep_returns_cancelled_and_unparks() {
    // Arrange
    let cancel = Cancellation::new();
    let cancel_from_sleep = cancel.clone();
    let clock = no_clock();
    let mut sequence = Sequence::new();
    let mut host = MockScrollHost::new();
    host.expect_resolve_window()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(window()));
    host.expect_window_visible_fraction()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(0.001));
    host.expect_park_window()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(PARK));
    host.expect_debug_log()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_cached_element()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(ELEMENT));
    host.expect_focus_element()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_acquire_window_focus_without_raise()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(LEASE));
    host.expect_sleep()
        .with(eq(PARK_SETTLE_DELAY))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(move |_| cancel_from_sleep.cancel());
    host.expect_scroll_worker().times(0);
    host.expect_release_focus_lease()
        .with(eq(LEASE))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_unpark_window()
        .with(eq(PARK), eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());

    // Act
    let result = scroll(&indexed_request(), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_scroll_parked_deadline_after_sleep_returns_deadline_and_unparks() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    let mut nows = [Duration::from_secs(1), Duration::from_secs(10)].into_iter();
    clock
        .expect_now()
        .times(2)
        .returning(move || nows.next().unwrap_or(Duration::MAX));
    let mut sequence = Sequence::new();
    let mut host = MockScrollHost::new();
    host.expect_resolve_window()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(window()));
    host.expect_window_visible_fraction()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(0.001));
    host.expect_park_window()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(PARK));
    host.expect_debug_log()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_cached_element()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(ELEMENT));
    host.expect_focus_element()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_acquire_window_focus_without_raise()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(LEASE));
    host.expect_sleep()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_scroll_worker().times(0);
    host.expect_release_focus_lease()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_unpark_window()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    let context = ScrollControl {
        cancel: &cancel,
        clock: &clock,
        deadline: Some(Duration::from_secs(10)),
    };

    // Act
    let result = scroll(&indexed_request(), &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_DEADLINE_EXCEEDED));
}

#[test]
fn test_scroll_cancelled_before_route_returns_cancelled_without_host_calls() {
    // Arrange
    let cancel = Cancellation::new();
    cancel.cancel();
    let clock = no_clock();
    let mut host = MockScrollHost::new();
    host.expect_resolve_window().times(0);
    host.expect_window_visible_fraction().times(0);
    host.expect_park_window().times(0);
    host.expect_debug_log().times(0);
    host.expect_cached_element().times(0);
    host.expect_focus_element().times(0);
    host.expect_acquire_window_focus_without_raise().times(0);
    host.expect_sleep().times(0);
    host.expect_scroll_worker().times(0);
    host.expect_release_focus_lease().times(0);
    host.expect_unpark_window().times(0);

    // Act
    let result = scroll(&indexed_request(), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("cancelled"));
}

#[test]
fn test_scroll_deadline_before_route_returns_deadline_exceeded() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(10));
    let mut host = MockScrollHost::new();
    host.expect_resolve_window().times(0);
    host.expect_scroll_worker().times(0);
    let context = ScrollControl {
        cancel: &cancel,
        clock: &clock,
        deadline: Some(Duration::from_secs(10)),
    };

    // Act
    let result = scroll(&indexed_request(), &host, &context);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_DEADLINE_EXCEEDED));
}

#[test]
fn test_scroll_parked_guard_records_unpark_through_shared_flag() {
    // Arrange: a park guard drops even when the worker returns an error.
    let cancel = Cancellation::new();
    let clock = no_clock();
    let unparks = Arc::new(Mutex::new(Vec::new()));
    let lease_releases = Arc::new(AtomicBool::new(false));
    let unparks_from_drop = Arc::clone(&unparks);
    let releases_from_drop = Arc::clone(&lease_releases);
    let mut host = MockScrollHost::new();
    parked_expectations(&mut host);
    host.expect_debug_log().times(1).return_const(());
    host.expect_cached_element()
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_focus_element().times(1).return_const(());
    host.expect_acquire_window_focus_without_raise()
        .times(1)
        .return_const(Some(LEASE));
    host.expect_sleep().times(1).return_const(());
    host.expect_scroll_worker()
        .times(1)
        .return_const(Err(PlatformError::TimedOut));
    host.expect_release_focus_lease()
        .times(1)
        .returning(move |_| releases_from_drop.store(true, Ordering::SeqCst));
    host.expect_unpark_window()
        .times(1)
        .returning(move |_, pid| {
            if let Ok(mut seen) = unparks_from_drop.lock() {
                seen.push(pid);
            }
        });

    // Act
    let result = scroll(&indexed_request(), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result.error.as_deref(), Some("platform call timed out"));
    assert!(lease_releases.load(Ordering::SeqCst));
    let seen = unparks.lock().map(|seen| seen.clone()).unwrap_or_default();
    assert_eq!(seen, vec![TARGET_PID]);
}

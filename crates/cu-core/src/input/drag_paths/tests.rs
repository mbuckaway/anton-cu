// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `drag_paths` preflight, cursor guard and batch
//! (RE4 RT45).

use std::collections::VecDeque;
use std::time::Duration;

use mockall::predicate::eq;

use crate::clock::{Clock, MockClock};
use crate::input::Cancellation;
use crate::input::burst::{BurstContextPolicy, BurstContextSnapshot};
use crate::platform::{PlatformError, WindowBounds};
use crate::tools::drag_paths::{Args, Path};

use super::{
    ANCHOR_FRESHNESS, AnchorCheck, BurstCheck, BurstCheckRequest, BurstPolicyCheck,
    CURSOR_ABORT_ENV, CURSOR_ABORT_PROVENANCE_ENV, CURSOR_RESAMPLE_DELAY, CursorPoint,
    CursorSample, DragPathsControl, DragPathsRequest, ERROR_BUTTON_IN_WINDOW, ERROR_CANCELLED,
    ERROR_CURSOR_INTRUSION, ERROR_DEADLINE_EXCEEDED, ERROR_HOLD_MS_RANGE, ERROR_PATHS_RANGE,
    ERROR_PERMISSION_DENIED, ERROR_POINT_FINITE, ERROR_POINTS_RANGE, ERROR_STEP_MS_RANGE,
    ERROR_STEPS_RANGE, MID_BATCH_PREFIX, MID_BATCH_SUFFIX, MockBurstCheck, MockDragPathsHost,
    PENDING_WRITE_WITHHELD, SUFFIX_NO_PATHS_POSTED, SUFFIX_REFUSING, SUFFIX_REOBSERVE,
    anchor_is_fresh, cursor_guard_enabled, cursor_intrusion_reason, drag_paths, elapsed_ms,
    mid_batch_message, point_in_window, pre_batch_guard, refusal_message, validate_paths,
};

const TARGET_PID: i32 = 4242;
const WINDOW_ID: u32 = 9;
const WINDOW: WindowBounds = WindowBounds {
    x: 100.0,
    y: 200.0,
    width: 400.0,
    height: 300.0,
};
const CLEAR: CursorPoint = CursorPoint { x: 10.0, y: 10.0 };
const INSIDE: CursorPoint = CursorPoint { x: 150.0, y: 250.0 };

fn path(index: f64) -> Path {
    Path {
        hold_ms: None,
        points: vec![[index, 50.0], [index + 10.0, 60.0]],
        step_ms: None,
        steps: None,
    }
}

fn request(abort: Option<bool>) -> DragPathsRequest {
    DragPathsRequest {
        pid: TARGET_PID,
        window_id: Some(WINDOW_ID),
        screenshot_id: None,
        paths: vec![path(100.0), path(200.0)],
        abort_if_cursor_in_window: abort,
    }
}

fn no_anchor_request() -> DragPathsRequest {
    DragPathsRequest {
        pid: TARGET_PID,
        window_id: None,
        screenshot_id: None,
        paths: vec![path(100.0)],
        abort_if_cursor_in_window: Some(false),
    }
}

fn burst_request() -> BurstCheckRequest {
    BurstCheckRequest {
        pid: TARGET_PID,
        window_id: Some(WINDOW_ID),
        screenshot_id: None,
    }
}

fn burst(has_context: bool) -> MockBurstCheck {
    let mut burst = MockBurstCheck::new();
    burst
        .expect_has_context()
        .with(eq(burst_request()))
        .times(1)
        .return_const(has_context);
    burst
}

fn control<'a>(cancel: &'a Cancellation, clock: &'a dyn Clock) -> DragPathsControl<'a> {
    DragPathsControl {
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

fn fixed_clock(start: Duration, end: Duration) -> MockClock {
    let mut clock = MockClock::new();
    let mut queue = VecDeque::from([start, end]);
    clock
        .expect_now()
        .times(2)
        .returning(move || queue.pop_front().unwrap_or(Duration::MAX));
    clock
}

fn clear_sample() -> CursorSample {
    CursorSample {
        point: CLEAR,
        buttons: 0,
    }
}

fn inside_sample(buttons: u32) -> CursorSample {
    CursorSample {
        point: INSIDE,
        buttons,
    }
}

fn fresh(age: Duration, window_present: bool) -> AnchorCheck {
    AnchorCheck::Fresh {
        age,
        window_present,
    }
}

fn preflight_ok(host: &mut MockDragPathsHost) {
    host.expect_anchor_check()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)), eq(None::<String>))
        .times(1)
        .return_const(fresh(Duration::ZERO, true));
    host.expect_has_pending_editor_write()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(Some(false));
    host.expect_window_frame()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(Some(WINDOW));
}

fn preflight_permissions_ok(host: &mut MockDragPathsHost) {
    host.expect_permissions_granted()
        .times(1)
        .return_const(true);
}

fn guard_samples(host: &mut MockDragPathsHost, samples: Vec<Option<CursorSample>>) {
    let mut queue = VecDeque::from(samples);
    host.expect_cursor_sample()
        .returning(move || queue.pop_front().flatten());
}

fn enable_guard(host: &mut MockDragPathsHost, env: Option<&str>) {
    host.expect_env_value()
        .with(eq(CURSOR_ABORT_ENV))
        .times(1)
        .return_const(env.map(str::to_owned));
}

fn pre_batch_clear(host: &mut MockDragPathsHost) {
    host.expect_cursor_sample()
        .times(2)
        .return_const(Some(clear_sample()));
    host.expect_sleep()
        .with(eq(CURSOR_RESAMPLE_DELAY))
        .times(1)
        .return_const(());
}

#[test]
fn test_drag_paths_validation_covers_every_range_and_finiteness() {
    // Assert: cardinality and per-path prefixes.
    assert_eq!(validate_paths(&[]), Err(ERROR_PATHS_RANGE.to_owned()));
    assert_eq!(validate_paths(&[path(0.0)]), Ok(()));
    assert_eq!(validate_paths(&vec![path(0.0); 500]), Ok(()));
    assert_eq!(
        validate_paths(&vec![path(0.0); 501]),
        Err(ERROR_PATHS_RANGE.to_owned())
    );
    let one_point = Path {
        points: vec![[1.0, 2.0]],
        ..path(0.0)
    };
    assert_eq!(
        validate_paths(&[one_point]),
        Err(format!("paths[0]: {ERROR_POINTS_RANGE}"))
    );
    let too_many = Path {
        points: vec![[1.0, 2.0]; 1025],
        ..path(0.0)
    };
    assert_eq!(
        validate_paths(&[too_many]),
        Err(format!("paths[0]: {ERROR_POINTS_RANGE}"))
    );
    let max_points = Path {
        points: vec![[1.0, 2.0]; 1024],
        ..path(0.0)
    };
    assert_eq!(validate_paths(&[max_points]), Ok(()));
    let nan_x = Path {
        points: vec![[f64::NAN, 1.0], [2.0, 3.0]],
        ..path(0.0)
    };
    let inf_y = Path {
        points: vec![[1.0, 2.0], [3.0, f64::INFINITY]],
        ..path(0.0)
    };
    assert_eq!(
        validate_paths(&[path(0.0), nan_x]),
        Err(format!("paths[1]: {ERROR_POINT_FINITE}"))
    );
    assert_eq!(
        validate_paths(&[inf_y]),
        Err(format!("paths[0]: {ERROR_POINT_FINITE}"))
    );
    let hold_low = Path {
        hold_ms: Some(-1),
        ..path(0.0)
    };
    let hold_high = Path {
        hold_ms: Some(1001),
        ..path(0.0)
    };
    assert_eq!(
        validate_paths(&[hold_low]),
        Err(format!("paths[0]: {ERROR_HOLD_MS_RANGE}"))
    );
    assert_eq!(
        validate_paths(&[hold_high]),
        Err(format!("paths[0]: {ERROR_HOLD_MS_RANGE}"))
    );
    let step_low = Path {
        step_ms: Some(-1),
        ..path(0.0)
    };
    let step_high = Path {
        step_ms: Some(101),
        ..path(0.0)
    };
    assert_eq!(
        validate_paths(&[step_low]),
        Err(format!("paths[0]: {ERROR_STEP_MS_RANGE}"))
    );
    assert_eq!(
        validate_paths(&[step_high]),
        Err(format!("paths[0]: {ERROR_STEP_MS_RANGE}"))
    );
    let steps_low = Path {
        steps: Some(0),
        ..path(0.0)
    };
    let steps_high = Path {
        steps: Some(501),
        ..path(0.0)
    };
    assert_eq!(
        validate_paths(&[steps_low]),
        Err(format!("paths[0]: {ERROR_STEPS_RANGE}"))
    );
    assert_eq!(
        validate_paths(&[steps_high]),
        Err(format!("paths[0]: {ERROR_STEPS_RANGE}"))
    );
    let edges = Path {
        hold_ms: Some(0),
        points: vec![[0.0, 0.0], [1.0, 1.0]],
        step_ms: Some(100),
        steps: Some(1),
    };
    assert_eq!(validate_paths(&[edges]), Ok(()));
    let other_edges = Path {
        hold_ms: Some(1000),
        points: vec![[0.0, 0.0], [1.0, 1.0]],
        step_ms: Some(0),
        steps: Some(500),
    };
    assert_eq!(validate_paths(&[other_edges]), Ok(()));
}

#[test]
fn test_drag_paths_from_args_copies_fields_and_needs_anchor() {
    // Arrange
    let args = Args {
        abort_if_cursor_in_window: Some(true),
        app: Some("Example".to_owned()),
        paths: vec![path(10.0)],
        pid: Some(7),
        screenshot_id: Some("shot-1".to_owned()),
        window_id: Some(WINDOW_ID),
    };

    // Act
    let request = DragPathsRequest::from_args(TARGET_PID, args);

    // Assert
    assert_eq!(request.pid, TARGET_PID);
    assert_eq!(request.window_id, Some(WINDOW_ID));
    assert_eq!(request.screenshot_id.as_deref(), Some("shot-1"));
    assert_eq!(request.paths, vec![path(10.0)]);
    assert_eq!(request.abort_if_cursor_in_window, Some(true));
    assert!(request.needs_anchor());
    assert!(!no_anchor_request().needs_anchor());
}

#[test]
fn test_drag_paths_guard_helpers_cover_boundaries() {
    // Assert: freshness, dwell and environment literals.
    assert_eq!(ANCHOR_FRESHNESS, Duration::from_secs(2));
    assert_eq!(CURSOR_RESAMPLE_DELAY, Duration::from_millis(100));
    assert!(anchor_is_fresh(Duration::from_millis(2000)));
    assert!(!anchor_is_fresh(Duration::from_millis(2001)));
    assert_eq!(CURSOR_ABORT_ENV, "ANTON_CU_DRAG_PATHS_CURSOR_ABORT");
    assert_eq!(
        CURSOR_ABORT_PROVENANCE_ENV,
        "KIMI_CU_DRAG_PATHS_CURSOR_ABORT"
    );
    assert!(cursor_guard_enabled(None, None));
    assert!(cursor_guard_enabled(None, Some("0x")));
    assert!(!cursor_guard_enabled(None, Some("0")));
    assert!(cursor_guard_enabled(Some(true), Some("0")));
    assert!(!cursor_guard_enabled(Some(false), None));
    assert!(point_in_window(CursorPoint { x: 100.0, y: 200.0 }, &WINDOW));
    assert!(!point_in_window(
        CursorPoint { x: 500.0, y: 200.0 },
        &WINDOW
    ));
    assert!(!point_in_window(
        CursorPoint { x: 100.0, y: 500.0 },
        &WINDOW
    ));
    assert!(!point_in_window(CursorPoint { x: 99.9, y: 200.0 }, &WINDOW));
    assert!(point_in_window(CursorPoint { x: 499.9, y: 499.9 }, &WINDOW));
    assert_eq!(cursor_intrusion_reason(None, &WINDOW), None);
    assert_eq!(
        cursor_intrusion_reason(Some(&inside_sample(1)), &WINDOW),
        Some(ERROR_BUTTON_IN_WINDOW)
    );
    assert_eq!(
        cursor_intrusion_reason(Some(&inside_sample(0)), &WINDOW),
        Some(ERROR_CURSOR_INTRUSION)
    );
    assert_eq!(
        cursor_intrusion_reason(Some(&clear_sample()), &WINDOW),
        None
    );
    assert_eq!(
        refusal_message(ERROR_BUTTON_IN_WINDOW),
        format!("{ERROR_BUTTON_IN_WINDOW}{SUFFIX_REFUSING}")
    );
    assert_eq!(
        mid_batch_message(ERROR_CURSOR_INTRUSION, 0),
        format!("{ERROR_CURSOR_INTRUSION}{SUFFIX_NO_PATHS_POSTED}")
    );
    assert_eq!(
        mid_batch_message(ERROR_CURSOR_INTRUSION, 2),
        format!("{ERROR_CURSOR_INTRUSION}{MID_BATCH_PREFIX}2{MID_BATCH_SUFFIX}")
    );
    assert_eq!(PENDING_WRITE_WITHHELD.len(), 342);
}

#[test]
fn test_drag_paths_elapsed_ms_converts_elapsed_span() {
    // Arrange
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(105));

    // Act
    let elapsed = elapsed_ms(&clock, Duration::from_millis(10));

    // Assert
    assert_eq!(elapsed, 95);
}

#[test]
fn test_drag_paths_success_with_guard_clear_folds_result() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = fixed_clock(Duration::from_millis(100), Duration::from_millis(142));
    let mut host = MockDragPathsHost::new();
    enable_guard(&mut host, None);
    preflight_permissions_ok(&mut host);
    preflight_ok(&mut host);
    pre_batch_clear(&mut host);
    host.expect_cursor_sample()
        .times(1)
        .return_const(Some(clear_sample()));
    host.expect_begin_activation()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(true);
    host.expect_deliver_stroke()
        .with(eq(TARGET_PID), eq(path(100.0)))
        .times(1)
        .return_const(Ok(()));
    host.expect_deliver_stroke()
        .with(eq(TARGET_PID), eq(path(200.0)))
        .times(1)
        .return_const(Ok(()));
    host.expect_end_activation()
        .with(eq(TARGET_PID), eq(true))
        .times(1)
        .return_const(());
    let burst = burst(false);

    // Act
    let result = drag_paths(&request(None), &host, &burst, &control(&cancel, &clock));

    // Assert
    assert!(result.ok);
    assert_eq!(result.error, None);
    assert_eq!(result.results, Some(vec![true, true]));
    assert_eq!(result.delivered, Some(2));
    assert_eq!(result.total, Some(2));
    assert_eq!(result.ms, Some(42));
    assert_eq!(result.cursor_in_window, Some(false));
}

#[test]
fn test_drag_paths_guard_disabled_by_flag_and_env_skips_sampling() {
    // Arrange: explicit false skips the env lookup.
    let cancel = Cancellation::new();
    let clock = fixed_clock(Duration::ZERO, Duration::from_millis(1));
    let mut flag_host = MockDragPathsHost::new();
    flag_host.expect_env_value().times(0);
    preflight_permissions_ok(&mut flag_host);
    preflight_ok(&mut flag_host);
    flag_host.expect_cursor_sample().times(0);
    flag_host
        .expect_begin_activation()
        .times(1)
        .return_const(false);
    flag_host
        .expect_deliver_stroke()
        .times(2)
        .return_const(Ok(()));
    flag_host
        .expect_end_activation()
        .with(eq(TARGET_PID), eq(false))
        .times(1)
        .return_const(());
    let burst_flag = burst(false);

    // Act
    let flagged = drag_paths(
        &request(Some(false)),
        &flag_host,
        &burst_flag,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(flagged.ok);
    assert_eq!(flagged.cursor_in_window, None);

    // Arrange: env "0" disables the default guard.
    let cancel_env = Cancellation::new();
    let clock_env = fixed_clock(Duration::ZERO, Duration::from_millis(1));
    let mut env_host = MockDragPathsHost::new();
    enable_guard(&mut env_host, Some("0"));
    preflight_permissions_ok(&mut env_host);
    preflight_ok(&mut env_host);
    env_host.expect_cursor_sample().times(0);
    env_host
        .expect_begin_activation()
        .times(1)
        .return_const(true);
    env_host
        .expect_deliver_stroke()
        .times(2)
        .return_const(Ok(()));
    env_host.expect_end_activation().times(1).return_const(());
    let burst_env = burst(false);

    // Act
    let env_off = drag_paths(
        &request(None),
        &env_host,
        &burst_env,
        &control(&cancel_env, &clock_env),
    );

    // Assert
    assert!(env_off.ok);
    assert_eq!(env_off.cursor_in_window, None);
}

#[test]
fn test_drag_paths_pre_batch_guard_refuses_button_and_dwell_intrusion() {
    // Arrange: button down inside refuses immediately with no sleep.
    let cancel = Cancellation::new();
    let clock = fixed_clock(Duration::from_millis(100), Duration::from_millis(105));
    let mut button_host = MockDragPathsHost::new();
    enable_guard(&mut button_host, None);
    preflight_permissions_ok(&mut button_host);
    preflight_ok(&mut button_host);
    button_host
        .expect_cursor_sample()
        .times(1)
        .return_const(Some(inside_sample(1)));
    button_host.expect_sleep().times(0);
    button_host.expect_begin_activation().times(0);
    let burst_button = burst(false);

    // Act
    let button = drag_paths(
        &request(None),
        &button_host,
        &burst_button,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!button.ok);
    assert_eq!(
        button.error.as_deref(),
        Some(format!("{ERROR_BUTTON_IN_WINDOW}{SUFFIX_REFUSING}").as_str())
    );
    assert_eq!(button.ms, Some(5));
    assert_eq!(button.cursor_in_window, Some(true));
    assert_eq!(button.results, Some(vec![false, false]));

    // Arrange: cursor enters during the dwell.
    let cancel_dwell = Cancellation::new();
    let clock_dwell = fixed_clock(Duration::from_millis(100), Duration::from_millis(200));
    let mut dwell_host = MockDragPathsHost::new();
    enable_guard(&mut dwell_host, None);
    preflight_permissions_ok(&mut dwell_host);
    preflight_ok(&mut dwell_host);
    guard_samples(
        &mut dwell_host,
        vec![Some(clear_sample()), Some(inside_sample(0))],
    );
    dwell_host
        .expect_sleep()
        .with(eq(CURSOR_RESAMPLE_DELAY))
        .times(1)
        .return_const(());
    let burst_dwell = burst(false);

    // Act
    let dwell = drag_paths(
        &request(None),
        &dwell_host,
        &burst_dwell,
        &control(&cancel_dwell, &clock_dwell),
    );

    // Assert
    assert!(!dwell.ok);
    assert_eq!(
        dwell.error.as_deref(),
        Some(format!("{ERROR_CURSOR_INTRUSION}{SUFFIX_REFUSING}").as_str())
    );
    assert_eq!(dwell.ms, Some(100));

    // Arrange: a button pressed during the dwell still refuses.
    let mut queue = VecDeque::from(vec![
        Some(CursorSample {
            point: CLEAR,
            buttons: 1,
        }),
        Some(CursorSample {
            point: INSIDE,
            buttons: 1,
        }),
    ]);
    let mut button_outside = MockDragPathsHost::new();
    button_outside
        .expect_cursor_sample()
        .times(2)
        .returning(move || queue.pop_front().flatten());
    button_outside.expect_sleep().times(1).return_const(());

    // Act
    let refusal = pre_batch_guard(&button_outside, &WINDOW);

    // Assert
    assert_eq!(refusal, Some(ERROR_BUTTON_IN_WINDOW));
}

#[test]
fn test_drag_paths_pre_batch_guard_none_samples_proceed() {
    // Arrange
    let mut host = MockDragPathsHost::new();
    guard_samples(&mut host, vec![None, None]);
    host.expect_sleep().times(1).return_const(());

    // Act
    let refusal = pre_batch_guard(&host, &WINDOW);

    // Assert
    assert_eq!(refusal, None);
}

#[test]
fn test_drag_paths_preflight_refuses_missing_and_stale_anchors() {
    // Arrange: missing anchor with screenshot id.
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut missing_host = MockDragPathsHost::new();
    missing_host
        .expect_permissions_granted()
        .times(1)
        .return_const(true);
    missing_host
        .expect_anchor_check()
        .with(
            eq(TARGET_PID),
            eq(Some(WINDOW_ID)),
            eq(Some("shot-1".to_owned())),
        )
        .times(1)
        .return_const(AnchorCheck::Missing);
    let mut burst_check = MockBurstCheck::new();
    burst_check
        .expect_has_context()
        .with(eq(BurstCheckRequest {
            pid: TARGET_PID,
            window_id: Some(WINDOW_ID),
            screenshot_id: Some("shot-1".to_owned()),
        }))
        .times(1)
        .return_const(false);
    let mut with_screenshot = request(Some(false));
    with_screenshot.screenshot_id = Some("shot-1".to_owned());

    // Act
    let missing = drag_paths(
        &with_screenshot,
        &missing_host,
        &burst_check,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!missing.ok);
    assert_eq!(
        missing.error.as_deref(),
        Some("screenshot_id shot-1 is stale; call get_app_state again")
    );

    // Arrange: missing anchor with window id only.
    let mut missing_window_host = MockDragPathsHost::new();
    missing_window_host
        .expect_permissions_granted()
        .times(1)
        .return_const(true);
    missing_window_host
        .expect_anchor_check()
        .times(1)
        .return_const(AnchorCheck::Missing);
    let burst_missing_window = burst(false);

    // Act
    let missing_window = drag_paths(
        &request(Some(false)),
        &missing_window_host,
        &burst_missing_window,
        &control(&cancel, &clock),
    );

    // Assert
    assert_eq!(
        missing_window.error.as_deref(),
        Some("window_id 9 is no longer available \u{2014} call get_app_state again")
    );

    // Arrange: stale anchor with the window gone.
    let mut gone_host = MockDragPathsHost::new();
    gone_host
        .expect_permissions_granted()
        .times(1)
        .return_const(true);
    gone_host
        .expect_anchor_check()
        .times(1)
        .return_const(fresh(Duration::from_millis(2001), false));
    gone_host
        .expect_clear_anchor()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(Ok(()));
    let burst_gone = burst(false);

    // Act
    let gone = drag_paths(
        &request(Some(false)),
        &gone_host,
        &burst_gone,
        &control(&cancel, &clock),
    );

    // Assert
    assert_eq!(
        gone.error.as_deref(),
        Some("window_id 9 is no longer available \u{2014} call get_app_state again")
    );

    // Arrange: stale anchor with the window moved.
    let mut moved_host = MockDragPathsHost::new();
    moved_host
        .expect_permissions_granted()
        .times(1)
        .return_const(true);
    moved_host
        .expect_anchor_check()
        .times(1)
        .return_const(fresh(Duration::from_millis(2001), true));
    moved_host
        .expect_clear_anchor()
        .times(1)
        .return_const(Ok(()));
    let burst_moved = burst(false);

    // Act
    let moved = drag_paths(
        &request(Some(false)),
        &moved_host,
        &burst_moved,
        &control(&cancel, &clock),
    );

    // Assert
    assert_eq!(
        moved.error.as_deref(),
        Some("window_id 9 moved or resized since its screenshot \u{2014} call get_app_state again")
    );
}

#[test]
fn test_drag_paths_preflight_permission_burst_pending_and_window() {
    // Arrange: no burst context and no permission refuses.
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut denied_burst = MockBurstCheck::new();
    denied_burst
        .expect_has_context()
        .times(1)
        .return_const(false);
    let mut denied = MockDragPathsHost::new();
    denied
        .expect_permissions_granted()
        .times(1)
        .return_const(false);
    denied.expect_anchor_check().times(0);

    // Act
    let permission = drag_paths(
        &request(Some(false)),
        &denied,
        &denied_burst,
        &control(&cancel, &clock),
    );

    // Assert
    assert_eq!(permission.error.as_deref(), Some(ERROR_PERMISSION_DENIED));

    // Arrange: burst context allows the missing permission gate.
    let cancel_burst = Cancellation::new();
    let clock_burst = fixed_clock(Duration::ZERO, Duration::from_millis(1));
    let mut burst_host = MockDragPathsHost::new();
    burst_host.expect_permissions_granted().times(0);
    preflight_ok(&mut burst_host);
    burst_host
        .expect_begin_activation()
        .times(1)
        .return_const(true);
    burst_host
        .expect_deliver_stroke()
        .times(2)
        .return_const(Ok(()));
    burst_host.expect_end_activation().times(1).return_const(());
    let burst_true = burst(true);

    // Act
    let allowed = drag_paths(
        &request(Some(false)),
        &burst_host,
        &burst_true,
        &control(&cancel_burst, &clock_burst),
    );

    // Assert
    assert!(allowed.ok);

    // Arrange: pending editor write refuses before window lookup.
    let cancel_pending = Cancellation::new();
    let mut pending_host = MockDragPathsHost::new();
    pending_host
        .expect_permissions_granted()
        .times(1)
        .return_const(true);
    pending_host
        .expect_anchor_check()
        .times(1)
        .return_const(fresh(Duration::ZERO, true));
    pending_host
        .expect_has_pending_editor_write()
        .times(1)
        .return_const(Some(true));
    pending_host.expect_window_frame().times(0);
    let burst_pending = burst(false);

    // Act
    let pending = drag_paths(
        &request(Some(false)),
        &pending_host,
        &burst_pending,
        &control(&cancel_pending, &clock),
    );

    // Assert
    assert_eq!(pending.error.as_deref(), Some(PENDING_WRITE_WITHHELD));

    // Arrange: missing window frame refuses after pending check.
    let cancel_window = Cancellation::new();
    let mut window_host = MockDragPathsHost::new();
    window_host
        .expect_permissions_granted()
        .times(1)
        .return_const(true);
    window_host
        .expect_anchor_check()
        .times(1)
        .return_const(fresh(Duration::ZERO, true));
    window_host
        .expect_has_pending_editor_write()
        .times(1)
        .return_const(Some(false));
    window_host
        .expect_window_frame()
        .times(1)
        .return_const(None);
    let burst_window = burst(false);

    // Act
    let window = drag_paths(
        &request(Some(false)),
        &window_host,
        &burst_window,
        &control(&cancel_window, &clock),
    );

    // Assert
    assert_eq!(
        window.error.as_deref(),
        Some("window_id 9 is no longer available \u{2014} call get_app_state again")
    );

    // Arrange: no explicit anchor skips the anchor check.
    let cancel_none = Cancellation::new();
    let clock_none = fixed_clock(Duration::ZERO, Duration::from_millis(1));
    let mut none_host = MockDragPathsHost::new();
    none_host
        .expect_permissions_granted()
        .times(1)
        .return_const(true);
    none_host.expect_anchor_check().times(0);
    none_host
        .expect_has_pending_editor_write()
        .with(eq(TARGET_PID), eq(None))
        .times(1)
        .return_const(Some(false));
    none_host
        .expect_window_frame()
        .with(eq(TARGET_PID), eq(None))
        .times(1)
        .return_const(Some(WINDOW));
    none_host
        .expect_begin_activation()
        .times(1)
        .return_const(true);
    none_host
        .expect_deliver_stroke()
        .times(1)
        .return_const(Ok(()));
    none_host.expect_end_activation().times(1).return_const(());
    let mut none_burst = MockBurstCheck::new();
    none_burst
        .expect_has_context()
        .with(eq(BurstCheckRequest {
            pid: TARGET_PID,
            window_id: None,
            screenshot_id: None,
        }))
        .times(1)
        .return_const(false);

    // Act
    let no_anchor = drag_paths(
        &no_anchor_request(),
        &none_host,
        &none_burst,
        &control(&cancel_none, &clock_none),
    );

    // Assert
    assert!(no_anchor.ok);
    assert_eq!(no_anchor.total, Some(1));
}

#[test]
fn test_drag_paths_batch_abort_partial_and_cancel_paths() {
    // Arrange: first stroke fails, then a mid-batch intrusion with zero
    // delivered uses the no-paths-posted suffix.
    let cancel_zero = Cancellation::new();
    let clock_zero = fixed_clock(Duration::ZERO, Duration::from_millis(10));
    let mut zero_host = MockDragPathsHost::new();
    enable_guard(&mut zero_host, None);
    preflight_permissions_ok(&mut zero_host);
    preflight_ok(&mut zero_host);
    guard_samples(
        &mut zero_host,
        vec![
            Some(clear_sample()),
            Some(clear_sample()),
            Some(inside_sample(0)),
        ],
    );
    zero_host
        .expect_sleep()
        .with(eq(CURSOR_RESAMPLE_DELAY))
        .times(1)
        .return_const(());
    zero_host
        .expect_begin_activation()
        .times(1)
        .return_const(true);
    zero_host
        .expect_deliver_stroke()
        .with(eq(TARGET_PID), eq(path(100.0)))
        .times(1)
        .return_const(Err(PlatformError::Unavailable));
    zero_host
        .expect_deliver_stroke()
        .with(eq(TARGET_PID), eq(path(200.0)))
        .times(0);
    zero_host.expect_end_activation().times(1).return_const(());
    let burst_zero = burst(false);

    // Act
    let zero = drag_paths(
        &request(None),
        &zero_host,
        &burst_zero,
        &control(&cancel_zero, &clock_zero),
    );

    // Assert
    assert!(!zero.ok);
    assert_eq!(zero.results, Some(vec![false, false]));
    assert_eq!(zero.delivered, Some(0));
    assert_eq!(
        zero.error.as_deref(),
        Some(format!("{ERROR_CURSOR_INTRUSION}{SUFFIX_NO_PATHS_POSTED}").as_str())
    );

    // Arrange: mid-batch abort after one delivered keeps the true entry and
    // marks the rest false.
    let cancel_mid = Cancellation::new();
    let clock_mid = fixed_clock(Duration::ZERO, Duration::from_millis(20));
    let mut mid_host = MockDragPathsHost::new();
    enable_guard(&mut mid_host, None);
    preflight_permissions_ok(&mut mid_host);
    preflight_ok(&mut mid_host);
    guard_samples(
        &mut mid_host,
        vec![
            Some(clear_sample()),
            Some(clear_sample()),
            Some(inside_sample(0)),
        ],
    );
    mid_host.expect_sleep().times(1).return_const(());
    mid_host
        .expect_begin_activation()
        .times(1)
        .return_const(true);
    mid_host
        .expect_deliver_stroke()
        .with(eq(TARGET_PID), eq(path(100.0)))
        .times(1)
        .return_const(Ok(()));
    mid_host.expect_deliver_stroke().times(0);
    mid_host.expect_end_activation().times(1).return_const(());
    let burst_mid = burst(false);

    // Act
    let mid = drag_paths(
        &request(None),
        &mid_host,
        &burst_mid,
        &control(&cancel_mid, &clock_mid),
    );

    // Assert
    assert!(!mid.ok);
    assert_eq!(mid.results, Some(vec![true, false]));
    assert_eq!(mid.delivered, Some(1));
    assert_eq!(mid.total, Some(2));
    assert_eq!(
        mid.error.as_deref(),
        Some(format!("{ERROR_CURSOR_INTRUSION}{MID_BATCH_PREFIX}1{MID_BATCH_SUFFIX}").as_str())
    );

    // Arrange: a failed stroke alone reports partial delivery.
    let cancel_partial = Cancellation::new();
    let clock_partial = fixed_clock(Duration::ZERO, Duration::from_millis(3));
    let mut partial_host = MockDragPathsHost::new();
    preflight_permissions_ok(&mut partial_host);
    preflight_ok(&mut partial_host);
    partial_host.expect_env_value().times(0);
    partial_host
        .expect_begin_activation()
        .times(1)
        .return_const(true);
    partial_host
        .expect_deliver_stroke()
        .with(eq(TARGET_PID), eq(path(100.0)))
        .times(1)
        .return_const(Ok(()));
    partial_host
        .expect_deliver_stroke()
        .with(eq(TARGET_PID), eq(path(200.0)))
        .times(1)
        .return_const(Err(PlatformError::Denied));
    partial_host
        .expect_end_activation()
        .times(1)
        .return_const(());
    let burst_partial = burst(false);

    // Act
    let partial = drag_paths(
        &request(Some(false)),
        &partial_host,
        &burst_partial,
        &control(&cancel_partial, &clock_partial),
    );

    // Assert
    assert!(!partial.ok);
    assert_eq!(partial.results, Some(vec![true, false]));
    assert_eq!(partial.delivered, Some(1));
    assert_eq!(
        partial.error.as_deref(),
        Some(format!("1/2{SUFFIX_REOBSERVE}").as_str())
    );

    // Arrange: cancellation between strokes keeps the posted stroke and stops.
    let cancel_mid_flag = Cancellation::new();
    let cancel_after_first = cancel_mid_flag.clone();
    let clock_cancel = fixed_clock(Duration::ZERO, Duration::from_millis(7));
    let mut cancel_host = MockDragPathsHost::new();
    preflight_permissions_ok(&mut cancel_host);
    preflight_ok(&mut cancel_host);
    cancel_host.expect_env_value().times(0);
    cancel_host
        .expect_begin_activation()
        .times(1)
        .return_const(true);
    cancel_host
        .expect_deliver_stroke()
        .with(eq(TARGET_PID), eq(path(100.0)))
        .times(1)
        .returning(move |_, _| {
            cancel_after_first.cancel();
            Ok(())
        });
    cancel_host.expect_deliver_stroke().times(0);
    cancel_host
        .expect_end_activation()
        .times(1)
        .return_const(());
    let burst_cancel = burst(false);

    // Act
    let cancel_request = request(Some(false));
    let cancelled = drag_paths(
        &cancel_request,
        &cancel_host,
        &burst_cancel,
        &control(&cancel_mid_flag, &clock_cancel),
    );

    // Assert
    assert!(!cancelled.ok);
    assert_eq!(cancelled.error.as_deref(), Some(ERROR_CANCELLED));
    assert_eq!(cancelled.results, Some(vec![true, false]));
    assert_eq!(cancelled.delivered, Some(1));
    assert_eq!(cancelled.ms, Some(7));
}

#[test]
fn test_drag_paths_deadline_stops_before_burst_and_between_strokes() {
    // Arrange: deadline already passed before validation.
    let cancel = Cancellation::new();
    let mut passed_clock = MockClock::new();
    passed_clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_secs(10));
    let host = MockDragPathsHost::new();
    let burst_stop = MockBurstCheck::new();
    let passed_control = DragPathsControl {
        cancel: &cancel,
        clock: &passed_clock,
        deadline: Some(Duration::from_secs(10)),
    };

    // Act
    let passed = drag_paths(&request(None), &host, &burst_stop, &passed_control);

    // Assert
    assert_eq!(passed.error.as_deref(), Some(ERROR_DEADLINE_EXCEEDED));

    // Arrange: deadline passes before the second stroke.
    let cancel_mid = Cancellation::new();
    let mut mid_clock = MockClock::new();
    let mut queue = VecDeque::from([
        Duration::ZERO,
        Duration::ZERO,
        Duration::from_secs(1),
        Duration::from_secs(10),
        Duration::from_secs(10),
    ]);
    mid_clock
        .expect_now()
        .times(5)
        .returning(move || queue.pop_front().unwrap_or(Duration::MAX));
    let mut host_mid = MockDragPathsHost::new();
    preflight_permissions_ok(&mut host_mid);
    preflight_ok(&mut host_mid);
    host_mid.expect_env_value().times(0);
    host_mid
        .expect_begin_activation()
        .times(1)
        .return_const(true);
    host_mid
        .expect_deliver_stroke()
        .with(eq(TARGET_PID), eq(path(100.0)))
        .times(1)
        .return_const(Ok(()));
    host_mid.expect_deliver_stroke().times(0);
    host_mid.expect_end_activation().times(1).return_const(());
    let burst_mid = burst(false);
    let mid_control = DragPathsControl {
        cancel: &cancel_mid,
        clock: &mid_clock,
        deadline: Some(Duration::from_secs(5)),
    };

    // Act
    let mid = drag_paths(&request(Some(false)), &host_mid, &burst_mid, &mid_control);

    // Assert
    assert!(!mid.ok);
    assert_eq!(mid.error.as_deref(), Some(ERROR_DEADLINE_EXCEEDED));
    assert_eq!(mid.results, Some(vec![true, false]));
    assert_eq!(mid.ms, Some(10_000));
}

#[test]
fn test_drag_paths_guard_boundary_edges_decide_intrusion() {
    // Arrange: the minimum edges are inside and the maximum edges outside.
    let min_edge = CursorSample {
        point: CursorPoint { x: 100.0, y: 200.0 },
        buttons: 0,
    };
    let max_edge = CursorSample {
        point: CursorPoint { x: 500.0, y: 500.0 },
        buttons: 0,
    };

    // Act / Assert
    assert_eq!(
        cursor_intrusion_reason(Some(&min_edge), &WINDOW),
        Some(ERROR_CURSOR_INTRUSION)
    );
    assert_eq!(cursor_intrusion_reason(Some(&max_edge), &WINDOW), None);

    // Arrange: one sample at the maximum edge during the dwell proceeds.
    let mut queue = VecDeque::from(vec![Some(clear_sample()), Some(max_edge)]);
    let mut host = MockDragPathsHost::new();
    host.expect_cursor_sample()
        .times(2)
        .returning(move || queue.pop_front().flatten());
    host.expect_sleep().times(1).return_const(());

    // Act
    let refusal = pre_batch_guard(&host, &WINDOW);

    // Assert
    assert_eq!(refusal, None);
}

fn burst_policy_snapshot() -> BurstContextSnapshot {
    BurstContextSnapshot {
        pid: TARGET_PID,
        window_id: i64::from(WINDOW_ID),
        observation_context: "shot-1".to_owned(),
        refreshed_at: Duration::from_millis(100),
        anchor_generation: 0,
        frame: WINDOW,
    }
}

fn burst_policy_request() -> BurstCheckRequest {
    BurstCheckRequest {
        pid: TARGET_PID,
        window_id: Some(WINDOW_ID),
        screenshot_id: Some("shot-1".to_owned()),
    }
}

#[test]
fn test_drag_paths_burst_policy_new_reads_ttl_env_without_context() {
    // Arrange
    let mut host = MockDragPathsHost::new();
    host.expect_env_value()
        .with(eq(crate::input::burst::TTL_ENV))
        .times(1)
        .return_const(Some("250".to_owned()));
    host.expect_window_frame()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(Some(WINDOW));
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(500));
    let check = BurstPolicyCheck::new(&host, &clock);

    // Act
    let has_context = check.has_context(&burst_request());

    // Assert
    assert_eq!(check.policy().ttl_milliseconds(), 250);
    assert!(!has_context);
    assert_eq!(check.cached(), None);
}

#[test]
fn test_drag_paths_burst_policy_matching_context_reuses_and_refreshes() {
    // Arrange
    let mut host = MockDragPathsHost::new();
    host.expect_window_frame()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(Some(WINDOW));
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(500));
    let check = BurstPolicyCheck::with_policy(
        &host,
        &clock,
        BurstContextPolicy::new(2000),
        Some(burst_policy_snapshot()),
    );

    // Act
    let has_context = check.has_context(&burst_policy_request());

    // Assert
    assert!(has_context);
    assert_eq!(
        check.cached(),
        Some(BurstContextSnapshot {
            refreshed_at: Duration::from_millis(500),
            ..burst_policy_snapshot()
        })
    );
}

#[test]
fn test_drag_paths_burst_policy_expired_context_invalidates() {
    // Arrange
    let mut host = MockDragPathsHost::new();
    host.expect_window_frame()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(Some(WINDOW));
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(2_100));
    let check = BurstPolicyCheck::with_policy(
        &host,
        &clock,
        BurstContextPolicy::new(2000),
        Some(burst_policy_snapshot()),
    );

    // Act
    let has_context = check.has_context(&burst_policy_request());

    // Assert
    assert!(!has_context);
    assert_eq!(check.cached(), None);
}

#[test]
fn test_drag_paths_burst_policy_missing_window_probe_invalidates() {
    // Arrange
    let mut host = MockDragPathsHost::new();
    host.expect_window_frame()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(None);
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(500));
    let check = BurstPolicyCheck::with_policy(
        &host,
        &clock,
        BurstContextPolicy::new(2000),
        Some(burst_policy_snapshot()),
    );

    // Act
    let has_context = check.has_context(&burst_policy_request());

    // Assert
    assert!(!has_context);
    assert_eq!(check.cached(), None);
}

#[test]
fn test_drag_paths_burst_policy_disabled_ttl_leaves_cache_valid() {
    // Arrange
    let mut host = MockDragPathsHost::new();
    host.expect_window_frame()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(Some(WINDOW));
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(2_100));
    let check = BurstPolicyCheck::with_policy(
        &host,
        &clock,
        BurstContextPolicy::new(0),
        Some(burst_policy_snapshot()),
    );

    // Act
    let has_context = check.has_context(&burst_policy_request());

    // Assert
    assert!(!has_context);
    assert_eq!(check.cached(), Some(burst_policy_snapshot()));
}

#[test]
fn test_drag_paths_burst_policy_request_without_anchor_has_no_context() {
    // Arrange
    let mut host = MockDragPathsHost::new();
    host.expect_window_frame()
        .with(eq(TARGET_PID), eq(None::<u32>))
        .times(1)
        .return_const(Some(WINDOW));
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(500));
    let check = BurstPolicyCheck::with_policy(&host, &clock, BurstContextPolicy::new(2000), None);
    let request = BurstCheckRequest {
        pid: TARGET_PID,
        window_id: None,
        screenshot_id: None,
    };

    // Act
    let has_context = check.has_context(&request);

    // Assert
    assert!(!has_context);
    assert_eq!(check.cached(), None);
}

#[test]
fn test_drag_paths_result_success_serializes_ok_and_recovered_fields()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let success = super::Result::success(vec![true, true], 42, Some(false));
    assert_eq!(
        serde_json::to_value(&success)?,
        serde_json::json!({
            "ok": true,
            "error": null,
            "results": [true, true],
            "delivered": 2,
            "total": 2,
            "ms": 42,
            "cursor_in_window": false,
        })
    );
    Ok(())
}

#[test]
fn test_drag_paths_result_omits_absent_cursor_in_window()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let success = super::Result::success(vec![true], 0, None);
    assert_eq!(
        serde_json::to_value(&success)?,
        serde_json::json!({
            "ok": true,
            "error": null,
            "results": [true],
            "delivered": 1,
            "total": 1,
            "ms": 0,
        })
    );
    Ok(())
}

#[test]
fn test_drag_paths_result_failure_replicates_false_results()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let failure = super::Result::failure("bad", 3, 7, Some(true));
    assert_eq!(
        serde_json::to_value(&failure)?,
        serde_json::json!({
            "ok": false,
            "error": "bad",
            "results": [false, false, false],
            "delivered": 0,
            "total": 3,
            "ms": 7,
            "cursor_in_window": true,
        })
    );
    Ok(())
}

#[test]
fn test_drag_paths_result_from_results_pads_and_counts_delivered()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let partial =
        super::Result::from_results(vec![true], 3, 9, Some(true), Some("aborted".to_owned()));
    assert_eq!(
        serde_json::to_value(&partial)?,
        serde_json::json!({
            "ok": false,
            "error": "aborted",
            "results": [true, false, false],
            "delivered": 1,
            "total": 3,
            "ms": 9,
            "cursor_in_window": true,
        })
    );
    Ok(())
}

#[test]
fn test_drag_paths_result_with_false_entry_is_not_ok()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let partial = super::Result::success(vec![true, false], 5, None);
    assert!(!partial.ok);
    assert_eq!(partial.delivered, Some(1));
    assert_eq!(partial.total, Some(2));
    Ok(())
}

#[test]
fn test_drag_paths_result_round_trips_missing_error_and_optionals()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let value =
        serde_json::json!({"ok": true, "results": [true], "delivered": 1, "total": 1, "ms": 0});
    let decoded: super::Result = serde_json::from_value(value)?;
    assert_eq!(decoded, super::Result::success(vec![true], 0, None));
    Ok(())
}

#[test]
fn test_drag_paths_anchor_unmeasurable_refuses_typed() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockDragPathsHost::new();
    host.expect_permissions_granted()
        .times(1)
        .return_const(true);
    host.expect_anchor_check()
        .with(
            eq(TARGET_PID),
            eq(Some(WINDOW_ID)),
            eq(Some("shot-1".to_owned())),
        )
        .times(1)
        .return_const(AnchorCheck::Unmeasurable);
    host.expect_has_pending_editor_write().times(0);
    host.expect_window_frame().times(0);
    let mut burst_pending = MockBurstCheck::new();
    burst_pending
        .expect_has_context()
        .with(eq(BurstCheckRequest {
            pid: TARGET_PID,
            window_id: Some(WINDOW_ID),
            screenshot_id: Some("shot-1".to_owned()),
        }))
        .times(1)
        .return_const(false);
    let mut request = request(Some(false));
    request.screenshot_id = Some("shot-1".to_owned());

    // Act
    let result = drag_paths(&request, &host, &burst_pending, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some(super::ERROR_ANCHOR_UNAVAILABLE)
    );
}

#[test]
fn test_drag_paths_pending_guard_unavailable_refuses_typed() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockDragPathsHost::new();
    host.expect_permissions_granted()
        .times(1)
        .return_const(true);
    host.expect_anchor_check()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)), eq(None::<String>))
        .times(1)
        .return_const(fresh(Duration::ZERO, true));
    host.expect_has_pending_editor_write()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(None);
    host.expect_window_frame().times(0);
    let burst_pending = burst(false);

    // Act
    let result = drag_paths(
        &request(Some(false)),
        &host,
        &burst_pending,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some(super::ERROR_PENDING_GUARD_UNAVAILABLE)
    );
}

#[test]
fn test_drag_paths_burst_policy_first_use_records_and_shared_cache_reuses() {
    // Arrange
    let mut host = MockDragPathsHost::new();
    host.expect_window_frame()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(3)
        .return_const(Some(WINDOW));
    let mut clock = MockClock::new();
    let mut nows = [
        Duration::from_millis(500),
        Duration::from_millis(600),
        Duration::from_millis(700),
    ]
    .into_iter();
    clock
        .expect_now()
        .times(3)
        .returning(move || nows.next().unwrap_or(Duration::MAX));
    let cache = crate::input::burst::BurstContextCache::new();
    let policy = BurstContextPolicy::new(2000);
    let check = BurstPolicyCheck::with_shared_cache(&host, &clock, policy, cache.clone());
    let request = BurstCheckRequest {
        pid: TARGET_PID,
        window_id: Some(WINDOW_ID),
        screenshot_id: Some("ctx-1".to_owned()),
    };

    // Act
    let first = check.has_context(&request);
    let recorded = check.cached();
    let second = check.has_context(&request);
    let other = BurstPolicyCheck::with_shared_cache(&host, &clock, policy, cache.clone());
    let third = other.has_context(&request);
    let debug = format!("{check:?}");

    // Assert
    assert!(!first);
    assert_eq!(
        recorded
            .as_ref()
            .map(|snapshot| snapshot.observation_context.as_str()),
        Some("ctx-1")
    );
    assert!(second);
    assert!(third);
    assert!(debug.contains("BurstPolicyCheck"));
    assert_eq!(
        cache.any_snapshot().map(|snapshot| snapshot.refreshed_at),
        Some(Duration::from_millis(700))
    );
}

#[test]
fn test_drag_paths_burst_policy_no_context_without_live_window_does_not_record() {
    // Arrange
    let mut host = MockDragPathsHost::new();
    host.expect_window_frame()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(None);
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(500));
    let cache = crate::input::burst::BurstContextCache::new();
    let check = BurstPolicyCheck::with_shared_cache(
        &host,
        &clock,
        BurstContextPolicy::new(2000),
        cache.clone(),
    );
    let request = BurstCheckRequest {
        pid: TARGET_PID,
        window_id: Some(WINDOW_ID),
        screenshot_id: Some("ctx-1".to_owned()),
    };

    // Act
    let has_context = check.has_context(&request);

    // Assert
    assert!(!has_context);
    assert_eq!(cache.any_snapshot(), None);
}

#[test]
fn test_drag_paths_point_in_window_below_minimum_y_is_outside() {
    // Arrange
    let point = CursorPoint { x: 150.0, y: 199.9 };

    // Act
    let inside = point_in_window(point, &WINDOW);

    // Assert
    assert!(!inside);
}

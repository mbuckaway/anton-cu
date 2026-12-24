// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `drag` title-bar gate, position write and synthetic
//! fallback (RE4 RT44).

use std::collections::VecDeque;
use std::time::Duration;

use mockall::predicate::eq;

use crate::clock::{Clock, MockClock};
use crate::input::Cancellation;
use crate::platform::{PlatformError, WindowBounds};
use crate::tools::drag::Args;

use super::{
    AX_MOVE_WAIT, DEFAULT_STEPS, DragArgsError, DragControl, DragRequest,
    EFFECT_BACKGROUND_TARGETED, ERROR_CANCELLED, ERROR_DEADLINE_EXCEEDED, ERROR_HOLD_MS_RANGE,
    ERROR_STEP_MS_RANGE, ERROR_STEPS_RANGE, INTERACTIVE_ROLES, MESSAGE_SYNTHETIC,
    MESSAGE_TITLE_BAR_MOVED, MESSAGE_TITLE_BAR_NOT_MOVED, MOVE_TOLERANCE, MockDragHost, Point,
    TITLE_BAR_MAX_HEIGHT, TRAFFIC_LIGHT_HEIGHT, TRAFFIC_LIGHT_WIDTH,
    USED_BACKEND_BACKGROUND_TARGETED, VERIFICATION_SCREENSHOT, WindowElement, drag,
    drag_start_is_in_window_title_bar, is_interactive_role, move_target, title_bar_geometry,
    validate_drag_request, window_reached,
};

const TARGET_PID: i32 = 4242;
const WINDOW_ID: u32 = 9;
const ELEMENT: WindowElement = WindowElement(11);
const WINDOW: WindowBounds = WindowBounds {
    x: 100.0,
    y: 200.0,
    width: 400.0,
    height: 300.0,
};
const FROM: Point = Point { x: 200.0, y: 210.0 };
const TO: Point = Point { x: 260.0, y: 230.0 };
const ORIGIN: Point = Point { x: 100.0, y: 200.0 };
const TARGET: Point = Point { x: 160.0, y: 220.0 };

fn request() -> DragRequest {
    DragRequest {
        pid: TARGET_PID,
        from: FROM,
        to: TO,
        steps: DEFAULT_STEPS,
        window_id: Some(WINDOW_ID),
        hold_ms: None,
        step_ms: None,
    }
}

fn control<'a>(cancel: &'a Cancellation, clock: &'a dyn Clock) -> DragControl<'a> {
    DragControl {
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

fn args_with_steps(steps: Option<i64>) -> Args {
    Args {
        app: Some("Example".to_owned()),
        from_x: FROM.x,
        from_y: FROM.y,
        hold_ms: None,
        pid: Some(TARGET_PID),
        screenshot_id: None,
        step_ms: None,
        steps,
        to_x: TO.x,
        to_y: TO.y,
        window_id: Some(WINDOW_ID),
    }
}

fn gate_window(host: &mut MockDragHost) {
    host.expect_window_frame()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(Some(WINDOW));
    host.expect_role_at_point()
        .with(eq(TARGET_PID), eq(FROM))
        .times(1)
        .return_const(Some("AXWindow".to_owned()));
}

fn positions(values: Vec<Option<Point>>) -> impl FnMut(WindowElement) -> Option<Point> {
    let mut queue: VecDeque<Option<Point>> = values.into();
    move |_| queue.pop_front().flatten()
}

fn synthetic_delivered(host: &mut MockDragHost, result: Result<(), PlatformError>) {
    host.expect_synthetic_drag()
        .with(eq(request()))
        .times(1)
        .returning(move |_| result);
}

fn geometry(dx: f64, dy: f64, width: f64, height: f64) -> bool {
    let window = WindowBounds {
        x: 0.0,
        y: 0.0,
        width,
        height,
    };
    title_bar_geometry(Point { x: dx, y: dy }, &window)
}

#[test]
fn test_drag_constants_match_recovered_contract() {
    // Arrange / Act / Assert
    assert_eq!(TITLE_BAR_MAX_HEIGHT, 56.0);
    assert_eq!(TRAFFIC_LIGHT_WIDTH, 78.0);
    assert_eq!(TRAFFIC_LIGHT_HEIGHT, 30.0);
    assert_eq!(AX_MOVE_WAIT, Duration::from_millis(50));
    assert_eq!(MOVE_TOLERANCE, 2.0);
    assert_eq!(DEFAULT_STEPS, 10);
    assert_eq!(MESSAGE_TITLE_BAR_MOVED.chars().count(), 106);
    assert_eq!(
        MESSAGE_TITLE_BAR_NOT_MOVED,
        "title-bar drag: AXPosition write accepted but the window did not move — verify via get_app_state"
    );
    assert_eq!(
        MESSAGE_SYNTHETIC,
        "drag events delivered; target movement is not verified — call get_app_state to check the result"
    );
    assert_eq!(EFFECT_BACKGROUND_TARGETED, "background_targeted");
    assert_eq!(USED_BACKEND_BACKGROUND_TARGETED, "background_targeted");
    assert_eq!(USED_BACKEND_BACKGROUND_TARGETED, EFFECT_BACKGROUND_TARGETED);
    assert_eq!(VERIFICATION_SCREENSHOT, "screenshot");
    assert_eq!(ERROR_CANCELLED, "cancelled");
    assert_eq!(ERROR_DEADLINE_EXCEEDED, "deadline_exceeded");
}

#[test]
fn test_drag_interactive_roles_match_the_29_role_contract() {
    // Arrange / Act / Assert
    assert_eq!(
        INTERACTIVE_ROLES,
        [
            "AXButton",
            "AXTextField",
            "AXTextArea",
            "AXSearchField",
            "AXComboBox",
            "AXPopUpButton",
            "AXCheckBox",
            "AXRadioButton",
            "AXSlider",
            "AXMenuButton",
            "AXTab",
            "AXLink",
            "AXIncrementor",
            "AXValueIndicator",
            "AXScrollArea",
            "AXOutline",
            "AXTable",
            "AXList",
            "AXBrowser",
            "AXWebArea",
            "AXSplitGroup",
            "AXSegmentedControl",
            "AXColorWell",
            "AXMenu",
            "AXMenuBar",
            "AXRuler",
            "AXScrollBar",
            "AXDisclosureTriangle",
            "AXTabGroup",
        ]
    );
    assert_eq!(INTERACTIVE_ROLES.len(), 29);
}

#[test]
fn test_drag_is_interactive_role_matches_list_membership() {
    // Arrange / Act / Assert
    assert!(
        INTERACTIVE_ROLES
            .iter()
            .all(|role| is_interactive_role(role))
    );
    assert!(!is_interactive_role("AXWindow"));
    assert!(!is_interactive_role(""));
    assert!(!is_interactive_role("axbutton"));
}

#[test]
fn test_drag_title_bar_geometry_accepts_inside_band_and_right_edge() {
    // Arrange / Act / Assert
    assert!(geometry(78.0, 0.0, 400.0, 300.0));
    assert!(geometry(400.0, 56.0, 400.0, 300.0));
    assert!(geometry(10.0, 30.0, 400.0, 300.0));
}

#[test]
fn test_drag_title_bar_geometry_rejects_left_of_window() {
    // Arrange / Act / Assert
    assert!(!geometry(-0.5, 10.0, 400.0, 300.0));
}

#[test]
fn test_drag_title_bar_geometry_rejects_right_of_window() {
    // Arrange / Act / Assert
    assert!(!geometry(400.5, 10.0, 400.0, 300.0));
}

#[test]
fn test_drag_title_bar_geometry_rejects_above_window() {
    // Arrange / Act / Assert
    assert!(!geometry(100.0, -0.5, 400.0, 300.0));
}

#[test]
fn test_drag_title_bar_geometry_rejects_below_title_bar_cap() {
    // Arrange / Act / Assert
    assert!(!geometry(100.0, 56.5, 400.0, 300.0));
}

#[test]
fn test_drag_title_bar_geometry_rejects_below_short_window() {
    // Arrange / Act / Assert
    assert!(!geometry(100.0, 40.5, 400.0, 40.0));
}

#[test]
fn test_drag_title_bar_geometry_accepts_short_window_top_edge() {
    // Arrange / Act / Assert
    assert!(geometry(100.0, 40.0, 400.0, 40.0));
}

#[test]
fn test_drag_title_bar_geometry_rejects_traffic_light_corner() {
    // Arrange / Act / Assert
    assert!(!geometry(77.9, 29.9, 400.0, 300.0));
    assert!(!geometry(0.0, 0.0, 400.0, 300.0));
}

#[test]
fn test_drag_title_bar_geometry_rejects_nan_offsets() {
    // Arrange / Act / Assert
    assert!(!geometry(f64::NAN, 10.0, 400.0, 300.0));
    assert!(!geometry(10.0, f64::NAN, 400.0, 300.0));
}

#[test]
fn test_drag_start_predicate_accepts_non_interactive_role() {
    // Arrange / Act / Assert
    assert!(drag_start_is_in_window_title_bar(FROM, &WINDOW, "AXWindow"));
}

#[test]
fn test_drag_start_predicate_accepts_empty_role() {
    // Arrange / Act / Assert
    assert!(drag_start_is_in_window_title_bar(FROM, &WINDOW, ""));
}

#[test]
fn test_drag_start_predicate_rejects_interactive_role() {
    // Arrange / Act / Assert
    assert!(!drag_start_is_in_window_title_bar(
        FROM, &WINDOW, "AXButton"
    ));
    assert!(!drag_start_is_in_window_title_bar(
        FROM,
        &WINDOW,
        "AXTabGroup"
    ));
}

#[test]
fn test_drag_start_predicate_rejects_outside_start_with_allowed_role() {
    // Arrange
    let corner = Point { x: 150.0, y: 210.0 };

    // Act / Assert
    assert!(!drag_start_is_in_window_title_bar(
        corner, &WINDOW, "AXWindow"
    ));
}

#[test]
fn test_drag_move_target_adds_the_drag_delta_to_the_origin() {
    // Arrange / Act
    let target = move_target(ORIGIN, FROM, TO);

    // Assert
    assert_eq!(target, TARGET);
}

#[test]
fn test_drag_window_reached_true_within_tolerance() {
    // Arrange / Act / Assert
    assert!(window_reached(TARGET, Some(TARGET)));
    assert!(window_reached(
        TARGET,
        Some(Point {
            x: TARGET.x + 1.999,
            y: TARGET.y - 1.999,
        })
    ));
}

#[test]
fn test_drag_window_reached_false_at_tolerance_boundary_on_x() {
    // Arrange / Act / Assert
    assert!(!window_reached(
        TARGET,
        Some(Point {
            x: TARGET.x + 2.0,
            y: TARGET.y,
        })
    ));
}

#[test]
fn test_drag_window_reached_false_at_tolerance_boundary_on_y() {
    // Arrange / Act / Assert
    assert!(!window_reached(
        TARGET,
        Some(Point {
            x: TARGET.x,
            y: TARGET.y - 2.0,
        })
    ));
}

#[test]
fn test_drag_window_reached_false_when_frame_is_missing() {
    // Arrange / Act / Assert
    assert!(!window_reached(TARGET, None));
}

#[test]
fn test_drag_request_try_from_args_defaults_steps_to_ten() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let args = args_with_steps(None);

    // Act
    let decoded = DragRequest::try_from_args(TARGET_PID, &args)?;

    // Assert
    assert_eq!(decoded, request());
    Ok(())
}

#[test]
fn test_drag_request_try_from_args_keeps_explicit_steps() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let args = args_with_steps(Some(4));

    // Act
    let decoded = DragRequest::try_from_args(TARGET_PID, &args)?;

    // Assert
    assert_eq!(decoded.steps, 4);
    assert_eq!(decoded.window_id, Some(WINDOW_ID));
    assert_eq!((decoded.from, decoded.to), (FROM, TO));
    Ok(())
}

#[test]
fn test_drag_request_try_from_args_forwards_hold_and_step_ms()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let args = Args {
        hold_ms: Some(40),
        step_ms: Some(10),
        ..args_with_steps(Some(4))
    };

    // Act
    let decoded = DragRequest::try_from_args(TARGET_PID, &args)?;

    // Assert
    assert_eq!(decoded.hold_ms, Some(40));
    assert_eq!(decoded.step_ms, Some(10));
    Ok(())
}

#[test]
fn test_drag_request_try_from_args_accepts_steps_boundaries()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let low = args_with_steps(Some(1));
    let high = args_with_steps(Some(500));

    // Act
    let low_decoded = DragRequest::try_from_args(TARGET_PID, &low)?;
    let high_decoded = DragRequest::try_from_args(TARGET_PID, &high)?;

    // Assert
    assert_eq!(low_decoded.steps, 1);
    assert_eq!(high_decoded.steps, 500);
    Ok(())
}

#[test]
fn test_drag_request_try_from_args_rejects_zero_steps() {
    // Arrange
    let args = args_with_steps(Some(0));

    // Act
    let result = DragRequest::try_from_args(TARGET_PID, &args);

    // Assert
    assert_eq!(result, Err(DragArgsError::StepsOutOfRange));
}

#[test]
fn test_drag_request_try_from_args_rejects_steps_above_the_cap() {
    // Arrange
    let args = args_with_steps(Some(501));

    // Act
    let result = DragRequest::try_from_args(TARGET_PID, &args);

    // Assert
    assert_eq!(result, Err(DragArgsError::StepsOutOfRange));
}

#[test]
fn test_drag_request_try_from_args_rejects_huge_steps() {
    // Arrange
    let args = args_with_steps(Some(i64::MAX));

    // Act
    let result = DragRequest::try_from_args(TARGET_PID, &args);

    // Assert
    assert_eq!(result, Err(DragArgsError::StepsOutOfRange));
}

#[test]
fn test_drag_request_try_from_args_rejects_negative_hold_ms() {
    // Arrange
    let args = Args {
        hold_ms: Some(-1),
        ..args_with_steps(Some(4))
    };

    // Act
    let result = DragRequest::try_from_args(TARGET_PID, &args);

    // Assert
    assert_eq!(result, Err(DragArgsError::HoldMsOutOfRange));
}

#[test]
fn test_drag_request_try_from_args_rejects_hold_ms_above_the_cap() {
    // Arrange
    let args = Args {
        hold_ms: Some(1001),
        ..args_with_steps(Some(4))
    };

    // Act
    let result = DragRequest::try_from_args(TARGET_PID, &args);

    // Assert
    assert_eq!(result, Err(DragArgsError::HoldMsOutOfRange));
}

#[test]
fn test_drag_request_try_from_args_rejects_huge_hold_ms() {
    // Arrange
    let args = Args {
        hold_ms: Some(i64::MAX),
        ..args_with_steps(Some(4))
    };

    // Act
    let result = DragRequest::try_from_args(TARGET_PID, &args);

    // Assert
    assert_eq!(result, Err(DragArgsError::HoldMsOutOfRange));
}

#[test]
fn test_drag_request_try_from_args_rejects_negative_step_ms() {
    // Arrange
    let args = Args {
        step_ms: Some(-1),
        ..args_with_steps(Some(4))
    };

    // Act
    let result = DragRequest::try_from_args(TARGET_PID, &args);

    // Assert
    assert_eq!(result, Err(DragArgsError::StepMsOutOfRange));
}

#[test]
fn test_drag_request_try_from_args_rejects_step_ms_above_the_cap() {
    // Arrange
    let args = Args {
        step_ms: Some(101),
        ..args_with_steps(Some(4))
    };

    // Act
    let result = DragRequest::try_from_args(TARGET_PID, &args);

    // Assert
    assert_eq!(result, Err(DragArgsError::StepMsOutOfRange));
}

#[test]
fn test_drag_request_try_from_args_rejects_huge_step_ms() {
    // Arrange
    let args = Args {
        step_ms: Some(i64::MAX),
        ..args_with_steps(Some(4))
    };

    // Act
    let result = DragRequest::try_from_args(TARGET_PID, &args);

    // Assert
    assert_eq!(result, Err(DragArgsError::StepMsOutOfRange));
}

#[test]
fn test_drag_request_try_from_args_accepts_hold_and_step_boundaries()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let args = Args {
        hold_ms: Some(1000),
        step_ms: Some(100),
        ..args_with_steps(Some(4))
    };
    let zero_args = Args {
        hold_ms: Some(0),
        step_ms: Some(0),
        ..args_with_steps(Some(4))
    };

    // Act
    let decoded = DragRequest::try_from_args(TARGET_PID, &args)?;
    let zero_decoded = DragRequest::try_from_args(TARGET_PID, &zero_args)?;

    // Assert
    assert_eq!(decoded.hold_ms, Some(1000));
    assert_eq!(decoded.step_ms, Some(100));
    assert_eq!(zero_decoded.hold_ms, Some(0));
    assert_eq!(zero_decoded.step_ms, Some(0));
    Ok(())
}

#[test]
fn test_drag_args_error_display_matches_the_drag_paths_range_text() {
    // Arrange / Act / Assert
    assert_eq!(
        DragArgsError::StepsOutOfRange.to_string(),
        ERROR_STEPS_RANGE
    );
    assert_eq!(
        DragArgsError::HoldMsOutOfRange.to_string(),
        ERROR_HOLD_MS_RANGE
    );
    assert_eq!(
        DragArgsError::StepMsOutOfRange.to_string(),
        ERROR_STEP_MS_RANGE
    );
    assert_eq!(ERROR_STEPS_RANGE, "steps must be in 1...500");
    assert_eq!(ERROR_HOLD_MS_RANGE, "hold_ms must be in 0...1000");
    assert_eq!(ERROR_STEP_MS_RANGE, "step_ms must be in 0...100");
}

#[test]
fn test_drag_validate_drag_request_rejects_steps_out_of_range() {
    // Arrange
    let candidate = DragRequest {
        steps: 0,
        ..request()
    };

    // Act
    let result = validate_drag_request(&candidate);

    // Assert
    assert_eq!(result, Err(DragArgsError::StepsOutOfRange));
}

#[test]
fn test_drag_validate_drag_request_rejects_hold_ms_out_of_range() {
    // Arrange
    let candidate = DragRequest {
        hold_ms: Some(1001),
        ..request()
    };

    // Act
    let result = validate_drag_request(&candidate);

    // Assert
    assert_eq!(result, Err(DragArgsError::HoldMsOutOfRange));
}

#[test]
fn test_drag_validate_drag_request_rejects_step_ms_out_of_range() {
    // Arrange
    let candidate = DragRequest {
        step_ms: Some(101),
        ..request()
    };

    // Act
    let result = validate_drag_request(&candidate);

    // Assert
    assert_eq!(result, Err(DragArgsError::StepMsOutOfRange));
}

#[test]
fn test_drag_rejects_huge_steps_before_touching_the_host() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let host = MockDragHost::new();
    let candidate = DragRequest {
        steps: i64::MAX,
        ..request()
    };

    // Act
    let result = drag(&candidate, &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_STEPS_RANGE));
}

#[test]
fn test_drag_cancelled_before_start_returns_cancelled() {
    // Arrange
    let cancel = Cancellation::new();
    cancel.cancel();
    let clock = no_clock();
    let host = MockDragHost::new();

    // Act
    let result = drag(&request(), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
    assert_eq!(result.error_code, None);
}

#[test]
fn test_drag_deadline_passed_returns_deadline_exceeded() {
    // Arrange
    let cancel = Cancellation::new();
    let deadline = Duration::from_secs(5);
    let mut clock = MockClock::new();
    clock.expect_now().times(1).return_const(deadline);
    let host = MockDragHost::new();
    let drag_control = DragControl {
        cancel: &cancel,
        clock: &clock,
        deadline: Some(deadline),
    };

    // Act
    let result = drag(&request(), &host, &drag_control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_DEADLINE_EXCEEDED));
}

#[test]
fn test_drag_title_bar_move_success_returns_moved_result() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockDragHost::new();
    gate_window(&mut host);
    host.expect_ax_window()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_ax_position()
        .with(eq(ELEMENT))
        .times(2)
        .returning(positions(vec![
            Some(ORIGIN),
            Some(Point {
                x: TARGET.x + 0.5,
                y: TARGET.y - 0.5,
            }),
        ]));
    host.expect_set_ax_position()
        .with(eq(ELEMENT), eq(TARGET))
        .times(1)
        .return_const(Ok(()));
    host.expect_sleep()
        .with(eq(AX_MOVE_WAIT))
        .times(1)
        .return_const(());
    host.expect_synthetic_drag().times(0);

    // Act
    let result = drag(&request(), &host, &control(&cancel, &clock));

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
    assert_eq!(result.message.as_deref(), Some(MESSAGE_TITLE_BAR_MOVED));
    assert_eq!(result.error, None);
    assert_eq!(result.error_code, None);
    assert_eq!(result.effect, None);
    assert_eq!(result.verification_required, None);
}

#[test]
fn test_drag_missing_window_frame_falls_back_to_synthetic() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockDragHost::new();
    host.expect_window_frame()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(None);
    host.expect_role_at_point().times(0);
    synthetic_delivered(&mut host, Ok(()));

    // Act
    let result = drag(&request(), &host, &control(&cancel, &clock));

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(false));
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_BACKGROUND_TARGETED)
    );
    assert_eq!(result.effect, None);
    assert_eq!(
        result.verification_required.as_deref(),
        Some(VERIFICATION_SCREENSHOT)
    );
    assert_eq!(result.message.as_deref(), Some(MESSAGE_SYNTHETIC));
    assert_eq!(result.error, None);
}

#[test]
fn test_drag_corner_start_falls_back_to_synthetic_without_role_lookup() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockDragHost::new();
    host.expect_window_frame()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(Some(WINDOW));
    host.expect_role_at_point().times(0);
    let corner_request = DragRequest {
        from: Point { x: 177.9, y: 229.9 },
        ..request()
    };
    host.expect_synthetic_drag()
        .with(eq(corner_request.clone()))
        .times(1)
        .return_const(Ok(()));

    // Act
    let result = drag(&corner_request, &host, &control(&cancel, &clock));

    // Assert
    assert!(result.ok);
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_BACKGROUND_TARGETED)
    );
    assert_eq!(result.effect, None);
    assert_eq!(
        result.verification_required.as_deref(),
        Some(VERIFICATION_SCREENSHOT)
    );
}

#[test]
fn test_drag_missing_role_falls_back_to_synthetic() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockDragHost::new();
    host.expect_window_frame()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(Some(WINDOW));
    host.expect_role_at_point()
        .with(eq(TARGET_PID), eq(FROM))
        .times(1)
        .return_const(None);
    host.expect_ax_window().times(0);
    synthetic_delivered(&mut host, Ok(()));

    // Act
    let result = drag(&request(), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_BACKGROUND_TARGETED)
    );
    assert_eq!(result.effect, None);
}

#[test]
fn test_drag_interactive_role_falls_back_to_synthetic() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockDragHost::new();
    host.expect_window_frame()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(Some(WINDOW));
    host.expect_role_at_point()
        .with(eq(TARGET_PID), eq(FROM))
        .times(1)
        .return_const(Some("AXButton".to_owned()));
    host.expect_ax_window().times(0);
    synthetic_delivered(&mut host, Ok(()));

    // Act
    let result = drag(&request(), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(
        result.verification_required.as_deref(),
        Some(VERIFICATION_SCREENSHOT)
    );
}

#[test]
fn test_drag_missing_ax_window_falls_back_to_synthetic() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockDragHost::new();
    gate_window(&mut host);
    host.expect_ax_window()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(None);
    host.expect_ax_position().times(0);
    synthetic_delivered(&mut host, Ok(()));

    // Act
    let result = drag(&request(), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_BACKGROUND_TARGETED)
    );
    assert_eq!(result.effect, None);
}

#[test]
fn test_drag_missing_ax_frame_falls_back_to_synthetic() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockDragHost::new();
    gate_window(&mut host);
    host.expect_ax_window()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_ax_position()
        .with(eq(ELEMENT))
        .times(1)
        .returning(positions(vec![None]));
    host.expect_set_ax_position().times(0);
    host.expect_sleep().times(0);
    synthetic_delivered(&mut host, Ok(()));

    // Act
    let result = drag(&request(), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_BACKGROUND_TARGETED)
    );
    assert_eq!(result.effect, None);
}

#[test]
fn test_drag_ax_position_write_error_falls_back_to_synthetic() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockDragHost::new();
    gate_window(&mut host);
    host.expect_ax_window()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_ax_position()
        .with(eq(ELEMENT))
        .times(1)
        .returning(positions(vec![Some(ORIGIN)]));
    host.expect_set_ax_position()
        .with(eq(ELEMENT), eq(TARGET))
        .times(1)
        .return_const(Err(PlatformError::Denied));
    host.expect_sleep().times(0);
    synthetic_delivered(&mut host, Ok(()));

    // Act
    let result = drag(&request(), &host, &control(&cancel, &clock));

    // Assert
    assert!(result.ok);
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_BACKGROUND_TARGETED)
    );
    assert_eq!(result.effect, None);
}

#[test]
fn test_drag_window_did_not_move_falls_back_to_synthetic() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockDragHost::new();
    gate_window(&mut host);
    host.expect_ax_window()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_ax_position()
        .with(eq(ELEMENT))
        .times(2)
        .returning(positions(vec![Some(ORIGIN), Some(ORIGIN)]));
    host.expect_set_ax_position()
        .with(eq(ELEMENT), eq(TARGET))
        .times(1)
        .return_const(Ok(()));
    host.expect_sleep()
        .with(eq(AX_MOVE_WAIT))
        .times(1)
        .return_const(());
    synthetic_delivered(&mut host, Ok(()));

    // Act
    let result = drag(&request(), &host, &control(&cancel, &clock));

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(false));
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_BACKGROUND_TARGETED)
    );
    assert_eq!(result.effect, None);
    assert_eq!(
        result.verification_required.as_deref(),
        Some(VERIFICATION_SCREENSHOT)
    );
}

#[test]
fn test_drag_did_not_move_and_synthetic_failure_returns_ax_window_move() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockDragHost::new();
    gate_window(&mut host);
    host.expect_ax_window()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_ax_position()
        .with(eq(ELEMENT))
        .times(2)
        .returning(positions(vec![
            Some(ORIGIN),
            Some(Point {
                x: TARGET.x + 2.0,
                y: TARGET.y,
            }),
        ]));
    host.expect_set_ax_position()
        .with(eq(ELEMENT), eq(TARGET))
        .times(1)
        .return_const(Ok(()));
    host.expect_sleep()
        .with(eq(AX_MOVE_WAIT))
        .times(1)
        .return_const(());
    synthetic_delivered(&mut host, Err(PlatformError::Unavailable));

    // Act
    let result = drag(&request(), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error_code.as_deref(), Some("ax_window_move"));
    assert_eq!(result.error.as_deref(), Some(MESSAGE_TITLE_BAR_NOT_MOVED));
    assert_eq!(result.effect, None);
}

#[test]
fn test_drag_gate_fallback_and_synthetic_failure_returns_platform_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockDragHost::new();
    host.expect_window_frame()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(Some(WINDOW));
    host.expect_role_at_point()
        .with(eq(TARGET_PID), eq(FROM))
        .times(1)
        .return_const(Some("AXButton".to_owned()));
    synthetic_delivered(&mut host, Err(PlatformError::Denied));

    // Act
    let result = drag(&request(), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error_code, None);
    assert_eq!(result.error.as_deref(), Some("permission denied"));
    assert_eq!(result.effect, None);
}

#[test]
fn test_drag_cancelled_before_synthetic_returns_cancelled() {
    // Arrange
    let cancel = Cancellation::new();
    let cancel_after_role = cancel.clone();
    let clock = no_clock();
    let mut host = MockDragHost::new();
    host.expect_window_frame()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)))
        .times(1)
        .return_const(Some(WINDOW));
    host.expect_role_at_point()
        .with(eq(TARGET_PID), eq(FROM))
        .times(1)
        .returning(move |_, _| {
            cancel_after_role.cancel();
            None
        });
    host.expect_synthetic_drag().times(0);

    // Act
    let result = drag(&request(), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
    assert_eq!(result.effect, None);
}

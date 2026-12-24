// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `drag` title-bar gate, `AXPosition` window move and synthetic fallback
//! (RE4 RT44).
//!
//! The title-bar gate is a pure predicate over the start point, the window
//! frame and the accessibility role at the start point. When the gate passes,
//! the window element moves through `AXPosition`, waits 50 ms, and re-reads the
//! frame; the window must reach the requested target within 2.0 pt on both
//! axes. Any rejected gate, missing element or frame, position-write error or
//! failed verification falls back to the synthetic background drag, which
//! reports `used_backend:"background_targeted"` and
//! `verification_required:"screenshot"`. A failed move never reports success.

use std::fmt;
use std::time::Duration;

use crate::clock::Clock;
use crate::error::{ObservedErrorCode, ToolFailure};
use crate::input::{Cancellation, StopReason, poll_stop};
use crate::platform::{PlatformError, WindowBounds};
use crate::result::OkResult;
use crate::tools::drag::Args;
use crate::tools::drag_paths::{
    HOLD_MS_MAX, HOLD_MS_MIN, STEP_MS_MAX, STEP_MS_MIN, STEPS_MAX, STEPS_MIN,
};

/// The exact `steps` range error.
pub const ERROR_STEPS_RANGE: &str = "steps must be in 1...500";

/// The exact `hold_ms` range error.
pub const ERROR_HOLD_MS_RANGE: &str = "hold_ms must be in 0...1000";

/// The exact `step_ms` range error.
pub const ERROR_STEP_MS_RANGE: &str = "step_ms must be in 0...100";

/// A typed range failure for the `drag` arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragArgsError {
    /// `steps` is outside `STEPS_MIN..=STEPS_MAX`.
    StepsOutOfRange,
    /// `hold_ms` is outside `HOLD_MS_MIN..=HOLD_MS_MAX`.
    HoldMsOutOfRange,
    /// `step_ms` is outside `STEP_MS_MIN..=STEP_MS_MAX`.
    StepMsOutOfRange,
}

impl fmt::Display for DragArgsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StepsOutOfRange => formatter.write_str(ERROR_STEPS_RANGE),
            Self::HoldMsOutOfRange => formatter.write_str(ERROR_HOLD_MS_RANGE),
            Self::StepMsOutOfRange => formatter.write_str(ERROR_STEP_MS_RANGE),
        }
    }
}

impl std::error::Error for DragArgsError {}

/// The maximum title-bar band height in points.
pub const TITLE_BAR_MAX_HEIGHT: f64 = 56.0;

/// The width of the top-left traffic-light exclusion corridor in points.
pub const TRAFFIC_LIGHT_WIDTH: f64 = 78.0;

/// The height of the top-left traffic-light exclusion corridor in points.
pub const TRAFFIC_LIGHT_HEIGHT: f64 = 30.0;

/// The wait after the `AXPosition` write before the frame re-read.
pub const AX_MOVE_WAIT: Duration = Duration::from_millis(50);

/// The tolerance in points applied to both axes of the window move.
pub const MOVE_TOLERANCE: f64 = 2.0;

/// The default number of synthetic drag steps.
pub const DEFAULT_STEPS: i64 = 10;

/// The qualitative effect of a delivered synthetic background drag.
///
/// Retained for compatibility; the pinned KimiCU 0.7.10 runtime fixture for a
/// synthetic drag reports `"background_targeted"` in the `used_backend` slot,
/// not the `effect` slot.
pub const EFFECT_BACKGROUND_TARGETED: &str = "background_targeted";

/// The `used_backend` value of a delivered synthetic background drag.
///
/// The pinned KimiCU 0.7.10 runtime fixture (row U-33,
/// `in::in16_drag_synthetic_fallback`) reports this value in `used_backend`
/// and omits `effect` from the response.
pub const USED_BACKEND_BACKGROUND_TARGETED: &str = "background_targeted";

/// The follow-up verification channel for a synthetic drag.
pub const VERIFICATION_SCREENSHOT: &str = "screenshot";

/// The diagnostic text of a delivered synthetic drag.
pub const MESSAGE_SYNTHETIC: &str = "drag events delivered; target movement is not verified — call get_app_state to check the result";

/// The diagnostic text of a title-bar move verified through `AXPosition`.
pub const MESSAGE_TITLE_BAR_MOVED: &str = "title-bar drag: window moved via AXPosition (synthetic events cannot engage the WindowServer move session)";

/// The diagnostic text when the `AXPosition` write was accepted but the window
/// did not move.
pub const MESSAGE_TITLE_BAR_NOT_MOVED: &str = "title-bar drag: AXPosition write accepted but the window did not move — verify via get_app_state";

/// The error text for a cancelled request.
pub const ERROR_CANCELLED: &str = "cancelled";

/// The error text for a request whose deadline passed.
pub const ERROR_DEADLINE_EXCEEDED: &str = "deadline_exceeded";

/// The 29 interactive accessibility roles that reject the title-bar path.
pub const INTERACTIVE_ROLES: [&str; 29] = [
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
];

/// Hold a screen point in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// Horizontal coordinate.
    pub x: f64,
    /// Vertical coordinate.
    pub y: f64,
}

/// Hold the opaque handle of an accessibility window element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowElement(pub u64);

/// Hold the decoded inputs of one `drag` call.
#[derive(Debug, Clone, PartialEq)]
pub struct DragRequest {
    /// The resolved target process id.
    pub pid: i32,
    /// The required start point.
    pub from: Point,
    /// The required end point.
    pub to: Point,
    /// The number of interpolated synthetic steps.
    pub steps: i64,
    /// The explicit window id, when present.
    pub window_id: Option<u32>,
    /// The press-and-hold duration in milliseconds, when supplied.
    pub hold_ms: Option<i64>,
    /// The gap between interpolated moves in milliseconds, when supplied.
    pub step_ms: Option<i64>,
}

impl DragRequest {
    /// Map the decoded `drag` arguments into a validated request.
    ///
    /// An absent `steps` value takes the recovered default of 10.
    ///
    /// # Errors
    ///
    /// Return [`DragArgsError`] when `steps`, `hold_ms` or `step_ms` is out of
    /// range.
    pub fn try_from_args(pid: i32, args: &Args) -> Result<Self, DragArgsError> {
        let request = Self {
            pid,
            from: Point {
                x: args.from_x,
                y: args.from_y,
            },
            to: Point {
                x: args.to_x,
                y: args.to_y,
            },
            steps: args.steps.unwrap_or(DEFAULT_STEPS),
            window_id: args.window_id,
            hold_ms: args.hold_ms,
            step_ms: args.step_ms,
        };
        validate_drag_request(&request)?;
        Ok(request)
    }
}

/// Validate the `drag` request ranges before planning or delivery.
///
/// # Errors
///
/// Return [`DragArgsError`] for an out-of-range `steps`, `hold_ms` or `step_ms`.
pub fn validate_drag_request(request: &DragRequest) -> Result<(), DragArgsError> {
    if !(STEPS_MIN..=STEPS_MAX).contains(&request.steps) {
        return Err(DragArgsError::StepsOutOfRange);
    }
    if let Some(hold_ms) = request.hold_ms {
        if !(HOLD_MS_MIN..=HOLD_MS_MAX).contains(&hold_ms) {
            return Err(DragArgsError::HoldMsOutOfRange);
        }
    }
    if let Some(step_ms) = request.step_ms {
        if !(STEP_MS_MIN..=STEP_MS_MAX).contains(&step_ms) {
            return Err(DragArgsError::StepMsOutOfRange);
        }
    }
    Ok(())
}

/// Hold the cancellation poll inputs for one `drag` call.
pub struct DragControl<'a> {
    /// The shared cancellation flag.
    pub cancel: &'a Cancellation,
    /// The injected monotonic clock.
    pub clock: &'a dyn Clock,
    /// The request deadline, when one is set.
    pub deadline: Option<Duration>,
}

/// The platform boundary of one `drag` call.
///
/// Every method crosses an I/O boundary, so unit tests mock this trait.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait DragHost {
    /// Return the current frame of the target window.
    fn window_frame(&self, pid: i32, window_id: Option<u32>) -> Option<WindowBounds>;

    /// Return the accessibility role under the start point.
    fn role_at_point(&self, pid: i32, point: Point) -> Option<String>;

    /// Return the accessibility window element for `pid`.
    fn ax_window(&self, pid: i32) -> Option<WindowElement>;

    /// Return the current frame origin of `element`.
    fn ax_position(&self, element: WindowElement) -> Option<Point>;

    /// Write the `AXPosition` of `element` to `point`.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the `AXPosition` write fails.
    fn set_ax_position(&self, element: WindowElement, point: Point) -> Result<(), PlatformError>;

    /// Wait `duration` on the injected sleep seam.
    fn sleep(&self, duration: Duration);

    /// Deliver the synthetic background drag.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the synthetic drag cannot be delivered.
    fn synthetic_drag(&self, request: &DragRequest) -> Result<(), PlatformError>;
}

/// Return true when `role` is one of the 29 interactive accessibility roles.
#[must_use]
pub fn is_interactive_role(role: &str) -> bool {
    INTERACTIVE_ROLES.contains(&role)
}

/// Return true when the start point lies in the title-bar band of `window`.
///
/// The start must lie inside the window, with `dy <= min(height, 56.0)`, and
/// must stay outside the top-left `78 x 30` traffic-light corridor.
#[must_use]
pub fn title_bar_geometry(from: Point, window: &WindowBounds) -> bool {
    let dx = from.x - window.x;
    let dy = from.y - window.y;
    let inside_x = dx >= 0.0 && dx <= window.width;
    let inside_y = dy >= 0.0 && dy <= window.height.min(TITLE_BAR_MAX_HEIGHT);
    if !inside_x || !inside_y {
        return false;
    }
    !(dx < TRAFFIC_LIGHT_WIDTH && dy < TRAFFIC_LIGHT_HEIGHT)
}

/// Return true when a drag starting at `from` may use the title-bar move.
///
/// The geometry gate runs first, then the interactive-role rejection. An empty
/// role is allowed.
#[must_use]
pub fn drag_start_is_in_window_title_bar(from: Point, window: &WindowBounds, role: &str) -> bool {
    title_bar_geometry(from, window) && !is_interactive_role(role)
}

/// Return the window origin after applying the drag delta.
#[must_use]
pub fn move_target(origin: Point, from: Point, to: Point) -> Point {
    Point {
        x: origin.x + (to.x - from.x),
        y: origin.y + (to.y - from.y),
    }
}

/// Return true when the re-read frame origin is within tolerance of `target`
/// on both axes.
#[must_use]
pub fn window_reached(target: Point, after: Option<Point>) -> bool {
    match after {
        Some(point) => {
            (point.x - target.x).abs() < MOVE_TOLERANCE
                && (point.y - target.y).abs() < MOVE_TOLERANCE
        }
        None => false,
    }
}

/// Run one `drag` request through the injected host.
#[must_use]
pub fn drag(request: &DragRequest, host: &dyn DragHost, control: &DragControl<'_>) -> OkResult {
    if let Err(error) = validate_drag_request(request) {
        return failure_result(error.to_string());
    }
    if let Some(result) = stop_result(control) {
        return result;
    }
    let not_moved = match try_title_bar(request, host) {
        TitleBarOutcome::Moved(result) => return *result,
        TitleBarOutcome::Fallback => false,
        TitleBarOutcome::NotMoved => true,
    };
    if let Some(result) = stop_result(control) {
        return result;
    }
    synthetic_delivery(request, host, not_moved)
}

enum TitleBarOutcome {
    Moved(Box<OkResult>),
    Fallback,
    NotMoved,
}

fn try_title_bar(request: &DragRequest, host: &dyn DragHost) -> TitleBarOutcome {
    let Some(window) = host.window_frame(request.pid, request.window_id) else {
        return TitleBarOutcome::Fallback;
    };
    if !title_bar_geometry(request.from, &window) {
        return TitleBarOutcome::Fallback;
    }
    let Some(role) = host.role_at_point(request.pid, request.from) else {
        return TitleBarOutcome::Fallback;
    };
    if !drag_start_is_in_window_title_bar(request.from, &window, &role) {
        return TitleBarOutcome::Fallback;
    }
    let Some(element) = host.ax_window(request.pid) else {
        return TitleBarOutcome::Fallback;
    };
    let Some(origin) = host.ax_position(element) else {
        return TitleBarOutcome::Fallback;
    };
    let target = move_target(origin, request.from, request.to);
    if host.set_ax_position(element, target).is_err() {
        return TitleBarOutcome::Fallback;
    }
    host.sleep(AX_MOVE_WAIT);
    let after = host.ax_position(element);
    if window_reached(target, after) {
        TitleBarOutcome::Moved(Box::new(title_bar_moved_result()))
    } else {
        TitleBarOutcome::NotMoved
    }
}

fn synthetic_delivery(request: &DragRequest, host: &dyn DragHost, not_moved: bool) -> OkResult {
    match host.synthetic_drag(request) {
        Ok(()) => synthetic_success_result(),
        Err(error) => {
            if not_moved {
                ToolFailure::observed(ObservedErrorCode::AxWindowMove, MESSAGE_TITLE_BAR_NOT_MOVED)
                    .into_result()
            } else {
                failure_result(error.to_string())
            }
        }
    }
}

fn stop_result(control: &DragControl<'_>) -> Option<OkResult> {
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

fn synthetic_success_result() -> OkResult {
    let mut result = empty_result(true);
    result.verified = Some(false);
    result.used_backend = Some(USED_BACKEND_BACKGROUND_TARGETED.to_owned());
    result.verification_required = Some(VERIFICATION_SCREENSHOT.to_owned());
    result.message = Some(MESSAGE_SYNTHETIC.to_owned());
    result
}

fn title_bar_moved_result() -> OkResult {
    let mut result = empty_result(true);
    result.verified = Some(true);
    result.message = Some(MESSAGE_TITLE_BAR_MOVED.to_owned());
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

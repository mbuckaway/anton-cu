// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `scroll` occlusion test, park/unpark guard and pinned worker errors
//! (RE4 RT40).
//!
//! A window whose visible fraction is below `0.002` is parked before the
//! scroll: the wrapper focuses the cached indexed element or resolves the
//! screenshot point to a text element, acquires a focus lease without raising
//! the app, sleeps `0.8 s`, runs the scroll worker with the original JSON body
//! and releases the lease and unparks even when the worker fails. The worker
//! mechanics belong to the platform host.

use std::time::Duration;

use crate::clock::Clock;
use crate::input::{Cancellation, StopReason, poll_stop};
use crate::platform::PlatformError;
use crate::result::OkResult;
use crate::tools::scroll::Args;

/// The visible-fraction threshold below which a window counts as occluded.
pub const VISIBLE_FRACTION_THRESHOLD: f64 = 0.002;

/// The settle delay after acquiring the no-raise focus lease (0.8 s).
pub const PARK_SETTLE_DELAY: Duration = Duration::from_millis(800);

/// The worker error when the request names neither an index nor x/y.
pub const ERROR_NEEDS_TARGET: &str = "scroll needs {index} or {x,y}";

/// The worker error when the scroll produced no movement.
pub const ERROR_NO_MOVEMENT: &str = "no scroll movement / already at end";

/// The worker error when the target has no scrollable rows.
pub const ERROR_NO_SCROLLABLE_ROWS: &str = "no scrollable rows / already at end";

/// The worker error when no window-routed native scroll target exists.
pub const ERROR_NO_WINDOW_ROUTED_TARGET: &str = "no window-routed native scroll target";

/// The worker error when a delivered scroll event could not be verified.
pub const ERROR_MOVEMENT_UNVERIFIED: &str = "scroll event was delivered but AX could not verify movement; call get_app_state and inspect the screenshot";

/// The error text for a cancelled request.
pub const ERROR_CANCELLED: &str = "cancelled";

/// The error text for a request whose deadline passed.
pub const ERROR_DEADLINE_EXCEEDED: &str = "deadline_exceeded";

/// The refusal when the window visibility cannot be measured.
pub const ERROR_VISIBILITY_UNAVAILABLE: &str =
    "window visibility could not be measured; refusing to scroll";

/// The prefix of the parked debug-log line.
pub const PARK_LOG_PREFIX: &str = "scroll park dbg: parked win=";

/// The prefix of the no-park debug-log line.
pub const NO_PARK_LOG_PREFIX: &str = "scroll park dbg: no park win=";

/// The suffix that carries the occlusion boolean on the no-park log line.
pub const OCCLUDED_SUFFIX: &str = " occluded=";

/// Hold the resolved target window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowInfo {
    /// The window-server id.
    pub window_id: u32,
    /// The owning process id; `0` falls back to the resolved pid.
    pub pid: i32,
}

/// Hold the opaque handle of a parked window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParkHandle(pub u64);

/// Hold the opaque handle of a window focus lease.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusLease(pub u64);

/// Hold the opaque handle of an accessibility element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementHandle(pub u64);

/// Hold a screen point in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// Horizontal coordinate.
    pub x: f64,
    /// Vertical coordinate.
    pub y: f64,
}

/// Hold the decoded and resolved inputs of one `scroll` call.
#[derive(Debug, Clone, PartialEq)]
pub struct ScrollRequest {
    /// The resolved target process id.
    pub pid: i32,
    /// The snapshot index of the scroll target, when present.
    pub index: Option<i64>,
    /// The screenshot pixel x coordinate, when present.
    pub x: Option<f64>,
    /// The screenshot pixel y coordinate, when present.
    pub y: Option<f64>,
    /// The explicit window id, when present.
    pub window_id: Option<u32>,
    /// The original JSON body passed to the worker unchanged.
    pub body: String,
}

impl ScrollRequest {
    /// Map the decoded `scroll` arguments into a request.
    #[must_use]
    pub fn from_args(pid: i32, args: &Args, body: impl Into<String>) -> Self {
        Self {
            pid,
            index: args.index,
            x: args.x,
            y: args.y,
            window_id: args.window_id,
            body: body.into(),
        }
    }
}

/// Hold the cancellation poll inputs for one `scroll` call.
pub struct ScrollControl<'a> {
    /// The shared cancellation flag.
    pub cancel: &'a Cancellation,
    /// The injected monotonic clock.
    pub clock: &'a dyn Clock,
    /// The request deadline, when one is set.
    pub deadline: Option<Duration>,
}

/// The platform boundary of one `scroll` call.
///
/// Every method crosses an I/O boundary, so unit tests mock this trait.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait ScrollHost {
    /// Resolve the target window once; `None` when no window exists.
    fn resolve_window(&self, pid: i32) -> Option<WindowInfo>;

    /// Return the visible fraction of `window_id`'s frame.
    ///
    /// `None` means the occlusion test could not be measured.
    fn window_visible_fraction(&self, window_id: u32) -> Option<f64>;

    /// Park an occluded window; return the park handle when one was acquired.
    fn park_window(&self, pid: i32, window_id: u32, window: &WindowInfo) -> Option<ParkHandle>;

    /// Log one park diagnostic line.
    fn debug_log(&self, message: &str);

    /// Look up the snapshot-cached element at `index`.
    fn cached_element(&self, pid: i32, index: i64) -> Option<ElementHandle>;

    /// Resolve a screenshot pixel coordinate to a screen point.
    fn resolve_screenshot_coordinate(
        &self,
        pid: i32,
        x: f64,
        y: f64,
        window_id: Option<u32>,
    ) -> Option<Point>;

    /// Hit-test the text element at `point`.
    fn text_element_at_point(&self, pid: i32, point: Point) -> Option<ElementHandle>;

    /// Focus an element by setting `AXFocused` true.
    fn focus_element(&self, element: ElementHandle);

    /// Acquire window focus without raising the application.
    fn acquire_window_focus_without_raise(&self, pid: i32, window_id: u32) -> Option<FocusLease>;

    /// Wait `duration` on the injected sleep seam.
    fn sleep(&self, duration: Duration);

    /// Release a window focus lease.
    fn release_focus_lease(&self, lease: FocusLease);

    /// Unpark the parked window.
    fn unpark_window(&self, park: ParkHandle, input_pid: i32);

    /// Run the scroll worker with the original JSON body and resolved pid.
    ///
    /// # Errors
    ///
    /// Return [`PlatformError`] when the platform cannot deliver the scroll.
    fn scroll_worker(&self, pid: i32, body: &str) -> Result<OkResult, PlatformError>;
}

/// Return true when the request names an index or both x and y coordinates.
#[must_use]
pub fn has_scroll_target(index: Option<i64>, x: Option<f64>, y: Option<f64>) -> bool {
    index.is_some() || (x.is_some() && y.is_some())
}

/// Decode the original JSON body for the worker seam.
#[must_use]
pub fn decode_worker_body(body: &str) -> Option<Args> {
    serde_json::from_str::<Args>(body).ok()
}

/// Build the failing result for a worker error text.
#[must_use]
pub fn worker_error(message: &str) -> OkResult {
    failure_result(message.to_owned())
}

/// Return true when `fraction` is strictly below the occlusion threshold.
#[must_use]
pub fn is_occluded(fraction: f64) -> bool {
    fraction < VISIBLE_FRACTION_THRESHOLD
}

/// Build the parked debug-log line for `window_id`.
#[must_use]
pub fn parked_log(window_id: u32) -> String {
    format!("{PARK_LOG_PREFIX}{window_id}")
}

/// Build the no-park debug-log line for `window_id` and `occluded`.
#[must_use]
pub fn no_park_log(window_id: u32, occluded: bool) -> String {
    format!("{NO_PARK_LOG_PREFIX}{window_id}{OCCLUDED_SUFFIX}{occluded}")
}

/// Run one `scroll` request through the injected host.
#[must_use]
pub fn scroll(
    request: &ScrollRequest,
    host: &dyn ScrollHost,
    control: &ScrollControl<'_>,
) -> OkResult {
    if let Some(result) = stop_result(control) {
        return result;
    }
    let Some(window) = host.resolve_window(request.pid) else {
        return worker_result(request, host);
    };
    let Some(fraction) = host.window_visible_fraction(window.window_id) else {
        return failure_result(ERROR_VISIBILITY_UNAVAILABLE.to_owned());
    };
    let occluded = is_occluded(fraction);
    if occluded {
        if let Some(park) = host.park_window(request.pid, window.window_id, &window) {
            return parked_scroll(request, &window, park, host, control);
        }
    }
    host.debug_log(&no_park_log(window.window_id, occluded));
    worker_result(request, host)
}

fn parked_scroll(
    request: &ScrollRequest,
    window: &WindowInfo,
    park: ParkHandle,
    host: &dyn ScrollHost,
    control: &ScrollControl<'_>,
) -> OkResult {
    host.debug_log(&parked_log(window.window_id));
    let input_pid = focus_pid(window, request.pid);
    let _park = ParkGuard {
        host,
        park,
        input_pid,
    };
    focus_target(request, host);
    let _lease = host
        .acquire_window_focus_without_raise(input_pid, window.window_id)
        .map(|lease| FocusLeaseGuard { host, lease });
    host.sleep(PARK_SETTLE_DELAY);
    if let Some(result) = stop_result(control) {
        return result;
    }
    worker_result(request, host)
}

fn focus_pid(window: &WindowInfo, resolved_pid: i32) -> i32 {
    if window.pid > 0 {
        window.pid
    } else {
        resolved_pid
    }
}

fn focus_target(request: &ScrollRequest, host: &dyn ScrollHost) {
    if let Some(element) = indexed_target(request, host) {
        host.focus_element(element);
        return;
    }
    if let Some(element) = coordinate_target(request, host) {
        host.focus_element(element);
    }
}

fn indexed_target(request: &ScrollRequest, host: &dyn ScrollHost) -> Option<ElementHandle> {
    let index = request.index?;
    host.cached_element(request.pid, index)
}

fn coordinate_target(request: &ScrollRequest, host: &dyn ScrollHost) -> Option<ElementHandle> {
    let point = resolve_point(request, host)?;
    host.text_element_at_point(request.pid, point)
}

fn resolve_point(request: &ScrollRequest, host: &dyn ScrollHost) -> Option<Point> {
    let x = request.x?;
    let y = request.y?;
    host.resolve_screenshot_coordinate(request.pid, x, y, request.window_id)
}

fn worker_result(request: &ScrollRequest, host: &dyn ScrollHost) -> OkResult {
    match host.scroll_worker(request.pid, &request.body) {
        Ok(result) => result,
        Err(error) => failure_result(error.to_string()),
    }
}

fn stop_result(control: &ScrollControl<'_>) -> Option<OkResult> {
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

struct ParkGuard<'a> {
    host: &'a dyn ScrollHost,
    park: ParkHandle,
    input_pid: i32,
}

impl Drop for ParkGuard<'_> {
    fn drop(&mut self) {
        self.host.unpark_window(self.park, self.input_pid);
    }
}

struct FocusLeaseGuard<'a> {
    host: &'a dyn ScrollHost,
    lease: FocusLease,
}

impl Drop for FocusLeaseGuard<'_> {
    fn drop(&mut self) {
        self.host.release_focus_lease(self.lease);
    }
}

#[cfg(test)]
mod tests;

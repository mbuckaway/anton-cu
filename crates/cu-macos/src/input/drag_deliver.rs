// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS `drag` host over the existing AX reader and pid-scoped input
//! layer (RE4 RT44).
//!
//! The window frame reuses the AX application-window read. The role hit test
//! and the `AXPosition` write follow the recovered title-bar gate. The
//! synthetic `bgDrag` path freezes the fixture-pinned pid-scoped sequence
//! under RD-30/D-33: one left down, interpolated left-dragged moves, one left
//! up, using only pid-scoped delivery. It gates on the SkyLight
//! window-location availability predicate from the existing `skylight` bundle:
//! an unavailable or missing symbol returns [`PlatformError::Unavailable`] and
//! makes no post. No global post, low-level HID call or cursor warp exists
//! here.

use std::fmt;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use cu_core::input::drag::{
    DragArgsError, DragHost, DragRequest, Point, WindowElement, validate_drag_request,
};
use cu_core::platform::{PlatformError, WindowBounds};
use cu_core::tools::click::Button;

use crate::ffi::RawAxWindow;
use crate::input::post::{EventSpec, PostError};
use crate::input::type_text::string_from_raw;
use crate::skylight::Skylight;

/// The recovered `recordAction` kind for the synthetic drag path.
pub const RECORD_ACTION_KIND: u8 = 5;

/// The per-call AX messaging timeout in seconds.
const AX_TIMEOUT_SECONDS: f32 = 0.2;

/// The AX role attribute read for the title-bar hit test.
const ROLE_ATTRIBUTE: &str = "AXRole";

/// The AX position attribute written by the title-bar move.
const AX_POSITION_ATTRIBUTE: &str = "AXPosition";

type WindowFrameFn = dyn Fn(i32, Option<u32>) -> Option<WindowBounds> + Send + Sync;
type RoleFn = dyn Fn(i32, Point) -> Option<String> + Send + Sync;
type AxWindowFn = dyn Fn(i32) -> Option<WindowElement> + Send + Sync;
type AxPositionFn = dyn Fn(WindowElement) -> Option<Point> + Send + Sync;
type SetAxPositionFn = dyn Fn(WindowElement, Point) -> Result<(), PlatformError> + Send + Sync;
type SleepFn = dyn Fn(Duration) + Send + Sync;
type WindowLocationFn = dyn Fn() -> bool + Send + Sync;
type PostSyntheticFn = dyn Fn(&DragRequest) -> Result<(), PlatformError> + Send + Sync;

/// Hold the injected callbacks that back [`MacDragHost`].
///
/// Each field is a callback value injected into the adapter, not a trait
/// double; the mockall-mocked I/O boundary is the core `DragHost` trait in
/// `cu-core`, so these adapter tests assert exact delegation through the
/// injected callback values rather than a `mockall` mock.
#[derive(Clone)]
pub(crate) struct DragSeams {
    pub(crate) window_frame: Arc<WindowFrameFn>,
    pub(crate) role_at_point: Arc<RoleFn>,
    pub(crate) ax_window: Arc<AxWindowFn>,
    pub(crate) ax_position: Arc<AxPositionFn>,
    pub(crate) set_ax_position: Arc<SetAxPositionFn>,
    pub(crate) sleep: Arc<SleepFn>,
    pub(crate) window_location_available: Arc<WindowLocationFn>,
    pub(crate) post_synthetic: Arc<PostSyntheticFn>,
}

/// The macOS host that implements the core `drag` seam.
#[derive(Clone)]
pub struct MacDragHost {
    seams: DragSeams,
}

impl fmt::Debug for MacDragHost {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MacDragHost")
            .finish_non_exhaustive()
    }
}

impl MacDragHost {
    /// Build the host wired to the live macOS platform seams.
    #[must_use]
    pub fn system() -> Self {
        Self {
            seams: system_seams(),
        }
    }

    #[cfg(test)]
    fn with_seams(seams: DragSeams) -> Self {
        Self { seams }
    }
}

impl DragHost for MacDragHost {
    fn window_frame(&self, pid: i32, window_id: Option<u32>) -> Option<WindowBounds> {
        (self.seams.window_frame)(pid, window_id)
    }

    fn role_at_point(&self, pid: i32, point: Point) -> Option<String> {
        (self.seams.role_at_point)(pid, point)
    }

    fn ax_window(&self, pid: i32) -> Option<WindowElement> {
        (self.seams.ax_window)(pid)
    }

    fn ax_position(&self, element: WindowElement) -> Option<Point> {
        (self.seams.ax_position)(element)
    }

    fn set_ax_position(&self, element: WindowElement, point: Point) -> Result<(), PlatformError> {
        (self.seams.set_ax_position)(element, point)
    }

    fn sleep(&self, duration: Duration) {
        (self.seams.sleep)(duration);
    }

    fn synthetic_drag(&self, request: &DragRequest) -> Result<(), PlatformError> {
        let available = (self.seams.window_location_available)();
        deliver_synthetic_with(request, available, |seen| (self.seams.post_synthetic)(seen))
    }
}

/// Deliver the synthetic drag only when the SkyLight window-location gate is
/// available.
///
/// # Errors
///
/// Return [`PlatformError::Unavailable`] when the gate is false, or propagate
/// the post callback error.
pub(crate) fn deliver_synthetic_with(
    request: &DragRequest,
    window_location_available: bool,
    post: impl FnOnce(&DragRequest) -> Result<(), PlatformError>,
) -> Result<(), PlatformError> {
    if !window_location_available {
        return Err(PlatformError::Unavailable);
    }
    post(request)
}

/// Resolve the AX role at `point` through an injected hit test and role read.
pub(crate) fn role_at_point_with<H>(
    point: Point,
    element_at: impl FnOnce(Point) -> Option<H>,
    role_of: impl FnOnce(&H) -> Option<String>,
) -> Option<String> {
    element_at(point).and_then(|element| role_of(&element))
}

/// Map an AX frame `[x, y, width, height]` to its origin point.
pub(crate) fn position_from_frame(frame: Option<[f64; 4]>) -> Option<Point> {
    let frame = frame?;
    Some(Point {
        x: *frame.first()?,
        y: *frame.get(1)?,
    })
}

/// Select the first window element handle from an ordered window list.
pub(crate) fn first_window_element(elements: Vec<WindowElement>) -> Option<WindowElement> {
    elements.into_iter().next()
}

/// Write the AX position of `element` through an injected setter.
///
/// # Errors
///
/// Return the setter error when the attribute write fails.
pub(crate) fn set_ax_position_with(
    element: WindowElement,
    point: Point,
    setter: impl FnOnce(WindowElement, [f64; 2]) -> Result<(), PlatformError>,
) -> Result<(), PlatformError> {
    setter(element, [point.x, point.y])
}

/// Hold the documented `bgDrag` orchestration callbacks.
pub(crate) struct SyntheticDragOps<'a> {
    pub(crate) window_location_available: bool,
    pub(crate) note_delivery: &'a dyn Fn(i32),
    pub(crate) begin_activation: &'a dyn Fn(i32) -> bool,
    pub(crate) end_activation: &'a dyn Fn(i32, bool),
    pub(crate) post: &'a dyn Fn(&DragRequest) -> Result<(), PlatformError>,
}

/// Run the documented `bgDrag` orchestration: SkyLight gate, focus-steal note,
/// front-gated activation span, post callback and activation end.
///
/// # Errors
///
/// Return [`PlatformError::Unavailable`] when the SkyLight window-location
/// gate is false, or propagate the post callback error.
pub(crate) fn deliver_bg_drag_with(
    request: &DragRequest,
    ops: &SyntheticDragOps<'_>,
) -> Result<(), PlatformError> {
    if !ops.window_location_available {
        return Err(PlatformError::Unavailable);
    }
    (ops.note_delivery)(request.pid);
    let activated = (ops.begin_activation)(request.pid);
    let result = (ops.post)(request);
    (ops.end_activation)(request.pid, activated);
    result
}

fn system_seams() -> DragSeams {
    DragSeams {
        window_frame: Arc::new(system_window_frame),
        role_at_point: Arc::new(system_role_at_point),
        ax_window: Arc::new(system_ax_window),
        ax_position: Arc::new(system_ax_position),
        set_ax_position: Arc::new(system_set_ax_position),
        sleep: Arc::new(std::thread::sleep),
        window_location_available: Arc::new(system_window_location_available),
        post_synthetic: Arc::new(system_post_synthetic),
    }
}

fn system_window_frame(pid: i32, window_id: Option<u32>) -> Option<WindowBounds> {
    let windows = crate::ffi::copy_application_windows(pid, AX_TIMEOUT_SECONDS).ok()?;
    window_bounds_from_windows(&windows, window_id)
}

fn system_role_at_point(pid: i32, point: Point) -> Option<String> {
    role_at_point_with(
        point,
        |point| crate::ffi::element_at_position(pid, [point.x, point.y]),
        |element| string_from_raw(crate::ffi::copy_attribute_raw(element, ROLE_ATTRIBUTE).1),
    )
}

fn system_ax_window(pid: i32) -> Option<WindowElement> {
    let elements = crate::ffi::copy_window_elements(pid, AX_TIMEOUT_SECONDS).ok()?;
    let handles: Vec<WindowElement> = elements
        .into_iter()
        .map(|element| WindowElement(crate::ffi::intern_element(element)))
        .collect();
    first_window_element(handles)
}

fn system_ax_position(element: WindowElement) -> Option<Point> {
    let target = crate::ffi::element_by_handle(element.0)?;
    position_from_frame(crate::ffi::element_frame(&target))
}

fn system_set_ax_position(element: WindowElement, point: Point) -> Result<(), PlatformError> {
    set_ax_position_with(element, point, |element, point| {
        let target = crate::ffi::element_by_handle(element.0).ok_or(PlatformError::Unavailable)?;
        crate::ffi::set_point_attribute(&target, AX_POSITION_ATTRIBUTE, point)
            .map_err(PlatformError::from)
    })
}

/// Pick the matching AX window frame, or the first complete frame without a
/// window id.
#[must_use]
pub(crate) fn window_bounds_from_windows(
    windows: &[RawAxWindow],
    window_id: Option<u32>,
) -> Option<WindowBounds> {
    let window = windows.iter().find(|window| {
        let selected = match window_id {
            Some(id) => window.window_id == Some(id),
            None => window.window_id.is_some(),
        };
        selected && window.position.is_some() && window.size.is_some()
    })?;
    let [x, y] = window.position?;
    let [width, height] = window.size?;
    Some(WindowBounds {
        x,
        y,
        width,
        height,
    })
}

fn system_window_location_available() -> bool {
    static BUNDLE: OnceLock<Skylight> = OnceLock::new();
    BUNDLE
        .get_or_init(Skylight::new)
        .window_location_available()
}

fn system_post_synthetic(request: &DragRequest) -> Result<(), PlatformError> {
    let window_location_available = system_window_location_available();
    let note_delivery = |_pid: i32| {
        // noteDeliveryForFocusStealWatch records focus-steal telemetry only;
        // its body is not in the p4 notes, so only the call site is kept.
    };
    let begin_activation = |pid: i32| pid > 0 && crate::ffi::activate_no_raise(pid, None).is_ok();
    let end_activation = |_pid: i32, _activated: bool| {
        // withFrontGatedProcessActivation's end closure body is not in the p4
        // notes.
    };
    let post = |request: &DragRequest| post_bg_drag_outlined(request);
    let ops = SyntheticDragOps {
        window_location_available,
        note_delivery: &note_delivery,
        begin_activation: &begin_activation,
        end_activation: &end_activation,
        post: &post,
    };
    deliver_bg_drag_with(request, &ops)
}

/// Hold one synthetic drag sequence and its pre-event delays.
pub(crate) struct DragPlan {
    /// The ordered pid-scoped event descriptions.
    pub(crate) specs: Vec<EventSpec>,
    /// The delay before each event, when non-zero.
    pub(crate) delays: Vec<Option<Duration>>,
}

fn positive_millis(value: Option<i64>) -> Option<Duration> {
    value
        .and_then(|millis| u64::try_from(millis).ok())
        .filter(|millis| *millis > 0)
        .map(Duration::from_millis)
}

fn click_spec(point: Point, mouse_down: bool) -> EventSpec {
    EventSpec::Click {
        x: point.x,
        y: point.y,
        button: Button::Left,
        click_state: 1,
        mouse_down,
    }
}

/// Build the fixture-pinned synthetic drag sequence for `request`.
///
/// The sequence is one left down at `from`, `steps - 1` interpolated left
/// dragged moves ending at `to`, and one left up at `to`. The final move lands
/// on the endpoint; the earlier moves use `k / steps` fractions (RD-30/D-33).
/// The request ranges are validated before any allocation.
///
/// # Errors
///
/// Return [`DragArgsError`] when `steps`, `hold_ms` or `step_ms` is out of
/// range.
pub(crate) fn drag_plan(request: &DragRequest) -> Result<DragPlan, DragArgsError> {
    validate_drag_request(request)?;
    let steps = request.steps;
    let move_count = usize::try_from(steps.checked_sub(1).ok_or(DragArgsError::StepsOutOfRange)?)
        .map_err(|_| DragArgsError::StepsOutOfRange)?;
    let denominator = i32::try_from(steps).map_or(f64::MAX, f64::from);
    let capacity = move_count.saturating_add(2);
    let mut specs = Vec::with_capacity(capacity);
    let mut delays = Vec::with_capacity(capacity);
    specs.push(click_spec(request.from, true));
    delays.push(None);
    let hold = positive_millis(request.hold_ms);
    let step = positive_millis(request.step_ms);
    for index in 1..=move_count {
        let fraction = if index == move_count {
            1.0
        } else {
            index as f64 / denominator
        };
        let point = Point {
            x: request.from.x + (request.to.x - request.from.x) * fraction,
            y: request.from.y + (request.to.y - request.from.y) * fraction,
        };
        specs.push(EventSpec::Drag {
            x: point.x,
            y: point.y,
            click_state: 1,
        });
        delays.push(if index == 1 { hold } else { step });
    }
    specs.push(click_spec(request.to, false));
    delays.push(None);
    Ok(DragPlan { specs, delays })
}

/// Post the synthetic drag sequence to `pid` through injected post and sleep.
///
/// # Errors
///
/// Return [`PlatformError::Denied`] for a non-positive pid or an invalid
/// request range, or map the first post failure to
/// [`PlatformError::Unavailable`].
pub(crate) fn post_bg_drag_with(
    request: &DragRequest,
    mut post: impl FnMut(i32, &EventSpec) -> Result<(), PostError>,
    mut sleep: impl FnMut(Duration),
) -> Result<(), PlatformError> {
    if request.pid <= 0 {
        return Err(PlatformError::Denied);
    }
    let plan = drag_plan(request).map_err(|_| PlatformError::Denied)?;
    for (spec, delay) in plan.specs.iter().zip(&plan.delays) {
        if let Some(delay) = delay {
            sleep(*delay);
        }
        post(request.pid, spec).map_err(PlatformError::from)?;
    }
    Ok(())
}

fn post_bg_drag_outlined(request: &DragRequest) -> Result<(), PlatformError> {
    post_bg_drag_with(request, crate::ffi::deliver_spec, std::thread::sleep)
}

#[cfg(test)]
mod tests;

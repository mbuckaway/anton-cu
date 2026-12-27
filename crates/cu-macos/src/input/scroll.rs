// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS `scroll` host over the accessibility reader and pid-scoped input
//! layer (RE4 RT40).
//!
//! The window visibility fraction, park/unpark flow, focus lease tracker,
//! screenshot coordinate resolution, text-element hit test and the documented
//! native scroll worker path are implemented as safe wrappers over injected
//! callbacks; every platform C call lives in the `ffi` module (RS-7). No global
//! post, low-level HID call or cursor warp exists here.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use cu_core::input::scroll::{
    ERROR_MOVEMENT_UNVERIFIED, ERROR_NEEDS_TARGET, ERROR_NO_MOVEMENT,
    ERROR_NO_WINDOW_ROUTED_TARGET, ElementHandle, FocusLease, ParkHandle, Point, ScrollHost,
    WindowInfo, decode_worker_body, has_scroll_target, worker_error,
};
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;
use objc2_app_kit::NSWorkspace;

use crate::ax::chromium::{SystemBundleInfo, classify_app_pid};
use crate::ffi::{AxElement, RawAxWindow, RawCgWindowInfo};
use crate::input::type_text::string_from_raw;

/// The per-call AX messaging timeout in seconds.
const AX_TIMEOUT_SECONDS: f32 = 0.2;

/// The AX messaging timeout used for window element lookup in the park flow.
const AX_PARK_TIMEOUT_SECONDS: f32 = 0.5;

/// The repeated AX scroll action delay (0.08 s).
const AX_SCROLL_REPEAT_DELAY: Duration = Duration::from_millis(80);

/// The scrollbar adjustment delay (0.08 s).
const SCROLLBAR_SETTLE_DELAY: Duration = Duration::from_millis(80);

/// The screenshot anchor frame tolerance (2.0 pt).
const ANCHOR_FRAME_TOLERANCE: f64 = 2.0;

/// The maximum frame-stability retries for a re-homed screenshot anchor.
const ANCHOR_FRAME_RETRIES: usize = 6;

/// The maximum parent walk depth for the text-element hit test.
const MAX_TEXT_ANCESTOR_DEPTH: usize = 16;

/// The text roles accepted by the hit test.
const TEXT_FIELD_ROLES: [&str; 4] = ["AXTextArea", "AXTextField", "AXComboBox", "AXSearchField"];

/// The park margin around the covering window and display (1.0 pt).
const PARK_MARGIN: f64 = 1.0;

/// The environment key that disables the CEF no-park doctrine.
///
/// Provenance: upstream `KIMI_CU_CEF_NO_PARK`.
const CEF_NO_PARK_ENV: &str = "ANTON_CU_CEF_NO_PARK";

type ResolveFn = dyn Fn(i32) -> Option<WindowInfo> + Send + Sync;
type FractionFn = dyn Fn(u32) -> Option<f64> + Send + Sync;
type ParkFn = dyn Fn(i32, u32, &WindowInfo) -> Option<ParkHandle> + Send + Sync;
type LogFn = dyn Fn(&str) + Send + Sync;
type CachedFn = dyn Fn(i32, i64) -> Option<ElementHandle> + Send + Sync;
type CoordinateFn = dyn Fn(i32, f64, f64, Option<u32>) -> Option<Point> + Send + Sync;
type HitTestFn = dyn Fn(i32, Point) -> Option<ElementHandle> + Send + Sync;
type FocusFn = dyn Fn(ElementHandle) -> Result<(), PlatformError> + Send + Sync;
type AcquireFn = dyn Fn(i32, u32) -> Option<FocusLease> + Send + Sync;
type SleepFn = dyn Fn(Duration) + Send + Sync;
type ReleaseFn = dyn Fn(FocusLease) + Send + Sync;
type UnparkFn = dyn Fn(ParkHandle, i32) -> Result<(), PlatformError> + Send + Sync;
type WorkerFn = dyn Fn(i32, &str) -> Result<OkResult, PlatformError> + Send + Sync;

/// Hold the injected callbacks that back [`MacScrollHost`].
///
/// Each field is a callback value injected into the adapter, not a trait
/// double; the mockall-mocked I/O boundary is the core `ScrollHost` trait in
/// `cu-core`, so these adapter tests assert exact delegation through the
/// injected callback values rather than a `mockall` mock.
#[derive(Clone)]
pub(crate) struct ScrollSeams {
    pub(crate) resolve_window: Arc<ResolveFn>,
    pub(crate) window_visible_fraction: Arc<FractionFn>,
    pub(crate) park_window: Arc<ParkFn>,
    pub(crate) debug_log: Arc<LogFn>,
    pub(crate) cached_element: Arc<CachedFn>,
    pub(crate) resolve_screenshot_coordinate: Arc<CoordinateFn>,
    pub(crate) text_element_at_point: Arc<HitTestFn>,
    pub(crate) focus_element: Arc<FocusFn>,
    pub(crate) acquire_window_focus_without_raise: Arc<AcquireFn>,
    pub(crate) sleep: Arc<SleepFn>,
    pub(crate) release_focus_lease: Arc<ReleaseFn>,
    pub(crate) unpark_window: Arc<UnparkFn>,
    pub(crate) scroll_worker: Arc<WorkerFn>,
}

/// The macOS host that implements the core `scroll` seam.
#[derive(Clone)]
pub struct MacScrollHost {
    seams: ScrollSeams,
}

impl fmt::Debug for MacScrollHost {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MacScrollHost")
            .finish_non_exhaustive()
    }
}

impl MacScrollHost {
    /// Build the host wired to the live macOS platform seams.
    #[must_use]
    pub fn system() -> Self {
        Self {
            seams: system_seams(),
        }
    }

    #[cfg(test)]
    fn with_seams(seams: ScrollSeams) -> Self {
        Self { seams }
    }
}

impl ScrollHost for MacScrollHost {
    fn resolve_window(&self, pid: i32) -> Option<WindowInfo> {
        (self.seams.resolve_window)(pid)
    }

    fn window_visible_fraction(&self, window_id: u32) -> Option<f64> {
        (self.seams.window_visible_fraction)(window_id)
    }

    fn park_window(&self, pid: i32, window_id: u32, window: &WindowInfo) -> Option<ParkHandle> {
        (self.seams.park_window)(pid, window_id, window)
    }

    fn debug_log(&self, message: &str) {
        (self.seams.debug_log)(message);
    }

    fn cached_element(&self, pid: i32, index: i64) -> Option<ElementHandle> {
        (self.seams.cached_element)(pid, index)
    }

    fn resolve_screenshot_coordinate(
        &self,
        pid: i32,
        x: f64,
        y: f64,
        window_id: Option<u32>,
    ) -> Option<Point> {
        (self.seams.resolve_screenshot_coordinate)(pid, x, y, window_id)
    }

    fn text_element_at_point(&self, pid: i32, point: Point) -> Option<ElementHandle> {
        (self.seams.text_element_at_point)(pid, point)
    }

    fn focus_element(&self, element: ElementHandle) {
        if let Err(error) = (self.seams.focus_element)(element) {
            (self.seams.debug_log)(&format!("focus element failed: {error}"));
        }
    }

    fn acquire_window_focus_without_raise(&self, pid: i32, window_id: u32) -> Option<FocusLease> {
        (self.seams.acquire_window_focus_without_raise)(pid, window_id)
    }

    fn sleep(&self, duration: Duration) {
        (self.seams.sleep)(duration);
    }

    fn release_focus_lease(&self, lease: FocusLease) {
        (self.seams.release_focus_lease)(lease);
    }

    fn unpark_window(&self, park: ParkHandle, input_pid: i32) {
        if let Err(error) = (self.seams.unpark_window)(park, input_pid) {
            (self.seams.debug_log)(&format!("unpark restore failed: {error}"));
        }
    }

    fn scroll_worker(&self, pid: i32, body: &str) -> Result<OkResult, PlatformError> {
        (self.seams.scroll_worker)(pid, body)
    }
}

fn system_seams() -> ScrollSeams {
    ScrollSeams {
        resolve_window: Arc::new(system_resolve_window),
        window_visible_fraction: Arc::new(system_window_visible_fraction),
        park_window: Arc::new(system_park_window),
        debug_log: Arc::new(|_message| {}),
        cached_element: Arc::new(system_cached_element),
        resolve_screenshot_coordinate: Arc::new(system_resolve_screenshot_coordinate),
        text_element_at_point: Arc::new(system_text_element_at_point),
        focus_element: Arc::new(system_focus_element),
        acquire_window_focus_without_raise: Arc::new(system_acquire_window_focus),
        sleep: Arc::new(std::thread::sleep),
        release_focus_lease: Arc::new(system_release_focus_lease),
        unpark_window: Arc::new(system_unpark_window),
        scroll_worker: Arc::new(system_scroll_worker),
    }
}

fn system_resolve_window(pid: i32) -> Option<WindowInfo> {
    let windows = crate::ffi::copy_application_windows(pid, AX_TIMEOUT_SECONDS).ok()?;
    window_info_from_windows(pid, &windows)
}

/// Pick the first AX window that carries a window-server id.
#[must_use]
pub(crate) fn window_info_from_windows(pid: i32, windows: &[RawAxWindow]) -> Option<WindowInfo> {
    let window_id = windows.iter().find_map(|window| window.window_id)?;
    Some(WindowInfo { window_id, pid })
}

// --- Window visibility fraction -------------------------------------------

fn rect_intersection(left: [f64; 4], right: [f64; 4]) -> Option<[f64; 4]> {
    let min_x = left[0].max(right[0]);
    let min_y = left[1].max(right[1]);
    let max_x = (left[0] + left[2]).min(right[0] + right[2]);
    let max_y = (left[1] + left[3]).min(right[1] + right[3]);
    (max_x > min_x && max_y > min_y).then_some([min_x, min_y, max_x - min_x, max_y - min_y])
}

fn rects_intersect(left: [f64; 4], right: [f64; 4]) -> bool {
    left[0] < right[0] + right[2]
        && right[0] < left[0] + left[2]
        && left[1] < right[1] + right[3]
        && right[1] < left[1] + left[3]
}

/// Compute the visible fraction of `target` above the covering rectangles.
#[must_use]
pub(crate) fn visible_fraction(target: [f64; 4], above: &[[f64; 4]]) -> f64 {
    let width = target[2];
    let height = target[3];
    if width <= 1.0 || height <= 1.0 || above.is_empty() {
        return 1.0;
    }
    let target_max_x = target[0] + width;
    let target_max_y = target[1] + height;
    let clipped: Vec<[f64; 4]> = above
        .iter()
        .filter_map(|rect| rect_intersection(*rect, target))
        .collect();
    let mut ys = vec![target[1], target_max_y];
    for rect in &clipped {
        ys.push(rect[1]);
        ys.push(rect[1] + rect[3]);
    }
    ys.sort_by(|left, right| left.total_cmp(right));
    ys.dedup_by(|left, right| (*left - *right).abs() < f64::EPSILON);
    let mut uncovered = 0.0;
    for band in ys.windows(2) {
        let top = band[0];
        let bottom = band[1];
        let band_height = bottom - top;
        if band_height <= 0.0 {
            continue;
        }
        let mut intervals: Vec<[f64; 2]> = clipped
            .iter()
            .filter(|rect| rect[1] <= top && rect[1] + rect[3] >= bottom)
            .map(|rect| [rect[0], rect[0] + rect[2]])
            .collect();
        intervals.sort_by(|left, right| left[0].total_cmp(&right[0]));
        let mut covered = 0.0;
        let mut cursor = target[0];
        for interval in intervals {
            let start = interval[0].max(cursor);
            let end = interval[1].min(target_max_x);
            if end > start {
                covered += end - start;
                cursor = cursor.max(end);
            }
        }
        uncovered += (width - covered.min(width)).max(0.0) * band_height;
    }
    (uncovered / (width * height)).clamp(0.0, 1.0)
}

/// Compute the visible fraction of `window_id` from raw CGWindow records.
#[must_use]
pub(crate) fn window_visible_fraction_from_windows(
    window_id: u32,
    windows: &[RawCgWindowInfo],
) -> f64 {
    if window_id == 0 {
        return 1.0;
    }
    let retained: Vec<&RawCgWindowInfo> = windows
        .iter()
        .filter(|window| window.layer.is_none() || window.layer == Some(0))
        .collect();
    let Some(target_index) = retained
        .iter()
        .position(|window| window.window_number == Some(i64::from(window_id)))
    else {
        return 0.0;
    };
    let target = retained[target_index];
    let Some(target_bounds) = target.bounds else {
        return 1.0;
    };
    let target_frame = [
        target_bounds.x,
        target_bounds.y,
        target_bounds.width,
        target_bounds.height,
    ];
    let coverers: Vec<[f64; 4]> = retained[..target_index]
        .iter()
        .filter(|window| match target.owner_pid {
            None => true,
            Some(owner) => window.owner_pid != Some(owner),
        })
        .filter_map(|window| window.bounds)
        .map(|bounds| [bounds.x, bounds.y, bounds.width, bounds.height])
        .collect();
    visible_fraction(target_frame, &coverers)
}

fn system_window_visible_fraction(window_id: u32) -> Option<f64> {
    if window_id == 0 {
        return Some(1.0);
    }
    match crate::ffi::copy_on_screen_windows() {
        Ok(windows) => Some(window_visible_fraction_from_windows(window_id, &windows)),
        Err(_) => Some(1.0),
    }
}

// --- Park, unpark and focus tracker ---------------------------------------

/// One front-process serial number and flags snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FrontPsn {
    /// The front process id.
    pub(crate) pid: u32,
    /// The front-process flags.
    pub(crate) flags: u32,
}

/// One covering window record above the hidden host window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CoveringWindow {
    /// The covering window identity.
    pub(crate) window: WindowInfo,
    /// The covering window frame.
    pub(crate) frame: [f64; 4],
}

/// The saved state of one parked window.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OccludedPark {
    /// The host window id.
    pub(crate) host_wid: u32,
    /// The original AX window position.
    pub(crate) original_position: [f64; 2],
    /// The front process snapshot saved before parking.
    pub(crate) front_psn: Option<FrontPsn>,
    /// The fallback window passed to the park call.
    pub(crate) fallback_window: WindowInfo,
    /// The covering window that forced the move.
    pub(crate) covering_window: WindowInfo,
}

type NeverFrontedFn = dyn Fn(i32) -> bool;
type HasCefFn = dyn Fn(i32) -> bool;
type EnvFn = dyn Fn(&str) -> Option<String>;
type FrontPsnFn = dyn Fn() -> Option<FrontPsn>;
type CoveringWindowFn = dyn Fn(i32, u32, &WindowInfo) -> Option<CoveringWindow>;
type AxWindowFn<H> = dyn Fn(i32, u32) -> Option<(H, [f64; 4])>;
type PointDisplayFn = dyn Fn([f64; 2]) -> Option<u32>;
type DisplayBoundsFn = dyn Fn(u32) -> [f64; 4];
type OnlineDisplaysFn = dyn Fn() -> Vec<u32>;
type SetPositionFn<H> = dyn Fn(&H, [f64; 2]) -> bool;
type DebugLogFn = dyn Fn(&str);

/// The injected platform facts and operations for one park attempt.
pub(crate) struct ParkBackend<H> {
    pub(crate) never_fronted: Box<NeverFrontedFn>,
    pub(crate) has_cef: Box<HasCefFn>,
    pub(crate) env: Box<EnvFn>,
    pub(crate) front_psn: Box<FrontPsnFn>,
    pub(crate) covering_window: Box<CoveringWindowFn>,
    pub(crate) ax_window: Box<AxWindowFn<H>>,
    pub(crate) point_display: Box<PointDisplayFn>,
    pub(crate) display_bounds: Box<DisplayBoundsFn>,
    pub(crate) online_displays: Box<OnlineDisplaysFn>,
    pub(crate) set_position: Box<SetPositionFn<H>>,
    pub(crate) debug_log: Box<DebugLogFn>,
}

/// Build the ordered park candidate points around the covering window.
#[must_use]
pub(crate) fn park_candidates(
    ax_frame: [f64; 4],
    covering_frame: [f64; 4],
    display_bounds: [f64; 4],
) -> Vec<[f64; 2]> {
    let cov_min_x = covering_frame[0];
    let cov_min_y = covering_frame[1];
    let cov_max_x = covering_frame[0] + covering_frame[2];
    let cov_max_y = covering_frame[1] + covering_frame[3];
    let disp_min_x = display_bounds[0];
    let disp_min_y = display_bounds[1];
    let disp_max_x = display_bounds[0] + display_bounds[2];
    let disp_max_y = display_bounds[1] + display_bounds[3];
    let ax_width = ax_frame[2];
    let ax_height = ax_frame[3];
    let mut points = Vec::new();
    if cov_max_y + PARK_MARGIN <= disp_max_y {
        points.push([cov_min_x, cov_max_y + PARK_MARGIN - ax_height]);
    }
    if disp_min_y <= cov_min_y - PARK_MARGIN {
        points.push([cov_min_x, cov_min_y - PARK_MARGIN]);
    }
    if disp_min_x <= cov_min_x - PARK_MARGIN {
        points.push([cov_min_x - PARK_MARGIN, cov_min_y]);
    }
    if cov_max_x + PARK_MARGIN <= disp_max_x {
        points.push([cov_max_x + PARK_MARGIN - ax_width, cov_min_y]);
    }
    points
}

/// Pick the first park candidate that intersects an online display.
#[must_use]
pub(crate) fn choose_park_point(
    ax_frame: [f64; 4],
    candidates: &[[f64; 2]],
    displays: &[[f64; 4]],
) -> Option<[f64; 2]> {
    if displays.is_empty() {
        return candidates.first().copied();
    }
    candidates.iter().copied().find(|point| {
        let candidate = [point[0], point[1], ax_frame[2], ax_frame[3]];
        displays
            .iter()
            .any(|display| rects_intersect(candidate, *display))
    })
}

/// Run one park attempt through injected platform callbacks.
pub(crate) fn park_with<H>(
    pid: i32,
    host_wid: u32,
    fallback: &WindowInfo,
    backend: &ParkBackend<H>,
) -> Option<(H, OccludedPark)> {
    if (backend.never_fronted)(pid) {
        (backend.debug_log)(&format!(
            "park=thaw denied: never-fronted policy win={host_wid}"
        ));
        return None;
    }
    let cef_no_park =
        (backend.has_cef)(pid) && (backend.env)(CEF_NO_PARK_ENV).as_deref() != Some("0");
    if cef_no_park {
        (backend.debug_log)(&format!(
            "park=thaw skipped: CEF no-park doctrine win={host_wid}"
        ));
        return None;
    }
    let front_psn = (backend.front_psn)();
    let covering = (backend.covering_window)(pid, host_wid, fallback)?;
    let (ax_element, ax_frame) = (backend.ax_window)(pid, host_wid)?;
    let point_display = (backend.point_display)(frame_midpoint(ax_frame));
    let point_display_bounds = point_display.map(|display| (backend.display_bounds)(display));
    let other_displays: Vec<[f64; 4]> = (backend.online_displays)()
        .into_iter()
        .filter(|display| Some(*display) != point_display)
        .map(|display| (backend.display_bounds)(display))
        .collect();
    let candidates = park_candidates(
        ax_frame,
        covering.frame,
        display_bounds(point_display_bounds),
    );
    let chosen = choose_park_point(ax_frame, &candidates, &other_displays)?;
    if !(backend.set_position)(&ax_element, chosen) {
        return None;
    }
    let park = OccludedPark {
        host_wid,
        original_position: [ax_frame[0], ax_frame[1]],
        front_psn,
        fallback_window: *fallback,
        covering_window: covering.window,
    };
    Some((ax_element, park))
}

/// Return the midpoint of one window frame.
#[must_use]
pub(crate) fn frame_midpoint(frame: [f64; 4]) -> [f64; 2] {
    [frame[0] + frame[2] / 2.0, frame[1] + frame[3] / 2.0]
}

fn display_bounds(point_display: Option<[f64; 4]>) -> [f64; 4] {
    point_display.unwrap_or([f64::INFINITY, f64::INFINITY, 0.0, 0.0])
}

struct ParkedEntry {
    park: OccludedPark,
    element: AxElement,
}

struct ParkState {
    next_id: u64,
    parked_window_ids: Vec<u32>,
    entries: HashMap<u64, ParkedEntry>,
}

impl ParkState {
    fn new() -> Self {
        Self {
            next_id: 1,
            parked_window_ids: Vec::new(),
            entries: HashMap::new(),
        }
    }
}

fn park_state() -> &'static Mutex<ParkState> {
    static STATE: OnceLock<Mutex<ParkState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(ParkState::new()))
}

fn system_has_cef(pid: i32) -> bool {
    let workspace = NSWorkspace::sharedWorkspace();
    let applications = workspace.runningApplications();
    let label = applications
        .iter()
        .find(|application| application.processIdentifier() == pid)
        .map(|application| cu_core::platform::AppLabel {
            bundle_id: application
                .bundleIdentifier()
                .map(|value| value.to_string()),
            name: application.localizedName().map(|value| value.to_string()),
        });
    classify_app_pid(pid, label.as_ref(), &SystemBundleInfo).has_cef
}

fn system_covering_window(
    pid: i32,
    host_wid: u32,
    _fallback: &WindowInfo,
) -> Option<CoveringWindow> {
    let windows = crate::ffi::copy_on_screen_windows().ok()?;
    let host_index = windows.iter().position(|window| {
        window.window_number == Some(i64::from(host_wid))
            && (window.layer.is_none() || window.layer == Some(0))
    })?;
    let host = &windows[host_index];
    let host_bounds = host.bounds?;
    let host_frame = [
        host_bounds.x,
        host_bounds.y,
        host_bounds.width,
        host_bounds.height,
    ];
    let host_owner = host.owner_pid;
    windows[..host_index]
        .iter()
        .find(|window| {
            if window.layer.is_some() && window.layer != Some(0) {
                return false;
            }
            let Some(bounds) = window.bounds else {
                return false;
            };
            if host_owner.is_some() && window.owner_pid == host_owner {
                return false;
            }
            let frame = [bounds.x, bounds.y, bounds.width, bounds.height];
            rects_intersect(frame, host_frame)
        })
        .and_then(|window| {
            let bounds = window.bounds?;
            let window_id = u32::try_from(window.window_number?).ok()?;
            let owner_pid = window.owner_pid.and_then(|value| i32::try_from(value).ok());
            Some(CoveringWindow {
                window: WindowInfo {
                    window_id,
                    pid: owner_pid.unwrap_or(pid),
                },
                frame: [bounds.x, bounds.y, bounds.width, bounds.height],
            })
        })
}

fn system_park_window(pid: i32, window_id: u32, window: &WindowInfo) -> Option<ParkHandle> {
    let backend = ParkBackend {
        never_fronted: Box::new(|_pid| {
            // The neverFrontedByPolicy predicate body is not in the supplied notes.
            false
        }),
        has_cef: Box::new(system_has_cef),
        env: Box::new(cu_core::config::env_value),
        front_psn: Box::new(|| {
            // The SkyLight getFrontPSN return layout is not in the supplied notes.
            None
        }),
        covering_window: Box::new(system_covering_window),
        ax_window: Box::new(|pid, host_wid| {
            let element = crate::ffi::find_window_element(pid, host_wid, AX_PARK_TIMEOUT_SECONDS)?;
            let frame = crate::ffi::element_frame(&element)?;
            Some((element, frame))
        }),
        point_display: Box::new(crate::ffi::display_at_point),
        display_bounds: Box::new(crate::ffi::display_bounds),
        online_displays: Box::new(crate::ffi::online_displays),
        set_position: Box::new(|element, point| {
            crate::ffi::set_point_attribute(element, "AXPosition", point).is_ok()
        }),
        debug_log: Box::new(|_message| {}),
    };
    let (element, park) = park_with(pid, window_id, window, &backend)?;
    let mut state = park_state().lock().unwrap_or_else(PoisonError::into_inner);
    let id = state.next_id;
    state.next_id = state.next_id.saturating_add(1);
    if !state.parked_window_ids.contains(&window_id) {
        state.parked_window_ids.push(window_id);
    }
    state.entries.insert(id, ParkedEntry { park, element });
    Some(ParkHandle(id))
}

/// Restore one parked window position through an injected attribute setter.
pub(crate) fn restore_parked_position_with<H>(
    element: Option<H>,
    position: [f64; 2],
    set_position: impl FnOnce(&H, [f64; 2]) -> Result<(), PlatformError>,
) -> Result<(), PlatformError> {
    let element = element.ok_or(PlatformError::Unavailable)?;
    set_position(&element, position)
}

fn system_unpark_window(park: ParkHandle, _input_pid: i32) -> Result<(), PlatformError> {
    let entry = {
        let mut state = park_state().lock().unwrap_or_else(PoisonError::into_inner);
        let Some(entry) = state.entries.remove(&park.0) else {
            return Ok(());
        };
        state
            .parked_window_ids
            .retain(|window_id| *window_id != entry.park.host_wid);
        entry
    };
    restore_parked_position_with(
        Some(&entry.element),
        entry.park.original_position,
        |element, point| {
            crate::ffi::set_point_attribute(element, "AXPosition", point)
                .map_err(PlatformError::from)
        },
    )
    // restoreCovererAfterOccludedInput and restoreFrontIfUnchanged bodies are
    // not in the supplied decompilation notes, so no coverer or front restore
    // bytes are invented here.
}

/// Track active no-raise window focus leases.
#[derive(Debug, Default)]
pub(crate) struct FocusTracker {
    tracked: Option<(i32, u32)>,
    token: u32,
    next_id: u64,
    active: Vec<(u64, i32, u32)>,
}

impl FocusTracker {
    /// Acquire one lease, reasserting when the same window is already tracked.
    pub(crate) fn acquire(
        &mut self,
        pid: i32,
        window: u32,
        mut reassert: impl FnMut(),
    ) -> FocusLease {
        if self.tracked == Some((pid, window)) && self.token > 0 {
            reassert();
        }
        self.next_id = self.next_id.saturating_add(1).max(1);
        let id = self.next_id;
        self.active.push((id, pid, window));
        self.tracked = Some((pid, window));
        self.token = self.token.saturating_add(1);
        FocusLease(id)
    }

    /// Release one lease and clear the tracked window when none remain.
    pub(crate) fn release(&mut self, lease: FocusLease) {
        self.active.retain(|(id, _, _)| *id != lease.0);
        if self.active.is_empty() {
            self.tracked = None;
            self.token = 0;
        }
    }
}

fn focus_tracker() -> &'static Mutex<FocusTracker> {
    static TRACKER: OnceLock<Mutex<FocusTracker>> = OnceLock::new();
    TRACKER.get_or_init(|| Mutex::new(FocusTracker::default()))
}

fn system_acquire_window_focus(pid: i32, window_id: u32) -> Option<FocusLease> {
    let mut tracker = focus_tracker()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    Some(tracker.acquire(pid, window_id, || {}))
}

fn system_release_focus_lease(lease: FocusLease) {
    focus_tracker()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .release(lease);
}

// --- Cached elements, hit test and screenshot coordinates -----------------

fn system_cached_element(pid: i32, index: i64) -> Option<ElementHandle> {
    crate::ffi::cached_element_handle(pid, index).map(ElementHandle)
}

/// Focus one element through an injected attribute setter.
pub(crate) fn focus_element_with<H>(
    element: Option<H>,
    set_focused: impl FnOnce(&H) -> Result<(), PlatformError>,
) -> Result<(), PlatformError> {
    let element = element.ok_or(PlatformError::Unavailable)?;
    set_focused(&element)
}

fn system_focus_element(element: ElementHandle) -> Result<(), PlatformError> {
    focus_element_with(crate::ffi::element_by_handle(element.0), |target| {
        crate::ffi::set_bool_attribute(target, "AXFocused", true).map_err(PlatformError::from)
    })
}

fn ax_role(element: &AxElement) -> Option<String> {
    string_from_raw(crate::ffi::copy_attribute_raw(element, "AXRole").1)
}

/// Walk the given element and its parents for a text-field role.
pub(crate) fn text_element_at_point_with<H: Clone>(
    element: Option<H>,
    role: impl Fn(&H) -> Option<String>,
    parent: impl Fn(&H) -> Option<H>,
) -> Option<H> {
    let mut current = element?;
    for _ in 0..MAX_TEXT_ANCESTOR_DEPTH {
        if role(&current).is_some_and(|value| TEXT_FIELD_ROLES.contains(&value.as_str())) {
            return Some(current);
        }
        current = parent(&current)?;
    }
    None
}

fn system_text_element_at_point(pid: i32, point: Point) -> Option<ElementHandle> {
    let hit = crate::ffi::element_at_position(pid, [point.x, point.y])?;
    let found = text_element_at_point_with(Some(hit), ax_role, crate::ffi::parent_element)?;
    Some(ElementHandle(crate::ffi::intern_element(found)))
}

/// One cached screenshot anchor geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ScreenshotAnchor {
    /// The anchored window id.
    pub(crate) window_id: u32,
    /// The window frame origin at capture time.
    pub(crate) origin: [f64; 2],
    /// The window frame size at capture time.
    pub(crate) size: [f64; 2],
    /// The screenshot pixel dimensions.
    pub(crate) image: [f64; 2],
}

/// The typed failure of one screenshot coordinate resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CoordinateError {
    /// The renderer-specific coordinate diagnostic refused the resolve.
    Renderer,
    /// No screenshot anchor is cached for the window.
    MissingAnchor,
    /// The pixel coordinate lies outside the anchored screenshot.
    Outside,
    /// The anchored window no longer exists.
    WindowGone,
    /// The anchored window moved or resized since the screenshot.
    WindowMoved,
}

type RendererErrorFn = dyn Fn(i32, Option<u32>) -> Option<String>;
type AnchorFn = dyn Fn(i32, Option<u32>) -> Option<ScreenshotAnchor>;
type LiveFrameFn = dyn Fn(i32, Option<u32>) -> Option<[f64; 4]>;
type ClearAnchorFn = dyn Fn(i32, Option<u32>);
type SleepDurationFn = dyn Fn(Duration);

/// The injected platform facts and operations for one coordinate resolve.
pub(crate) struct CoordinateBackend {
    pub(crate) renderer_error: Box<RendererErrorFn>,
    pub(crate) anchor: Box<AnchorFn>,
    pub(crate) live_frame: Box<LiveFrameFn>,
    pub(crate) clear_anchor: Box<ClearAnchorFn>,
    pub(crate) sleep: Box<SleepDurationFn>,
    pub(crate) debug_log: Box<DebugLogFn>,
}

fn frames_match(left: [f64; 4], right: [f64; 4]) -> bool {
    left.iter()
        .zip(right.iter())
        .all(|(a, b)| (a - b).abs() <= ANCHOR_FRAME_TOLERANCE)
}

/// Resolve one screenshot pixel coordinate through injected platform facts.
///
/// # Errors
///
/// Return the [`CoordinateError`] variant for the first failed check.
pub(crate) fn resolve_coordinate_with(
    pid: i32,
    x: f64,
    y: f64,
    window_id: Option<u32>,
    backend: &CoordinateBackend,
) -> Result<Point, CoordinateError> {
    if (backend.renderer_error)(pid, window_id).is_some() {
        return Err(CoordinateError::Renderer);
    }
    let anchor = (backend.anchor)(pid, window_id).ok_or(CoordinateError::MissingAnchor)?;
    if x < 0.0 || y < 0.0 || x >= anchor.image[0] || y >= anchor.image[1] {
        return Err(CoordinateError::Outside);
    }
    let anchor_frame = [
        anchor.origin[0],
        anchor.origin[1],
        anchor.size[0],
        anchor.size[1],
    ];
    let mut frame = (backend.live_frame)(pid, window_id).ok_or(CoordinateError::WindowGone)?;
    let mut retries = ANCHOR_FRAME_RETRIES;
    while !frames_match(frame, anchor_frame) {
        if retries == 0 {
            (backend.clear_anchor)(pid, window_id);
            let _current =
                (backend.live_frame)(pid, window_id).ok_or(CoordinateError::WindowGone)?;
            (backend.debug_log)(&format!(
                "reanchor window_id={} moved or resized",
                window_id.unwrap_or(0)
            ));
            return Err(CoordinateError::WindowMoved);
        }
        (backend.sleep)(AX_SCROLL_REPEAT_DELAY);
        frame = (backend.live_frame)(pid, window_id).ok_or(CoordinateError::WindowGone)?;
        retries -= 1;
    }
    let screen_x = anchor.origin[0] + (x / anchor.image[0]) * anchor.size[0];
    let screen_y = anchor.origin[1] + (y / anchor.image[1]) * anchor.size[1];
    Ok(Point {
        x: screen_x,
        y: screen_y,
    })
}

fn system_live_window_frame(pid: i32, window_id: Option<u32>) -> Option<[f64; 4]> {
    let window_id = window_id?;
    let element = crate::ffi::find_window_element(pid, window_id, AX_TIMEOUT_SECONDS)?;
    crate::ffi::element_frame(&element)
}

/// Convert one recorded screenshot anchor into the scroll anchor geometry.
#[must_use]
pub(crate) fn screenshot_anchor_from_record(
    window_id: Option<u32>,
    record: Option<crate::input::drag_paths_deliver::AnchorRecord>,
) -> Option<ScreenshotAnchor> {
    let record = record?;
    Some(ScreenshotAnchor {
        window_id: window_id.or(record.window_id)?,
        origin: [record.frame.x, record.frame.y],
        size: [record.frame.width, record.frame.height],
        image: record.image,
    })
}

fn system_resolve_screenshot_coordinate(
    pid: i32,
    x: f64,
    y: f64,
    window_id: Option<u32>,
) -> Option<Point> {
    let backend = CoordinateBackend {
        renderer_error: Box::new(|_pid, _window| {
            // rendererScreenshotCoordinateError is not in the supplied notes.
            None
        }),
        anchor: Box::new(|pid, window_id| {
            screenshot_anchor_from_record(
                window_id,
                crate::input::drag_paths_deliver::screenshot_anchor_record(pid, window_id),
            )
        }),
        live_frame: Box::new(system_live_window_frame),
        clear_anchor: Box::new(crate::input::drag_paths_deliver::clear_screenshot_anchor),
        sleep: Box::new(std::thread::sleep),
        debug_log: Box::new(|_message| {}),
    };
    resolve_coordinate_with(pid, x, y, window_id, &backend).ok()
}

// --- Scroll vector and worker ---------------------------------------------

fn clamp_i32(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

/// The computed scroll deltas for one scroll call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ScrollVector {
    /// The vertical scroll delta.
    pub(crate) dy: i32,
    /// The horizontal scroll delta.
    pub(crate) dx: i32,
    /// The absolute page count, when the call carried a page.
    pub(crate) pages: Option<i32>,
    /// The wheel-event vertical delta.
    pub(crate) wheel_dy: i32,
    /// The wheel-event horizontal delta.
    pub(crate) wheel_dx: i32,
}

/// Compute the scroll vector for one page or delta scroll.
#[must_use]
pub(crate) fn scroll_vector(page: Option<i64>, dy: Option<i64>, dx: Option<i64>) -> ScrollVector {
    match page {
        Some(page) => {
            let page = clamp_i32(page);
            let magnitude = page.checked_abs().unwrap_or(i32::MAX);
            ScrollVector {
                dy: page,
                dx: 0,
                pages: Some(magnitude),
                wheel_dy: crate::ffi::saturating_mul_i32(page, 10),
                wheel_dx: 0,
            }
        }
        None => {
            let dy = dy.map(clamp_i32).unwrap_or(0);
            let dx = dx.map(clamp_i32).unwrap_or(0);
            ScrollVector {
                dy,
                dx,
                pages: None,
                wheel_dy: dy,
                wheel_dx: dx,
            }
        }
    }
}

/// Return the number of repeated scroll actions for `vector`.
#[must_use]
pub(crate) fn scroll_action_repeats(vector: &ScrollVector) -> u64 {
    match vector.pages {
        Some(pages) => u64::try_from(pages).unwrap_or(0),
        None => u64::from(vector.dy != 0 || vector.dx != 0),
    }
}

/// Return the native wheel fallback vertical delta.
#[must_use]
pub(crate) fn native_wheel_fallback_dy(vector: &ScrollVector) -> i32 {
    if vector.pages.is_none() {
        vector.wheel_dy
    } else {
        crate::ffi::saturating_mul_i32(vector.dy, 30)
    }
}

/// Return the legacy AX web scroll amount, when applicable.
#[must_use]
pub(crate) fn web_ax_scroll_amount(page: Option<i32>, dy: i32) -> Option<i32> {
    page.is_none().then_some(dy)
}

/// Convert one page count into screen pixels for a window height.
#[must_use]
pub(crate) fn coordinate_page_pixels(page: i32, window_height: f64) -> Option<i32> {
    if page == 0 || !window_height.is_finite() || window_height < 1.0 {
        return None;
    }
    let pixels = (f64::from(page) * window_height).round();
    if pixels >= f64::from(i32::MAX) {
        Some(i32::MAX)
    } else if pixels <= f64::from(i32::MIN) {
        Some(i32::MIN)
    } else {
        Some(pixels as i32)
    }
}

/// The movement status of one scroll delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScrollMovementStatus {
    /// The scroll moved observably.
    Moved,
    /// The scroll did not move.
    NotMoved,
    /// The action ran but movement could not be verified.
    Unverified,
}

/// Map an element scroll action outcome and signatures to a movement status.
#[must_use]
pub(crate) fn element_scroll_movement_status(
    action_moved: bool,
    before: Option<&str>,
    after: Option<&str>,
) -> ScrollMovementStatus {
    if let (Some(before), Some(after)) = (before, after) {
        if before != after {
            return ScrollMovementStatus::Moved;
        }
    }
    if action_moved {
        ScrollMovementStatus::Unverified
    } else {
        ScrollMovementStatus::NotMoved
    }
}

/// Map native scroll signatures before and after to a movement status.
#[must_use]
pub(crate) fn native_scroll_movement_status(
    before: Option<&str>,
    after: Option<&str>,
) -> ScrollMovementStatus {
    match (before, after) {
        (Some(before), Some(after)) if before == after => ScrollMovementStatus::NotMoved,
        (Some(_), Some(_)) => ScrollMovementStatus::Moved,
        _ => ScrollMovementStatus::Unverified,
    }
}

fn scroll_result(ok: bool) -> OkResult {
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

/// Build the worker `OkResult` for one movement status.
#[must_use]
pub(crate) fn scroll_movement_result(
    status: ScrollMovementStatus,
    no_movement_error: &str,
) -> OkResult {
    match status {
        ScrollMovementStatus::Moved => scroll_result(true),
        ScrollMovementStatus::NotMoved => worker_error(no_movement_error),
        ScrollMovementStatus::Unverified => {
            let mut result = scroll_result(true);
            result.verification_required = Some("screenshot".to_owned());
            result.message = Some(ERROR_MOVEMENT_UNVERIFIED.to_owned());
            result
        }
    }
}

type WindowFrameFn = dyn Fn(i32, u32) -> Option<[f64; 4]>;
type AxScrollFn = dyn Fn(i32, ElementHandle, i32, i32) -> bool;
type ElementSignatureFn = dyn Fn(i32, ElementHandle) -> Option<String>;
type BgScrollFn = dyn Fn(&WindowInfo, Point, i32, i32, bool) -> Result<(), PlatformError>;
type NativeSignatureFn = dyn Fn(i32, f64, f64) -> Option<String>;

/// The injected platform operations for one scroll worker call.
pub(crate) struct WorkerBackend {
    pub(crate) cached_element: Box<CachedFn>,
    pub(crate) resolve_element: Box<CachedFn>,
    pub(crate) resolve_window: Box<ResolveFn>,
    pub(crate) resolve_coordinate: Box<CoordinateFn>,
    pub(crate) window_frame: Box<WindowFrameFn>,
    pub(crate) ax_scroll: Box<AxScrollFn>,
    pub(crate) element_signature: Box<ElementSignatureFn>,
    pub(crate) bg_scroll: Box<BgScrollFn>,
    pub(crate) native_signature: Box<NativeSignatureFn>,
    pub(crate) sleep: Box<SleepDurationFn>,
}

/// Run the documented native scroll worker path through injected callbacks.
///
/// # Errors
///
/// Return [`PlatformError::Unavailable`] for a missing snapshot element or an
/// undocumented page-scroll fallback, or propagate a platform scroll failure.
pub(crate) fn run_scroll_worker(
    pid: i32,
    body: &str,
    backend: &WorkerBackend,
) -> Result<OkResult, PlatformError> {
    let Some(args) = decode_worker_body(body) else {
        return Ok(worker_error("bad args"));
    };
    if !has_scroll_target(args.index, args.x, args.y) {
        return Ok(worker_error(ERROR_NEEDS_TARGET));
    }
    let vector = scroll_vector(args.page, args.dy, args.dx);
    if let Some(index) = args.index {
        let Some(element) =
            (backend.cached_element)(pid, index).or_else(|| (backend.resolve_element)(pid, index))
        else {
            // snapshotIndexError's literal text is not in the supplied notes;
            // keep the typed refusal for a missing snapshot element.
            return Err(PlatformError::Unavailable);
        };
        return index_scroll(
            pid,
            element,
            args.x,
            args.y,
            args.window_id,
            vector,
            backend,
        );
    }
    coordinate_scroll(pid, &args, vector, backend)
}

fn index_scroll(
    pid: i32,
    element: ElementHandle,
    x: Option<f64>,
    y: Option<f64>,
    window_id: Option<u32>,
    vector: ScrollVector,
    backend: &WorkerBackend,
) -> Result<OkResult, PlatformError> {
    let before = (backend.element_signature)(pid, element);
    let repeats = scroll_action_repeats(&vector);
    let mut moved = false;
    for step in 0..repeats {
        let action_moved = (backend.ax_scroll)(pid, element, vector.dy, vector.dx);
        moved = moved || action_moved;
        if !action_moved {
            break;
        }
        if step + 1 < repeats {
            (backend.sleep)(AX_SCROLL_REPEAT_DELAY);
        }
    }
    let after = (backend.element_signature)(pid, element);
    let status = element_scroll_movement_status(moved, before.as_deref(), after.as_deref());
    if status != ScrollMovementStatus::NotMoved {
        return Ok(scroll_movement_result(status, ERROR_NO_MOVEMENT));
    }
    let Some(window) = (backend.resolve_window)(pid) else {
        return Ok(worker_error(ERROR_NO_WINDOW_ROUTED_TARGET));
    };
    let (Some(x), Some(y)) = (x, y) else {
        return Ok(scroll_movement_result(status, ERROR_NO_MOVEMENT));
    };
    let Some(point) = (backend.resolve_coordinate)(pid, x, y, window_id) else {
        return Ok(worker_error("could not resolve screenshot coordinate"));
    };
    let wheel_dy = match web_ax_scroll_amount(vector.pages, vector.dy) {
        Some(dy) => dy,
        None => native_wheel_fallback_dy(&vector),
    };
    wheel_scroll(
        pid,
        &window,
        point,
        wheel_dy,
        vector.wheel_dx,
        false,
        backend,
    )
}

fn coordinate_scroll(
    pid: i32,
    args: &cu_core::tools::scroll::Args,
    vector: ScrollVector,
    backend: &WorkerBackend,
) -> Result<OkResult, PlatformError> {
    let (Some(x), Some(y)) = (args.x, args.y) else {
        return Ok(worker_error(ERROR_NEEDS_TARGET));
    };
    let Some(window) = (backend.resolve_window)(pid) else {
        return Ok(worker_error("no window for pid"));
    };
    let Some(point) = (backend.resolve_coordinate)(pid, x, y, args.window_id) else {
        return Ok(worker_error("could not resolve screenshot coordinate"));
    };
    if let Some(page) = args.page {
        let page = clamp_i32(page);
        let Some(height) = (backend.window_frame)(pid, window.window_id).map(|frame| frame[3])
        else {
            // The tryElementPageScroll fallback body is not in the supplied notes.
            return Err(PlatformError::Unavailable);
        };
        let Some(pixels) = coordinate_page_pixels(page, height) else {
            // The tryElementPageScroll fallback body is not in the supplied notes.
            return Err(PlatformError::Unavailable);
        };
        return wheel_scroll(pid, &window, point, pixels, 0, true, backend);
    }
    wheel_scroll(
        pid,
        &window,
        point,
        vector.wheel_dy,
        vector.wheel_dx,
        false,
        backend,
    )
}

fn wheel_scroll(
    pid: i32,
    window: &WindowInfo,
    point: Point,
    dy: i32,
    dx: i32,
    pixel_deltas: bool,
    backend: &WorkerBackend,
) -> Result<OkResult, PlatformError> {
    let before = (backend.native_signature)(pid, point.x, point.y);
    (backend.bg_scroll)(window, point, dy, dx, pixel_deltas)?;
    let after = (backend.native_signature)(pid, point.x, point.y);
    let status = native_scroll_movement_status(before.as_deref(), after.as_deref());
    Ok(scroll_movement_result(status, ERROR_NO_MOVEMENT))
}

// --- AX scroll actions ----------------------------------------------------

/// Pick the dominant scroll axis and amount.
#[must_use]
pub(crate) fn dominant_scroll_amount(dy: i32, dx: i32) -> Option<(i32, bool)> {
    let amount = if dy.unsigned_abs() >= dx.unsigned_abs() {
        dy
    } else {
        dx
    };
    if amount == 0 {
        return None;
    }
    Some((amount, dy.unsigned_abs() >= dx.unsigned_abs()))
}

/// Compute the adjusted scrollbar value for one scroll amount.
#[must_use]
pub(crate) fn scrollbar_new_value(current: f64, amount: i32) -> Option<f64> {
    let step = (f64::from(amount.unsigned_abs()) * 0.05).min(0.35);
    if step <= 0.0001 {
        return None;
    }
    let delta = if amount > 0 { -step } else { step };
    let next = (current + delta).clamp(0.0, 1.0);
    ((next - current).abs() > 0.0001).then_some(next)
}

/// Return true when the scrollbar readback moved after a set.
#[must_use]
pub(crate) fn scrollbar_moved(readback: Option<f64>, next: f64) -> bool {
    match readback {
        None => true,
        Some(value) => (value - next).abs() > 0.0001,
    }
}

/// Return the page action name for one dominant axis and sign.
#[must_use]
pub(crate) fn page_action_name(vertical: bool, amount: i32) -> &'static str {
    match (vertical, amount > 0) {
        (true, true) => "AXScrollUpByPage",
        (true, false) => "AXScrollDownByPage",
        (false, true) => "AXScrollRightByPage",
        (false, false) => "AXScrollLeftByPage",
    }
}

fn find_scroll_bar(element: &AxElement) -> Option<AxElement> {
    if ax_role(element).as_deref() == Some("AXScrollBar") {
        return Some(element.clone());
    }
    crate::ffi::copy_children(element)
        .ok()?
        .into_iter()
        .find(|child| ax_role(child).as_deref() == Some("AXScrollBar"))
}

fn attribute_f64(element: &AxElement, name: &str) -> Option<f64> {
    let text = string_from_raw(crate::ffi::copy_attribute_raw(element, name).1)?;
    text.parse::<f64>().ok()
}

fn adjust_scroll_bar(element: &AxElement, amount: i32) -> Option<bool> {
    let role = ax_role(element)?;
    if role != "AXScrollArea" && role != "AXScrollBar" {
        return None;
    }
    let bar = find_scroll_bar(element)?;
    let current = attribute_f64(&bar, "AXValue")?;
    let next = scrollbar_new_value(current, amount)?;
    crate::ffi::set_number_attribute(&bar, "AXValue", next).ok()?;
    std::thread::sleep(SCROLLBAR_SETTLE_DELAY);
    let readback = attribute_f64(&bar, "AXValue");
    Some(scrollbar_moved(readback, next))
}

fn perform_page_action(element: &AxElement, vertical: bool, amount: i32) -> bool {
    let role = ax_role(element);
    if role.as_deref() != Some("AXScrollArea") && role.as_deref() != Some("AXScrollBar") {
        return false;
    }
    let actions = crate::ffi::copy_action_names_raw(element).unwrap_or_default();
    let required = page_action_name(vertical, amount);
    actions.iter().any(|name| name == required)
        && crate::ffi::perform_action(element, required).is_ok()
}

/// Build the stamped scroll event target from the worker window and point.
#[must_use]
pub(crate) fn scroll_event_target(
    pid: i32,
    window: &WindowInfo,
    point: Point,
) -> crate::ffi::ScrollEventTarget {
    crate::ffi::ScrollEventTarget {
        pid: if window.pid > 0 { window.pid } else { pid },
        window_id: window.window_id,
        screen_point: [point.x, point.y],
    }
}

fn system_ax_scroll(_pid: i32, element: ElementHandle, dy: i32, dx: i32) -> bool {
    let Some(target) = crate::ffi::element_by_handle(element.0) else {
        return false;
    };
    let Some((amount, vertical)) = dominant_scroll_amount(dy, dx) else {
        return false;
    };
    if let Some(moved) = adjust_scroll_bar(&target, amount) {
        if moved {
            return true;
        }
    }
    perform_page_action(&target, vertical, amount)
}

fn system_scroll_worker(pid: i32, body: &str) -> Result<OkResult, PlatformError> {
    let backend = WorkerBackend {
        cached_element: Box::new(|pid, index| {
            crate::ffi::cached_element_handle(pid, index).map(ElementHandle)
        }),
        resolve_element: Box::new(|pid, index| {
            // The cached snapshot node paths are not retained in this crate;
            // the snapshot element map is the available index lookup.
            crate::ffi::cached_element_handle(pid, index).map(ElementHandle)
        }),
        resolve_window: Box::new(system_resolve_window),
        resolve_coordinate: Box::new(system_resolve_screenshot_coordinate),
        window_frame: Box::new(|pid, window_id| system_live_window_frame(pid, Some(window_id))),
        ax_scroll: Box::new(system_ax_scroll),
        element_signature: Box::new(|_pid, _element| {
            // The elementScrollMovementStatus signature derivation is not in
            // the supplied notes; movement stays unverified without one.
            None
        }),
        bg_scroll: Box::new(move |window, point, dy, dx, pixel_deltas| {
            let target = scroll_event_target(pid, window, point);
            crate::ffi::post_scroll_event(pid, dy, dx, pixel_deltas, Some(target))
                .map_err(PlatformError::from)
        }),
        native_signature: Box::new(|_pid, _x, _y| {
            // nativeScrollSignature body is not in the supplied notes.
            None
        }),
        sleep: Box::new(std::thread::sleep),
    };
    run_scroll_worker(pid, body, &backend)
}

#[cfg(test)]
mod tests;

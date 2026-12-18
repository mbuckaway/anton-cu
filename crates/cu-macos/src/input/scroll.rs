// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS `scroll` host over the existing AX reader and pid-scoped input
//! layer (RE4 RT40).
//!
//! The window lookup reuses the AX application-window read. The visible
//! fraction, park/unpark, focus lease, engine element cache and the
//! `scrollImplChecked` mechanics are not decompiled (Gap 43), so those seams
//! degrade to a typed refusal or a no-park answer instead of inventing a
//! delivery path. No global post, low-level HID call or cursor warp exists
//! here.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use cu_core::input::scroll::{
    ERROR_NEEDS_TARGET, ElementHandle, FocusLease, ParkHandle, Point, ScrollHost, WindowInfo,
    decode_worker_body, has_scroll_target, worker_error,
};
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;

use crate::ffi::RawAxWindow;

/// The per-call AX messaging timeout in seconds.
const AX_TIMEOUT_SECONDS: f32 = 0.2;

type ResolveFn = dyn Fn(i32) -> Option<WindowInfo> + Send + Sync;
type FractionFn = dyn Fn(u32) -> Option<f64> + Send + Sync;
type ParkFn = dyn Fn(i32, u32, &WindowInfo) -> Option<ParkHandle> + Send + Sync;
type LogFn = dyn Fn(&str) + Send + Sync;
type CachedFn = dyn Fn(i32, i64) -> Option<ElementHandle> + Send + Sync;
type CoordinateFn = dyn Fn(i32, f64, f64, Option<u32>) -> Option<Point> + Send + Sync;
type HitTestFn = dyn Fn(i32, Point) -> Option<ElementHandle> + Send + Sync;
type FocusFn = dyn Fn(ElementHandle) + Send + Sync;
type AcquireFn = dyn Fn(i32, u32) -> Option<FocusLease> + Send + Sync;
type SleepFn = dyn Fn(Duration) + Send + Sync;
type ReleaseFn = dyn Fn(FocusLease) + Send + Sync;
type UnparkFn = dyn Fn(ParkHandle, i32) + Send + Sync;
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
        (self.seams.focus_element)(element);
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
        (self.seams.unpark_window)(park, input_pid);
    }

    fn scroll_worker(&self, pid: i32, body: &str) -> Result<OkResult, PlatformError> {
        (self.seams.scroll_worker)(pid, body)
    }
}

fn system_seams() -> ScrollSeams {
    ScrollSeams {
        resolve_window: Arc::new(system_resolve_window),
        window_visible_fraction: Arc::new(|_window_id| None),
        park_window: Arc::new(|_pid, _window_id, _window| None),
        debug_log: Arc::new(|_message| {}),
        cached_element: Arc::new(|_pid, _index| None),
        resolve_screenshot_coordinate: Arc::new(|_pid, _x, _y, _window_id| None),
        text_element_at_point: Arc::new(|_pid, _point| None),
        focus_element: Arc::new(|_element| {}),
        acquire_window_focus_without_raise: Arc::new(|_pid, _window_id| None),
        sleep: Arc::new(std::thread::sleep),
        release_focus_lease: Arc::new(|_lease| {}),
        unpark_window: Arc::new(|_park, _input_pid| {}),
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

fn system_scroll_worker(_pid: i32, body: &str) -> Result<OkResult, PlatformError> {
    let Some(args) = decode_worker_body(body) else {
        return Err(PlatformError::Unavailable);
    };
    if !has_scroll_target(args.index, args.x, args.y) {
        return Ok(worker_error(ERROR_NEEDS_TARGET));
    }
    // The `scrollImplChecked` scroll mechanics are not decompiled (Gap 43);
    // the seam refuses typed rather than inventing a delivery path.
    Err(PlatformError::Unavailable)
}

#[cfg(test)]
mod tests;

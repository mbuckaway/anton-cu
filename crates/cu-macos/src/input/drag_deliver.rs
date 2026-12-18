// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS `drag` host over the existing AX reader and pid-scoped input
//! layer (RE4 RT44).
//!
//! The window frame reuses the AX application-window read. The role hit test,
//! the `AXPosition` write and the synthetic `bgDrag` body are not decompiled
//! (Gap 43, OPEN-7), so those seams degrade to a typed refusal instead of
//! inventing a delivery path. The synthetic path gates on the SkyLight
//! window-location availability predicate from the existing `skylight` bundle:
//! an unavailable or missing symbol returns [`PlatformError::Unavailable`] and
//! makes no post. No global post, low-level HID call or cursor warp exists
//! here.

use std::fmt;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use cu_core::input::drag::{DragHost, DragRequest, Point, WindowElement};
use cu_core::platform::{PlatformError, WindowBounds};

use crate::ffi::RawAxWindow;
use crate::skylight::Skylight;

/// The per-call AX messaging timeout in seconds.
const AX_TIMEOUT_SECONDS: f32 = 0.2;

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

fn system_seams() -> DragSeams {
    DragSeams {
        window_frame: Arc::new(system_window_frame),
        role_at_point: Arc::new(|_pid, _point| None),
        ax_window: Arc::new(|_pid| None),
        ax_position: Arc::new(|_element| None),
        set_ax_position: Arc::new(|_element, _point| Err(PlatformError::Unavailable)),
        sleep: Arc::new(std::thread::sleep),
        window_location_available: Arc::new(system_window_location_available),
        post_synthetic: Arc::new(system_post_synthetic),
    }
}

fn system_window_frame(pid: i32, window_id: Option<u32>) -> Option<WindowBounds> {
    let windows = crate::ffi::copy_application_windows(pid, AX_TIMEOUT_SECONDS).ok()?;
    window_bounds_from_windows(&windows, window_id)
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

fn system_post_synthetic(_request: &DragRequest) -> Result<(), PlatformError> {
    // The `bgDrag` body is not decompiled (Gap 43, U-33); degrade typed and
    // never fall back to a global post.
    Err(PlatformError::Unavailable)
}

#[cfg(test)]
mod tests;

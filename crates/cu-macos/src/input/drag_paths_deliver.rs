// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS `drag_paths` host over the existing AX window read
//! (RE4 RT45).
//!
//! The `bgDragPaths` delivery body is not decompiled (same Gap 43 family as
//! `bgDrag`), and the real-cursor sample needs a new CoreGraphics FFI symbol
//! that this task does not add. The live host therefore degrades the cursor
//! sample to `None` and every stroke to a typed
//! [`PlatformError::Unavailable`]; the seams stay injectable so the core
//! contract is tested on the host side. No global post, low-level HID call or
//! cursor warp exists here.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use cu_core::input::drag_paths::{AnchorCheck, CursorSample, DragPathsHost};
use cu_core::platform::{PlatformError, WindowBounds};
use cu_core::tools::drag_paths::Path;

/// The per-call AX messaging timeout in seconds.
const AX_TIMEOUT_SECONDS: f32 = 0.2;

type EnvFn = dyn Fn(&str) -> Option<String> + Send + Sync;
type PermissionsFn = dyn Fn() -> bool + Send + Sync;
type AnchorFn = dyn Fn(i32, Option<u32>, Option<String>) -> AnchorCheck + Send + Sync;
type ClearAnchorFn = dyn Fn(i32, Option<u32>) -> Result<(), PlatformError> + Send + Sync;
type PendingFn = dyn Fn(i32, Option<u32>) -> Option<bool> + Send + Sync;
type WindowFrameFn = dyn Fn(i32, Option<u32>) -> Option<WindowBounds> + Send + Sync;
type CursorSampleFn = dyn Fn() -> Option<CursorSample> + Send + Sync;
type SleepFn = dyn Fn(Duration) + Send + Sync;
type BeginActivationFn = dyn Fn(i32) -> bool + Send + Sync;
type EndActivationFn = dyn Fn(i32, bool) + Send + Sync;
type DeliverFn = dyn Fn(i32, &Path) -> Result<(), PlatformError> + Send + Sync;

/// Hold the injected callbacks that back [`MacDragPathsHost`].
#[derive(Clone)]
pub(crate) struct DragPathsSeams {
    pub(crate) env: Arc<EnvFn>,
    pub(crate) permissions_granted: Arc<PermissionsFn>,
    pub(crate) anchor_check: Arc<AnchorFn>,
    pub(crate) clear_anchor: Arc<ClearAnchorFn>,
    pub(crate) has_pending_editor_write: Arc<PendingFn>,
    pub(crate) window_frame: Arc<WindowFrameFn>,
    pub(crate) cursor_sample: Arc<CursorSampleFn>,
    pub(crate) sleep: Arc<SleepFn>,
    pub(crate) begin_activation: Arc<BeginActivationFn>,
    pub(crate) end_activation: Arc<EndActivationFn>,
    pub(crate) deliver_stroke: Arc<DeliverFn>,
}

/// The macOS host that implements the core `drag_paths` seam.
#[derive(Clone)]
pub struct MacDragPathsHost {
    seams: DragPathsSeams,
}

impl fmt::Debug for MacDragPathsHost {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MacDragPathsHost")
            .finish_non_exhaustive()
    }
}

impl MacDragPathsHost {
    /// Build the host wired to the live macOS platform seams.
    #[must_use]
    pub fn system() -> Self {
        Self {
            seams: system_seams(),
        }
    }

    #[cfg(test)]
    fn with_seams(seams: DragPathsSeams) -> Self {
        Self { seams }
    }
}

impl DragPathsHost for MacDragPathsHost {
    fn env_value(&self, key: &str) -> Option<String> {
        (self.seams.env)(key)
    }

    fn permissions_granted(&self) -> bool {
        (self.seams.permissions_granted)()
    }

    fn anchor_check(
        &self,
        pid: i32,
        window_id: Option<u32>,
        screenshot_id: Option<String>,
    ) -> AnchorCheck {
        (self.seams.anchor_check)(pid, window_id, screenshot_id)
    }

    fn clear_anchor(&self, pid: i32, window_id: Option<u32>) -> Result<(), PlatformError> {
        (self.seams.clear_anchor)(pid, window_id)
    }

    fn has_pending_editor_write(&self, pid: i32, window_id: Option<u32>) -> Option<bool> {
        (self.seams.has_pending_editor_write)(pid, window_id)
    }

    fn window_frame(&self, pid: i32, window_id: Option<u32>) -> Option<WindowBounds> {
        (self.seams.window_frame)(pid, window_id)
    }

    fn cursor_sample(&self) -> Option<CursorSample> {
        (self.seams.cursor_sample)()
    }

    fn sleep(&self, duration: Duration) {
        (self.seams.sleep)(duration);
    }

    fn begin_activation(&self, pid: i32) -> bool {
        (self.seams.begin_activation)(pid)
    }

    fn end_activation(&self, pid: i32, activated: bool) {
        (self.seams.end_activation)(pid, activated);
    }

    fn deliver_stroke(&self, pid: i32, path: &Path) -> Result<(), PlatformError> {
        (self.seams.deliver_stroke)(pid, path)
    }
}

fn system_seams() -> DragPathsSeams {
    DragPathsSeams {
        env: Arc::new(cu_core::config::env_value),
        permissions_granted: Arc::new(crate::ffi::accessibility_trusted),
        anchor_check: Arc::new(|_pid, _window_id, _screenshot_id| AnchorCheck::Unmeasurable),
        clear_anchor: Arc::new(|_pid, _window_id| Err(PlatformError::Unavailable)),
        has_pending_editor_write: Arc::new(|_pid, _window_id| None),
        window_frame: Arc::new(system_window_frame),
        cursor_sample: Arc::new(|| None),
        sleep: Arc::new(std::thread::sleep),
        begin_activation: Arc::new(system_begin_activation),
        end_activation: Arc::new(|_pid, _activated| {}),
        deliver_stroke: Arc::new(system_deliver_stroke),
    }
}

fn system_window_frame(pid: i32, window_id: Option<u32>) -> Option<WindowBounds> {
    let windows = crate::ffi::copy_application_windows(pid, AX_TIMEOUT_SECONDS).ok()?;
    crate::input::drag_deliver::window_bounds_from_windows(&windows, window_id)
}

fn system_begin_activation(pid: i32) -> bool {
    if pid <= 0 {
        return false;
    }
    crate::ffi::activate_no_raise(pid, None).is_ok()
}

fn system_deliver_stroke(_pid: i32, _path: &Path) -> Result<(), PlatformError> {
    // The `bgDragPaths` delivery body is not decompiled; degrade typed and
    // never fall back to a global post.
    Err(PlatformError::Unavailable)
}

#[cfg(test)]
mod tests;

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

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cu_core::input::drag_paths::{
    AnchorCheck, CursorPoint, CursorSample, DragPathsHost, ERROR_BUTTON_IN_WINDOW,
    ERROR_CURSOR_INTRUSION, point_in_window,
};
use cu_core::input::pending_writes::{LaunchDate, PendingEditorWrites, Scope};
use cu_core::platform::{PlatformError, WindowBounds};
use cu_core::tools::drag_paths::Path;

/// The per-call AX messaging timeout in seconds.
const AX_TIMEOUT_SECONDS: f32 = 0.2;

/// The AX frame reanchor and freshness tolerance in points.
const REANCHOR_TOLERANCE: f64 = 2.0;

/// The smallest denominator allowed before a scale denominator is clamped.
const MIN_SCALE_DENOMINATOR: f64 = 2.0;

/// The smallest positive subnormal `f64` used for zero-safe scale division.
const MIN_POSITIVE_SUBNORMAL: f64 = f64::from_bits(1);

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

/// Hold one recorded screenshot anchor geometry and capture time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AnchorRecord {
    pub(crate) captured_at: Instant,
    pub(crate) window_id: Option<u32>,
    pub(crate) frame: WindowBounds,
    pub(crate) image: [f64; 2],
}

/// Store the screenshot anchors keyed by `(pid, window_id)`.
#[derive(Debug, Default)]
pub(crate) struct AnchorStore {
    entries: Mutex<HashMap<(i32, Option<u32>), AnchorRecord>>,
}

impl AnchorStore {
    /// Create an empty anchor store.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Insert or replace one anchor record.
    pub(crate) fn record(&self, pid: i32, window_id: Option<u32>, record: AnchorRecord) {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert((pid, window_id), record);
    }

    /// Look up one anchor record.
    #[must_use]
    pub(crate) fn lookup(&self, pid: i32, window_id: Option<u32>) -> Option<AnchorRecord> {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&(pid, window_id))
            .copied()
    }

    /// Remove one anchor record and return whether it existed.
    pub(crate) fn clear(&self, pid: i32, window_id: Option<u32>) -> bool {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&(pid, window_id))
            .is_some()
    }
}

fn anchor_store() -> &'static AnchorStore {
    static STORE: OnceLock<AnchorStore> = OnceLock::new();
    STORE.get_or_init(AnchorStore::new)
}

/// Record one screenshot anchor for the `drag_paths` freshness check.
pub fn record_screenshot_anchor(
    pid: i32,
    window_id: Option<u32>,
    frame: WindowBounds,
    image: [f64; 2],
) {
    anchor_store().record(
        pid,
        window_id,
        AnchorRecord {
            captured_at: Instant::now(),
            window_id,
            frame,
            image,
        },
    );
}

/// Return one recorded screenshot anchor for `(pid, window_id)`.
#[must_use]
pub(crate) fn screenshot_anchor_record(pid: i32, window_id: Option<u32>) -> Option<AnchorRecord> {
    anchor_store().lookup(pid, window_id)
}

/// Clear one recorded screenshot anchor for `(pid, window_id)`.
pub(crate) fn clear_screenshot_anchor(pid: i32, window_id: Option<u32>) {
    let _removed = anchor_store().clear(pid, window_id);
}

/// Map an anchor record and its age inputs to the core anchor check.
#[must_use]
pub(crate) fn anchor_check_with(
    record: Option<&AnchorRecord>,
    now: Instant,
    window_present: bool,
) -> AnchorCheck {
    match record {
        None => AnchorCheck::Missing,
        Some(record) => AnchorCheck::Fresh {
            age: now.saturating_duration_since(record.captured_at),
            window_present,
        },
    }
}

/// Hold the anchor geometry used by the AX frame rehome check.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnchorGeometry {
    /// The anchored window id.
    pub window_id: u32,
    /// The window frame origin captured with the anchor.
    pub window_origin: [f64; 2],
    /// The screenshot anchor origin in screen points.
    pub anchor_origin: [f64; 2],
    /// The anchored window size in points.
    pub size: [f64; 2],
    /// The screenshot pixel dimensions.
    pub image: [f64; 2],
    /// The screenshot-pixel-to-point scale.
    pub scale: [f64; 2],
    /// Whether this anchor was rehomed from the live AX frame.
    pub reanchored: bool,
}

/// Clamp a scale denominator below 2.0 to the smallest positive subnormal.
#[must_use]
pub(crate) fn clamp_scale_denominator(value: f64) -> f64 {
    if value.is_finite() && value >= MIN_SCALE_DENOMINATOR {
        value
    } else {
        MIN_POSITIVE_SUBNORMAL
    }
}

/// Rehome `anchor` to the live AX frame when the window size matches within
/// 2.0 pt and the origin moved by more than 2.0 pt.
///
/// Chromium and Electron apps and a missing live frame keep the anchor as-is.
pub fn reanchor_on_ax_frame_with(
    anchor: AnchorGeometry,
    is_chromium: bool,
    live_frame: Option<[f64; 4]>,
    log: impl FnOnce(&str),
) -> AnchorGeometry {
    if is_chromium {
        return anchor;
    }
    let Some(frame) = live_frame else {
        return anchor;
    };
    let [live_x, live_y, live_w, live_h] = frame;
    let [old_w, old_h] = anchor.size;
    let [old_window_x, old_window_y] = anchor.window_origin;
    let size_matches = (live_w - old_w).abs() <= REANCHOR_TOLERANCE
        && (live_h - old_h).abs() <= REANCHOR_TOLERANCE;
    let origin_moved = (live_x - old_window_x).abs() > REANCHOR_TOLERANCE
        || (live_y - old_window_y).abs() > REANCHOR_TOLERANCE;
    if !size_matches || !origin_moved {
        return anchor;
    }
    log(&format!(
        "reanchor win={} gc=({},{}) -> ax=({},{})",
        anchor.window_id, anchor.anchor_origin[0], anchor.anchor_origin[1], live_x, live_y
    ));
    let [image_w, image_h] = anchor.image;
    let scale = [
        live_w / clamp_scale_denominator(image_w),
        live_h / clamp_scale_denominator(image_h),
    ];
    AnchorGeometry {
        window_origin: [live_x, live_y],
        anchor_origin: [
            live_x + anchor.anchor_origin[0] - old_window_x,
            live_y + anchor.anchor_origin[1] - old_window_y,
        ],
        size: [live_w, live_h],
        scale,
        reanchored: true,
        ..anchor
    }
}

/// Build one cursor sample from an injected witness.
#[must_use]
pub(crate) fn cursor_sample_from(witness: Option<(f64, f64, u32)>) -> Option<CursorSample> {
    let (x, y, buttons) = witness?;
    Some(CursorSample {
        point: CursorPoint { x, y },
        buttons,
    })
}

fn cursor_points_equal(left: CursorPoint, right: CursorPoint) -> bool {
    left.x == right.x && left.y == right.y
}

/// Return the documented cursor-intrusion reason for the two witnesses.
#[must_use]
pub fn cursor_intrusion_in_window(
    previous: Option<&CursorSample>,
    current: Option<&CursorSample>,
    window: &WindowBounds,
) -> Option<&'static str> {
    if let Some(current) = current {
        if current.buttons != 0 && point_in_window(current.point, window) {
            return Some(ERROR_BUTTON_IN_WINDOW);
        }
    }
    let (Some(previous), Some(current)) = (previous, current) else {
        return None;
    };
    let moved = !cursor_points_equal(previous.point, current.point);
    if moved && (point_in_window(previous.point, window) || point_in_window(current.point, window))
    {
        Some(ERROR_CURSOR_INTRUSION)
    } else {
        None
    }
}

/// Build the pending-editor-write scope for a pid, window id and launch date.
#[must_use]
pub(crate) fn editor_write_scope(pid: i32, window_id: Option<u32>, launch_date_bits: u64) -> Scope {
    Scope {
        pid,
        launch_date: LaunchDate::from_bits(launch_date_bits),
        window: window_id.map(|id| id.to_string()),
    }
}

/// Check one pending-editor-write scope against the shared table.
#[must_use]
pub(crate) fn pending_editor_write_result(
    scope: &Scope,
    pending: &PendingEditorWrites,
) -> Option<bool> {
    Some(pending.entry(scope).is_some())
}

fn system_seams() -> DragPathsSeams {
    DragPathsSeams {
        env: Arc::new(cu_core::config::env_value),
        permissions_granted: Arc::new(crate::ffi::accessibility_trusted),
        anchor_check: Arc::new(system_anchor_check),
        clear_anchor: Arc::new(system_clear_anchor),
        has_pending_editor_write: Arc::new(system_has_pending_editor_write),
        window_frame: Arc::new(system_window_frame),
        cursor_sample: Arc::new(system_cursor_sample),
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

fn system_anchor_check(
    pid: i32,
    window_id: Option<u32>,
    _screenshot_id: Option<String>,
) -> AnchorCheck {
    let record = anchor_store().lookup(pid, window_id);
    let window_present = window_present(pid, window_id);
    anchor_check_with(record.as_ref(), Instant::now(), window_present)
}

fn window_present(pid: i32, window_id: Option<u32>) -> bool {
    match window_id {
        Some(id) if id != 0 => {
            crate::ffi::find_window_element(pid, id, AX_TIMEOUT_SECONDS).is_some()
        }
        Some(_) => false,
        None => crate::ffi::running_application_exists(pid),
    }
}

fn system_clear_anchor(pid: i32, window_id: Option<u32>) -> Result<(), PlatformError> {
    let _removed = anchor_store().clear(pid, window_id);
    Ok(())
}

fn pending_writes() -> &'static Mutex<PendingEditorWrites> {
    static PENDING: OnceLock<Mutex<PendingEditorWrites>> = OnceLock::new();
    PENDING.get_or_init(|| Mutex::new(PendingEditorWrites::new()))
}

fn now_date_bits() -> u64 {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |duration| duration.as_secs_f64());
    seconds.to_bits()
}

fn system_has_pending_editor_write(pid: i32, window_id: Option<u32>) -> Option<bool> {
    let bits = crate::ffi::running_application_launch_date_bits(pid).unwrap_or_else(now_date_bits);
    let scope = editor_write_scope(pid, window_id, bits);
    let pending = pending_writes()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    pending_editor_write_result(&scope, &pending)
}

fn system_cursor_sample() -> Option<CursorSample> {
    cursor_sample_from(crate::ffi::cursor_witness())
}

fn system_begin_activation(pid: i32) -> bool {
    if pid <= 0 {
        return false;
    }
    crate::ffi::activate_no_raise(pid, None).is_ok()
}

fn system_deliver_stroke(_pid: i32, _path: &Path) -> Result<(), PlatformError> {
    // The `BackgroundInput.dragPaths` engine body is outlined and not in the
    // p4-drag_paths PDG (Gap 43); keep the documented typed refusal and never
    // fall back to a global post.
    Err(PlatformError::Unavailable)
}

#[cfg(test)]
mod tests;

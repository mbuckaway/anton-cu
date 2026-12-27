// SPDX-License-Identifier: LicenseRef-Proprietary

//! ScreenCaptureKit capture pipeline (RE3 RT29–RT31).

pub mod conformance;
pub mod encode;
pub mod geometry;
pub mod mask;
pub mod mode;
pub mod pool;
pub mod query;
pub mod stream;
pub(crate) mod system;

use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Instant;

use cu_core::platform::Capture;
use cu_core::screenshot::{CaptureError, CaptureResult, ScreenshotRequest};

use crate::apps::MacApps;

/// Check screen-recording permission with the non-prompting preflight call.
///
/// # Errors
///
/// Return [`CaptureError::PermissionDenied`] when the preflight reads `false`.
pub fn preflight() -> Result<(), CaptureError> {
    preflight_with(crate::ffi::screen_recording_granted)
}

/// Check screen-recording permission through an injected probe.
///
/// # Errors
///
/// Return [`CaptureError::PermissionDenied`] when `probe` returns `false`.
pub fn preflight_with(probe: impl FnOnce() -> bool) -> Result<(), CaptureError> {
    if probe() {
        Ok(())
    } else {
        Err(CaptureError::PermissionDenied)
    }
}

fn lease_pool() -> &'static Mutex<pool::CaptureLeasePool> {
    static POOL: OnceLock<Mutex<pool::CaptureLeasePool>> = OnceLock::new();
    POOL.get_or_init(|| Mutex::new(pool::CaptureLeasePool::default()))
}

fn monotonic_seconds() -> f64 {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed().as_secs_f64()
}

fn lease_key(request: &ScreenshotRequest) -> Option<String> {
    if pool::should_use_pool(request.maintain_window_capture, request.window_id) {
        request
            .window_id
            .map(|window_id| format!("window:{window_id}"))
    } else {
        None
    }
}

fn with_capture_lease<F>(
    request: &ScreenshotRequest,
    pool: &Mutex<pool::CaptureLeasePool>,
    now: f64,
    capture: F,
) -> Result<CaptureResult, CaptureError>
where
    F: FnOnce() -> Result<CaptureResult, CaptureError>,
{
    let key = lease_key(request);
    if let Some(key) = key.as_deref() {
        pool.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .acquire(key, now);
    }
    let result = capture();
    if let Some(key) = key.as_deref() {
        pool.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .release(key, result.is_ok(), now);
    }
    result
}

/// Run the full capture pipeline through the system FFI backend.
///
/// # Errors
///
/// Return the typed preflight, geometry or encoding failure.
pub fn capture(request: &ScreenshotRequest) -> Result<CaptureResult, CaptureError> {
    preflight()?;
    let now = monotonic_seconds();
    with_capture_lease(request, lease_pool(), now, || system::capture(request))
}

impl Capture for MacApps {
    fn capture(&self, request: &ScreenshotRequest) -> Result<CaptureResult, CaptureError> {
        capture(request)
    }
}

#[cfg(test)]
mod tests;

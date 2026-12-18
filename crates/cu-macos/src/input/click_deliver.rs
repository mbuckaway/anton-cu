// SPDX-License-Identifier: LicenseRef-Proprietary

//! Pid-scoped click delivery helper (RE4 RT37).
//!
//! The exact delivery timing body (`count`, button aliasing, `hold_ms`,
//! `hover_ms` and coordinate scaling) is not decompiled and remains gated by
//! the runtime trace fixture `input/click-delivery.json` (U-29, Gap 40). This
//! helper delivers one pid-scoped left click through the existing event
//! construction and posting layer and never posts globally.

use cu_core::platform::PlatformError;

use crate::input::post::{EventSpec, PostError};

/// The click state for a single click event.
pub const CLICK_STATE_SINGLE: i64 = 1;

/// Build the CoreGraphics click specification for one point and click state.
pub(crate) fn click_spec(x: f64, y: f64, click_state: i64) -> EventSpec {
    EventSpec::Click { x, y, click_state }
}

/// Deliver one click specification to `pid` through an injected post callback.
///
/// # Errors
///
/// Return [`PlatformError::Denied`] for a non-positive pid, or map the post
/// failure to [`PlatformError::Unavailable`].
pub(crate) fn deliver_click_with(
    pid: i32,
    spec: &EventSpec,
    post: impl FnOnce(i32, &EventSpec) -> Result<(), PostError>,
) -> Result<(), PlatformError> {
    if pid <= 0 {
        return Err(PlatformError::Denied);
    }
    post(pid, spec).map_err(PlatformError::from)
}

/// Deliver one pid-scoped left click at the screen point `(x, y)`.
///
/// # Errors
///
/// Return [`PlatformError::Denied`] for a non-positive pid, or
/// [`PlatformError::Unavailable`] when the event cannot be constructed.
pub fn deliver_click(pid: i32, x: f64, y: f64) -> Result<(), PlatformError> {
    deliver_click_with(
        pid,
        &click_spec(x, y, CLICK_STATE_SINGLE),
        crate::ffi::deliver_spec,
    )
}

#[cfg(test)]
mod tests;

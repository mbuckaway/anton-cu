// SPDX-License-Identifier: LicenseRef-Proprietary

//! Stream configuration sizing and flags (RE3 RT30).

use cu_core::observation::snapshot::Bounds;
use cu_core::screenshot::{CaptureError, CaptureMode};

/// One configured ScreenCaptureKit stream.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamConfiguration {
    /// Requested pixel width.
    pub width: u32,
    /// Requested pixel height.
    pub height: u32,
    /// Cursor visibility (`showsCursor`); always false.
    pub shows_cursor: bool,
    /// `setIgnoreShadowsSingleWindow:` flag.
    pub ignore_shadows_single_window: bool,
    /// `setIgnoreShadowsDisplay:` flag.
    pub ignore_shadows_display: bool,
    /// The display-local source rectangle, for sub-region captures.
    pub source_rect: Option<Bounds>,
}

/// Convert a scaled dimension with overflow/NaN guards mapped to a typed error.
///
/// # Errors
///
/// Return a case-0 message error for a non-finite, non-positive or overflowing value.
pub fn scaled_dimension(backing_scale: f64, size: f64) -> Result<u32, CaptureError> {
    if !backing_scale.is_finite() || !size.is_finite() || backing_scale <= 0.0 || size <= 0.0 {
        return Err(CaptureError::Message("invalid capture geometry".to_owned()));
    }
    let scaled = backing_scale * size;
    if !scaled.is_finite() || scaled < 1.0 || scaled > f64::from(u32::MAX) {
        return Err(CaptureError::Message("invalid capture geometry".to_owned()));
    }
    let value = scaled.trunc();
    u32::try_from(value as u64)
        .map_err(|_| CaptureError::Message("invalid capture geometry".to_owned()))
}

/// Configure a stream as `trunc(backingScale × rect.size)`, no cursor, shadow
/// flags per mode and a source rect for sub-region captures.
///
/// # Errors
///
/// Return a typed geometry error for invalid sizes.
pub fn configure_stream(
    mode: CaptureMode,
    backing_scale: f64,
    rect: Bounds,
    subregion: Option<Bounds>,
) -> Result<StreamConfiguration, CaptureError> {
    if rect.width < 1.0 || rect.height < 1.0 {
        return Err(CaptureError::Message(format!(
            "region {{{{{}, {}}}, {{{}, {}}}}} intersects no display",
            rect.x, rect.y, rect.width, rect.height
        )));
    }
    let capture_rect = subregion.unwrap_or(rect);
    if capture_rect.width < 1.0 || capture_rect.height < 1.0 {
        return Err(CaptureError::Message(format!(
            "region {{{{{}, {}}}, {{{}, {}}}}} intersects no display",
            capture_rect.x, capture_rect.y, capture_rect.width, capture_rect.height
        )));
    }
    let width = scaled_dimension(backing_scale, capture_rect.width)?;
    let height = scaled_dimension(backing_scale, capture_rect.height)?;
    let ignore_shadows_single_window = matches!(
        mode,
        CaptureMode::WindowById | CaptureMode::AppByPid | CaptureMode::WindowByIdIgnoringShadows
    );
    let ignore_shadows_display = mode == CaptureMode::WindowByIdIgnoringShadows;
    Ok(StreamConfiguration {
        width,
        height,
        shows_cursor: false,
        ignore_shadows_single_window,
        ignore_shadows_display,
        source_rect: subregion,
    })
}

#[cfg(test)]
mod tests;

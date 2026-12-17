// SPDX-License-Identifier: LicenseRef-Proprietary

//! Capture geometry validation and crop errors (RE3 RT29/RT31).

use cu_core::observation::snapshot::Bounds;
use cu_core::screenshot::CaptureError;

/// The exact case-1 crop-miss string.
pub const CROP_MISS_MESSAGE: &str = "requested window crop is outside the captured display";

/// Return the case-1 crop-miss error.
#[must_use]
pub fn crop_miss_error() -> CaptureError {
    CaptureError::Crop(CROP_MISS_MESSAGE.to_owned())
}

fn finite_rect(rect: Bounds) -> bool {
    rect.x.is_finite() && rect.y.is_finite() && rect.width.is_finite() && rect.height.is_finite()
}

/// Intersect two rectangles; return `None` when the result is null or smaller
/// than 1×1 point.
#[must_use]
pub fn intersection(region: Bounds, display: Bounds) -> Option<Bounds> {
    if !finite_rect(region) || !finite_rect(display) {
        return None;
    }
    let x1 = region.x.max(display.x);
    let y1 = region.y.max(display.y);
    let x2 = (region.x + region.width).min(display.x + display.width);
    let y2 = (region.y + region.height).min(display.y + display.height);
    let width = x2 - x1;
    let height = y2 - y1;
    if !width.is_finite() || !height.is_finite() || width < 1.0 || height < 1.0 {
        return None;
    }
    Some(Bounds {
        x: x1,
        y: y1,
        width,
        height,
    })
}

fn format_rect(rect: Bounds) -> String {
    format!(
        "{{{{{}, {}}}, {{{}, {}}}}}",
        rect.x, rect.y, rect.width, rect.height
    )
}

/// Intersect `region` with `display`, rejecting a null or sub-1×1 result with
/// `region <CGRect> intersects no display`.
///
/// # Errors
///
/// Return a case-0 message error when the intersection is empty.
pub fn intersect_display(region: Bounds, display: Bounds) -> Result<Bounds, CaptureError> {
    intersection(region, display).ok_or_else(|| {
        CaptureError::Message(format!(
            "region {} intersects no display",
            format_rect(region)
        ))
    })
}

/// Intersect `region` with `display` and offset it into display-local points.
///
/// # Errors
///
/// Return the case-0 geometry error when the intersection is empty.
pub fn display_local_rect(region: Bounds, display: Bounds) -> Result<Bounds, CaptureError> {
    let intersection = intersect_display(region, display)?;
    Ok(Bounds {
        x: intersection.x - display.x,
        y: intersection.y - display.y,
        width: intersection.width,
        height: intersection.height,
    })
}

/// Crop a window image to a window-local `region`, returning the cropped
/// image and the window-local sampled rectangle.
///
/// # Errors
///
/// Return the case-1 crop-miss error when the region does not fit inside the
/// captured display/window bounds.
pub fn crop_window_image(
    window_size: Bounds,
    region: Bounds,
) -> Result<(Bounds, Bounds), CaptureError> {
    if !finite_rect(window_size)
        || !finite_rect(region)
        || region.width < 1.0
        || region.height < 1.0
        || region.x < 0.0
        || region.y < 0.0
        || region.x + region.width > window_size.width
        || region.y + region.height > window_size.height
    {
        return Err(crop_miss_error());
    }
    Ok((region, region))
}

#[cfg(test)]
mod tests;

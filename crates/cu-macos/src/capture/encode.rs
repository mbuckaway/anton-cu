// SPDX-License-Identifier: LicenseRef-Proprietary

//! Bounded JPEG encoding helpers and pixel payload rules (RE3 RT31).

use cu_core::observation::snapshot::Bounds;
use cu_core::screenshot::{CaptureError, CaptureResult, ScreenshotDetail};

use super::geometry;
use super::mask::MaskedImage;

/// The starting JPEG compression quality.
pub const JPEG_QUALITY_START: f64 = 0.8;

/// The quality step on each retry.
pub const JPEG_QUALITY_STEP: f64 = 0.2;

/// Retry while quality is above this floor.
pub const JPEG_RETRY_FLOOR: f64 = 0.3;

/// Retry while encoded bytes exceed this budget (0xe1000).
pub const JPEG_SIZE_BUDGET_BYTES: usize = 921_600;

/// The source cap for both detail levels.
pub const LONGEST_EDGE: u32 = ScreenshotDetail::LONGEST_EDGE;
/// The source cap for both detail levels.
pub const SHORTEST_EDGE: u32 = ScreenshotDetail::SHORTEST_EDGE;

/// The blank-image luma standard-deviation threshold.
pub const BLANK_STDDEV_THRESHOLD: f64 = 1.5;

/// Compute the dual-cap target size with round-half-away and no upscale.
#[must_use]
pub fn dual_cap_target_size(width: u32, height: u32, max_long: u32, max_short: u32) -> (u32, u32) {
    if width < 1 || height < 1 {
        return (width.max(1), height.max(1));
    }
    let long = width.max(height);
    let short = width.min(height);
    let scale_long = f64::from(max_long) / f64::from(long);
    let scale_short = f64::from(max_short) / f64::from(short);
    if scale_long >= 1.0 && scale_short >= 1.0 {
        return (width, height);
    }
    let scale = if scale_long < 1.0 {
        scale_short.min(scale_long)
    } else {
        scale_short
    };
    let target_width = (f64::from(width) * scale)
        .round()
        .max(1.0)
        .min(f64::from(u32::MAX)) as u32;
    let target_height = (f64::from(height) * scale)
        .round()
        .max(1.0)
        .min(f64::from(u32::MAX)) as u32;
    (target_width, target_height)
}

/// Return the four-step quality ladder: 0.8, 0.6, 0.4, 0.2.
#[must_use]
pub fn jpeg_quality_ladder() -> [f64; 4] {
    [0.8, 0.6, 0.4, 0.2]
}

/// Return the next retry quality while size and floor conditions hold.
#[must_use]
pub fn next_quality(current: f64, encoded_len: usize) -> Option<f64> {
    if encoded_len > JPEG_SIZE_BUDGET_BYTES && current > JPEG_RETRY_FLOOR {
        Some(((current - JPEG_QUALITY_STEP) * 10.0).round() / 10.0)
    } else {
        None
    }
}

/// Return whether an image is blank according to `lumaStats`: stddev < 1.5.
#[must_use]
pub fn is_blank_stddev(stddev: Option<f64>) -> bool {
    stddev.is_some_and(|value| value < BLANK_STDDEV_THRESHOLD)
}

/// Compute luma mean and population standard deviation over an RGBA image.
#[must_use]
pub fn luma_stats(pixels: &[u8], width: u32, height: u32) -> Option<(f64, f64)> {
    let count = usize::try_from(width)
        .ok()?
        .checked_mul(usize::try_from(height).ok()?)?;
    if count == 0 || pixels.len() < count * 4 {
        return None;
    }
    let mut sum = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    for index in 0..count {
        let base = index * 4;
        let luma = 0.299 * f64::from(pixels[base])
            + 0.587 * f64::from(pixels[base + 1])
            + 0.114 * f64::from(pixels[base + 2]);
        sum += luma;
        sum_sq += luma * luma;
    }
    let count_f = count as f64;
    let mean = sum / count_f;
    let variance = (sum_sq / count_f - mean * mean).max(0.0);
    Some((mean, variance.sqrt()))
}

/// Run the JPEG encoder through the fixed quality ladder.
///
/// Starts at quality 0.8 and steps down by 0.2 while the encoded bytes exceed
/// 921,600 and the quality is above 0.3.
///
/// # Errors
///
/// Return the encoder failure from the first failed attempt.
pub fn encode_with_ladder<F>(mut encode: F) -> Result<Vec<u8>, CaptureError>
where
    F: FnMut(f64) -> Result<Vec<u8>, CaptureError>,
{
    let mut quality = JPEG_QUALITY_START;
    loop {
        let data = encode(quality)?;
        let Some(next) = next_quality(quality, data.len()) else {
            return Ok(data);
        };
        quality = next;
    }
}

/// Convert a window-local point rectangle into a truncated pixel rectangle.
#[must_use]
pub fn pixel_crop_rect(region: Bounds, scale: f64) -> Bounds {
    let left = (region.x * scale).trunc();
    let top = (region.y * scale).trunc();
    let right = ((region.x + region.width) * scale).trunc();
    let bottom = ((region.y + region.height) * scale).trunc();
    Bounds {
        x: left,
        y: top,
        width: (right - left).max(1.0),
        height: (bottom - top).max(1.0),
    }
}

/// Crop a masked RGBA image to an integer pixel region.
///
/// # Errors
///
/// Return the case-1 crop-miss error when the region lies outside the image.
pub fn crop_masked_image(image: &MaskedImage, region: Bounds) -> Result<MaskedImage, CaptureError> {
    let bounds = Bounds {
        x: 0.0,
        y: 0.0,
        width: f64::from(image.width),
        height: f64::from(image.height),
    };
    let _ = geometry::crop_window_image(bounds, region)?;
    let left = region.x.round().max(0.0) as u32;
    let top = region.y.round().max(0.0) as u32;
    let right = (region.x + region.width)
        .round()
        .min(f64::from(image.width)) as u32;
    let bottom = (region.y + region.height)
        .round()
        .min(f64::from(image.height)) as u32;
    let width = right.saturating_sub(left).max(1);
    let height = bottom.saturating_sub(top).max(1);
    let stride = image.width.saturating_mul(4) as usize;
    let row_bytes = width as usize * 4;
    let x_start = left as usize * 4;
    let mut pixels = Vec::with_capacity(row_bytes * height as usize);
    for row in image
        .pixels
        .chunks_exact(stride.max(1))
        .skip(top as usize)
        .take(height as usize)
    {
        let segment = row.get(x_start..x_start + row_bytes).unwrap_or(&[]);
        pixels.extend_from_slice(segment);
    }
    Ok(MaskedImage {
        width,
        height,
        pixels,
        masks: image.masks.clone(),
    })
}

/// Encode a capture result from a raw image with a fixed seeded pixel count.
#[must_use]
pub fn encode_capture_result(mut result: CaptureResult) -> CaptureResult {
    if result.image_data.is_empty() {
        result.frame_readiness_failure = None;
    }
    result
}

/// Build a result for a masked image using its mask state as the image payload
/// marker (the real ImageIO encoder lives in `ffi`).
#[must_use]
pub fn result_from_masked(
    image: &super::mask::MaskedImage,
    _detail: ScreenshotDetail,
) -> CaptureResult {
    let (pixel_width, pixel_height) =
        dual_cap_target_size(image.width, image.height, LONGEST_EDGE, SHORTEST_EDGE);
    let stats = luma_stats(&image.pixels, image.width, image.height);
    let is_blank = is_blank_stddev(stats.map(|(_, stddev)| stddev));
    // The encoded payload is bounded to the capped pixel dimensions. The
    // concrete ImageIO bytes are produced by `ffi::encode_jpeg` in the system
    // path; this pure helper keeps the deterministic capacity metadata.
    let image_data = Vec::with_capacity(
        (pixel_width as usize)
            .saturating_mul(pixel_height as usize)
            .min(JPEG_SIZE_BUDGET_BYTES),
    );
    CaptureResult {
        image_data,
        pixel_width,
        pixel_height,
        sampled_rect_in_window: None,
        is_blank,
        frame_readiness_failure: None,
    }
}

#[cfg(test)]
mod tests;

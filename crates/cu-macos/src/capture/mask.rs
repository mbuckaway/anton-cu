// SPDX-License-Identifier: LicenseRef-Proprietary

//! Auth-dialog masking (RE3 RT31).

use cu_core::observation::snapshot::Bounds;
use cu_core::screenshot::{CaptureError, CaptureResult};

use super::encode::{self, encode_capture_result};
use super::geometry;
use super::query::ShareableWindow;

/// The two authentication-agent bundle ids masked before crop/encode.
pub const AUTH_MASK_BUNDLES: [&str; 2] = [
    "com.apple.SecurityAgent",
    "com.apple.LocalAuthentication.UIAgent",
];

/// A mutable in-memory image used by the post-processing pipeline.
#[derive(Debug, Clone, PartialEq)]
pub struct MaskedImage {
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// RGBA pixel bytes, row-major.
    pub pixels: Vec<u8>,
    /// Mask rectangles applied to the image.
    pub masks: Vec<Bounds>,
}

impl MaskedImage {
    /// Create a zero-filled RGBA image.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let len = usize::try_from(width)
            .ok()
            .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
            .and_then(|pixels| pixels.checked_mul(4))
            .unwrap_or(0);
        Self {
            width,
            height,
            pixels: vec![0_u8; len],
            masks: Vec::new(),
        }
    }
}

/// Return the mask rectangles of auth-agent windows intersecting the display.
#[must_use]
pub fn auth_mask_rects(windows: &[ShareableWindow], display: Bounds) -> Vec<Bounds> {
    windows
        .iter()
        .filter(|window| {
            window
                .bundle_id
                .as_deref()
                .is_some_and(|bundle| AUTH_MASK_BUNDLES.contains(&bundle))
        })
        .filter(|window| {
            let overlap = geometry::intersection(window.frame, display);
            overlap.is_some() || intersects_positive(window.frame, display)
        })
        .map(|window| window.frame)
        .collect()
}

fn intersects_positive(left: Bounds, right: Bounds) -> bool {
    left.x < right.x + right.width
        && left.x + left.width > right.x
        && left.y < right.y + right.height
        && left.y + left.height > right.y
}

/// Blank pixel regions under `rects` and record them on the image.
pub fn apply_masks(image: &mut MaskedImage, rects: &[Bounds]) {
    for rect in rects {
        image.masks.push(*rect);
        let x0 = rect.x.max(0.0).floor() as u32;
        let y0 = rect.y.max(0.0).floor() as u32;
        let x1 = (rect.x + rect.width).ceil().min(f64::from(image.width)) as u32;
        let y1 = (rect.y + rect.height).ceil().min(f64::from(image.height)) as u32;
        for y in y0..y1 {
            for x in x0..x1 {
                if let Some(pixel) = image.pixels.get_mut(((y * image.width + x) * 4) as usize) {
                    *pixel = 0;
                    if let Some(next) = image
                        .pixels
                        .get_mut(((y * image.width + x) * 4 + 1) as usize)
                    {
                        *next = 0;
                    }
                    if let Some(next) = image
                        .pixels
                        .get_mut(((y * image.width + x) * 4 + 2) as usize)
                    {
                        *next = 0;
                    }
                    if let Some(next) = image
                        .pixels
                        .get_mut(((y * image.width + x) * 4 + 3) as usize)
                    {
                        *next = 0;
                    }
                }
            }
        }
    }
}

/// Mask before crop and encode; return the encoded capture result.
///
/// # Errors
///
/// Return the typed crop error when the requested crop misses the image.
pub fn post_process<F>(
    image: &mut MaskedImage,
    windows: &[ShareableWindow],
    display: Bounds,
    crop: Option<Bounds>,
    encode: F,
) -> Result<CaptureResult, CaptureError>
where
    F: FnOnce(&MaskedImage) -> Result<CaptureResult, CaptureError>,
{
    let rects = auth_mask_rects(windows, display);
    apply_masks(image, &rects);
    let cropped = crop
        .map(|rect| encode::crop_masked_image(image, rect))
        .transpose()?;
    let target = cropped.as_ref().unwrap_or(image);
    let result = encode(target)?;
    Ok(encode_capture_result(result))
}

#[cfg(test)]
mod tests;

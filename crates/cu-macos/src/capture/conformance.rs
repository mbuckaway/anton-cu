// SPDX-License-Identifier: LicenseRef-Proprietary

//! Masked-auth-dialog conformance checks (RE12 RT158).
//!
//! The pure verdict in [`auth_dialog_masked`] and the pixel variance in
//! [`max_channel_variance`] decide the golden-host proof without any platform
//! call. [`auth_dialog_windows_on_screen`] and [`decode_jpeg_rgba`] are the
//! thin live helpers used by `examples/auth_mask_conformance.rs`; they never
//! print or store image bytes.

use cu_core::observation::snapshot::Bounds;
use cu_core::screenshot::CaptureError;
use objc2_app_kit::NSRunningApplication;

use super::mask::AUTH_MASK_BUNDLES;

/// One on-screen window record read from the Quartz window list.
#[derive(Debug, Clone, PartialEq)]
pub struct OnScreenWindow {
    /// The window-server id.
    pub window_id: u32,
    /// The owning process id.
    pub pid: i32,
    /// The window layer.
    pub layer: i32,
    /// The window frame in screen points.
    pub frame: Bounds,
}

/// One on-screen window owned by an authentication-agent bundle.
#[derive(Debug, Clone, PartialEq)]
pub struct AuthDialogWindow {
    /// The window-server id.
    pub window_id: u32,
    /// The owning process id.
    pub pid: i32,
    /// The owning bundle id.
    pub bundle_id: String,
    /// The window frame in screen points.
    pub frame: Bounds,
    /// The window layer.
    pub layer: i32,
}

/// The evidence collected by one masked-auth-dialog run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AuthDialogEvidence {
    /// Whether the control capture of the same screen succeeded.
    pub control_captured: bool,
    /// Whether the control capture reported a non-blank image.
    pub control_non_blank: bool,
    /// Whether the dialog-only window capture succeeded.
    pub dialog_captured: bool,
    /// Whether the dialog-only window capture reported a blank image.
    pub dialog_is_blank: bool,
    /// The maximum RGBA channel variance of the decoded dialog capture.
    pub masked_region_variance: Option<f64>,
}

/// Return true only when the control capture is non-blank, the dialog-only
/// window capture is blank, and the decoded masked region is constant.
#[must_use]
pub fn auth_dialog_masked(evidence: &AuthDialogEvidence) -> bool {
    evidence.control_captured
        && evidence.control_non_blank
        && evidence.dialog_captured
        && evidence.dialog_is_blank
        && evidence.masked_region_variance == Some(0.0)
}

/// Compute the maximum population variance across the four RGBA channels.
///
/// The numerator is integer-exact so a constant block reports exactly `0.0`.
/// Return `None` for an empty buffer or a byte length that is not a multiple
/// of four.
#[must_use]
pub fn max_channel_variance(pixels: &[u8]) -> Option<f64> {
    if pixels.is_empty() || pixels.len() % 4 != 0 {
        return None;
    }
    let count = u128::try_from(pixels.len() / 4).ok()?;
    let count_f = count as f64;
    let mut max = 0.0_f64;
    for channel in 0..4 {
        let mut sum = 0_u128;
        let mut sum_sq = 0_u128;
        for pixel in pixels.chunks_exact(4) {
            let value = u128::from(pixel[channel]);
            sum += value;
            sum_sq += value * value;
        }
        let numerator = count * sum_sq - sum * sum;
        let variance = numerator as f64 / (count_f * count_f);
        if variance > max {
            max = variance;
        }
    }
    Some(max)
}

/// Filter and sort on-screen windows to authentication-agent windows.
///
/// A window qualifies when its owner bundle id is one of
/// [`AUTH_MASK_BUNDLES`] and its frame has a positive area. Results are sorted
/// by descending area then ascending window id.
#[must_use]
pub fn auth_dialog_windows(
    windows: &[OnScreenWindow],
    bundle_for_pid: impl Fn(i32) -> Option<String>,
) -> Vec<AuthDialogWindow> {
    let mut found: Vec<AuthDialogWindow> = windows
        .iter()
        .filter(|window| window.frame.width > 0.0 && window.frame.height > 0.0)
        .filter_map(|window| {
            let bundle_id = bundle_for_pid(window.pid)?;
            AUTH_MASK_BUNDLES
                .contains(&bundle_id.as_str())
                .then_some(AuthDialogWindow {
                    window_id: window.window_id,
                    pid: window.pid,
                    bundle_id,
                    frame: window.frame,
                    layer: window.layer,
                })
        })
        .collect();
    found.sort_by(|left, right| {
        let area = |window: &AuthDialogWindow| window.frame.width * window.frame.height;
        area(right)
            .total_cmp(&area(left))
            .then_with(|| left.window_id.cmp(&right.window_id))
    });
    found
}

/// Read the on-screen windows owned by an authentication-agent bundle.
///
/// # Errors
///
/// Return [`CaptureError::Message`] when the window list is unavailable.
pub fn auth_dialog_windows_on_screen() -> Result<Vec<AuthDialogWindow>, CaptureError> {
    let raw = crate::ffi::copy_on_screen_windows()
        .map_err(|_| CaptureError::Message("on-screen window list unavailable".to_owned()))?;
    let windows = on_screen_windows_from_raw(raw);
    Ok(auth_dialog_windows(&windows, system_bundle_id))
}

/// Decode JPEG capture bytes into row-major RGBA pixels.
///
/// # Errors
///
/// Return [`CaptureError::Message`] when the bytes do not decode.
pub fn decode_jpeg_rgba(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), CaptureError> {
    crate::ffi::decode_jpeg_rgba(bytes).map(|pixels| (pixels.width, pixels.height, pixels.pixels))
}

fn on_screen_windows_from_raw(raw: Vec<crate::ffi::RawCgWindowInfo>) -> Vec<OnScreenWindow> {
    raw.into_iter()
        .filter_map(|info| {
            let window_id = u32::try_from(info.window_number?).ok()?;
            let pid = i32::try_from(info.owner_pid?).ok()?;
            let layer = i32::try_from(info.layer.unwrap_or(0)).ok()?;
            let bounds = info.bounds?;
            Some(OnScreenWindow {
                window_id,
                pid,
                layer,
                frame: Bounds {
                    x: bounds.x,
                    y: bounds.y,
                    width: bounds.width,
                    height: bounds.height,
                },
            })
        })
        .collect()
}

fn system_bundle_id(pid: i32) -> Option<String> {
    let application = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
    application
        .bundleIdentifier()
        .map(|bundle| bundle.to_string())
}

#[cfg(test)]
mod tests;

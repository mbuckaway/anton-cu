// SPDX-License-Identifier: LicenseRef-Proprietary

//! Target selection for the five capture modes (RE3 RT29).

use cu_core::screenshot::{CaptureError, CaptureMode};

use super::query::{ShareableDisplay, ShareableWindow};

/// Return the five modes in source tag order 0–4.
#[must_use]
pub const fn mode_order() -> [CaptureMode; 5] {
    [
        CaptureMode::WindowById,
        CaptureMode::AppByPid,
        CaptureMode::WindowByIdIgnoringShadows,
        CaptureMode::Subregion,
        CaptureMode::Display,
    ]
}

/// Find a window by id; miss is `window <id> not found`.
///
/// # Errors
///
/// Return the case-0 message error when the window is absent.
pub fn select_window_by_id(windows: &[ShareableWindow], id: u32) -> Result<usize, CaptureError> {
    windows
        .iter()
        .position(|window| window.window_id == id)
        .ok_or_else(|| CaptureError::Message(format!("window {id} not found")))
}

/// Find a panel-proxy window by id; miss is `panel proxy window <id> not found`.
///
/// # Errors
///
/// Return the case-0 message error when the proxy window is absent.
pub fn select_panel_proxy_window(
    windows: &[ShareableWindow],
    id: u32,
) -> Result<usize, CaptureError> {
    windows
        .iter()
        .position(|window| window.window_id == id)
        .ok_or_else(|| CaptureError::Message(format!("panel proxy window {id} not found")))
}

/// Select the best window for an app pid; empty candidates is `no app for pid <pid>`.
///
/// # Errors
///
/// Return the case-0 message error when the pid has no candidate window.
pub fn select_app_target(windows: &[ShareableWindow], pid: i32) -> Result<usize, CaptureError> {
    windows
        .iter()
        .enumerate()
        .filter(|(_, window)| window.pid == pid)
        .max_by(|(_, left), (_, right)| {
            let left_area = left.frame.width * left.frame.height;
            let right_area = right.frame.width * right.frame.height;
            left_area
                .partial_cmp(&right_area)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(index, _)| index)
        .ok_or_else(|| CaptureError::Message(format!("no app for pid {pid}")))
}

/// Select a display, preferring the one with maximal overlap with `region`.
///
/// # Errors
///
/// Return `no display` when there are no displays.
pub fn select_display(
    displays: &[ShareableDisplay],
    region: Option<cu_core::observation::snapshot::Bounds>,
) -> Result<usize, CaptureError> {
    if displays.is_empty() {
        return Err(CaptureError::Message("no display".to_owned()));
    }
    let Some(region) = region else {
        return Ok(0);
    };
    displays
        .iter()
        .enumerate()
        .max_by(|(_, left), (_, right)| {
            let left_overlap = super::geometry::intersection(region, left.frame)
                .map_or(0.0, |rect| rect.width * rect.height);
            let right_overlap = super::geometry::intersection(region, right.frame)
                .map_or(0.0, |rect| rect.width * rect.height);
            left_overlap
                .partial_cmp(&right_overlap)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(index, _)| index)
        .ok_or_else(|| CaptureError::Message("no display".to_owned()))
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Core screenshot request, result and error taxonomy (RE3 RT29/RT31).

use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::observation::snapshot::Bounds;

/// The screenshot detail level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScreenshotDetail {
    /// The standard detail level.
    #[default]
    Standard,
    /// The high detail level.
    High,
}

impl ScreenshotDetail {
    /// The longest-edge cap for both detail levels (0.7.10 `longestEdge`).
    pub const LONGEST_EDGE: u32 = 2048;
    /// The shortest-edge cap for both detail levels (0.7.10 `shortestEdge`).
    pub const SHORTEST_EDGE: u32 = 1536;

    /// Return the source raw value string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::High => "high",
        }
    }
}

/// The five capture modes in source tag order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureMode {
    /// Tag 0: window by id.
    WindowById = 0,
    /// Tag 1: app by pid (smart target).
    AppByPid = 1,
    /// Tag 2: window by id ignoring shadows.
    WindowByIdIgnoringShadows = 2,
    /// Tag 3: subregion.
    Subregion = 3,
    /// Tag 4: display.
    Display = 4,
}

impl CaptureMode {
    /// Return the source tag (0–4).
    #[must_use]
    pub const fn tag(self) -> u8 {
        self as u8
    }

    /// Parse a source tag; return `None` outside 0–4.
    #[must_use]
    pub const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            0 => Some(Self::WindowById),
            1 => Some(Self::AppByPid),
            2 => Some(Self::WindowByIdIgnoringShadows),
            3 => Some(Self::Subregion),
            4 => Some(Self::Display),
            _ => None,
        }
    }
}

/// Identify the capture session that owns a leased window capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionOwner {
    /// The session id.
    pub session: Uuid,
    /// The request id.
    pub request: Uuid,
}

impl SessionOwner {
    /// Create an owner from its two UUIDs.
    #[must_use]
    pub const fn new(session: Uuid, request: Uuid) -> Self {
        Self { session, request }
    }
}

/// The platform-neutral screenshot request.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenshotRequest {
    /// The target process id.
    pub pid: i32,
    /// The capture mode.
    pub mode: CaptureMode,
    /// Optional crop-to-rect in window-local points.
    pub crop_to_rect: Option<Bounds>,
    /// Optional explicit window id.
    pub window_id: Option<u32>,
    /// Optional subregion in screen points.
    pub subregion: Option<Bounds>,
    /// The detail level.
    pub detail: ScreenshotDetail,
    /// Whether to maintain a leased window capture session.
    pub maintain_window_capture: bool,
    /// The optional capture-session owner.
    pub session_owner: Option<SessionOwner>,
}

impl Default for ScreenshotRequest {
    fn default() -> Self {
        Self {
            pid: 0,
            mode: CaptureMode::Display,
            crop_to_rect: None,
            window_id: None,
            subregion: None,
            detail: ScreenshotDetail::Standard,
            maintain_window_capture: false,
            session_owner: None,
        }
    }
}

/// The screenshot error taxonomy: case 0 message, case 1 crop, case 2 permission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureError {
    /// Case 0: a message-carrying failure.
    Message(String),
    /// Case 1: the requested window crop lies outside the captured display.
    Crop(String),
    /// Case 2: screen recording permission is not granted.
    PermissionDenied,
}

impl fmt::Display for CaptureError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message(message) | Self::Crop(message) => formatter.write_str(message),
            Self::PermissionDenied => formatter.write_str("screen recording permission denied"),
        }
    }
}

impl std::error::Error for CaptureError {}

/// The bounded JPEG capture result.
#[derive(Debug, Clone, PartialEq)]
pub struct CaptureResult {
    /// The JPEG image bytes.
    pub image_data: Vec<u8>,
    /// The decoded pixel width.
    pub pixel_width: u32,
    /// The decoded pixel height.
    pub pixel_height: u32,
    /// The window-local sampled rectangle, when known.
    pub sampled_rect_in_window: Option<Bounds>,
    /// Whether the luminance standard deviation was below 1.5.
    pub is_blank: bool,
    /// The optional frame-readiness failure text.
    pub frame_readiness_failure: Option<String>,
}

/// One bounded per-window screenshot in `GetAppStateResult.screenshots`.
///
/// The eleven wire keys and their optionality match
/// `fixtures/kimicu-0.7.10/result/get-app-state-subshapes.json`
/// (`ServiceIPC.BoundedScreenshot`): id, window_id, z_index, origin_x,
/// origin_y, width, height, screenshot_width, screenshot_height, and the
/// optional image_base64 and screenshot_detail.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoundedScreenshot {
    /// The screenshot id.
    pub id: String,
    /// The window-server id.
    pub window_id: u32,
    /// The window stacking index.
    pub z_index: i64,
    /// The window-local horizontal origin.
    pub origin_x: f64,
    /// The window-local vertical origin.
    pub origin_y: f64,
    /// The captured window width in points.
    pub width: f64,
    /// The captured window height in points.
    pub height: f64,
    /// The encoded screenshot pixel width.
    pub screenshot_width: i64,
    /// The encoded screenshot pixel height.
    pub screenshot_height: i64,
    /// The base64 JPEG payload, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_base64: Option<String>,
    /// The screenshot detail level, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screenshot_detail: Option<ScreenshotDetail>,
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `click` arguments and schema.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The minimum click count.
pub const COUNT_MIN: u32 = 1;

/// The maximum click count.
pub const COUNT_MAX: u32 = 3;

/// The minimum hold duration in milliseconds.
pub const HOLD_MS_MIN: i64 = 0;

/// The maximum hold duration in milliseconds.
pub const HOLD_MS_MAX: i64 = 500;

/// The default hold duration in milliseconds.
pub const HOLD_MS_DEFAULT: i64 = 40;

/// A mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Button {
    /// The left button.
    Left,
    /// The right button.
    Right,
    /// The middle button.
    Middle,
}

/// The explicit mouse channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    /// Existing routing; the default.
    Auto,
    /// The SkyLight channel.
    Skylight,
    /// The public `postToPid` channel.
    Public,
}

/// The decoded arguments of `click`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Args {
    /// Allow one foreground retry when policy permits it.
    pub allow_foreground_fallback: Option<bool>,
    /// The app name or bundle id filter.
    pub app: Option<String>,
    /// The mouse button (alias of `mouse_button`).
    pub button: Option<Button>,
    /// The explicit mouse channel.
    pub channel: Option<Channel>,
    /// The click count, 1..=3.
    pub count: Option<u32>,
    /// The press duration in milliseconds; default 40.
    pub hold_ms: i64,
    /// The pre-down hover dwell in milliseconds.
    pub hover_ms: Option<i64>,
    /// The node index from `get_app_state`.
    pub index: Option<i64>,
    /// The canonical mouse button.
    pub mouse_button: Option<Button>,
    /// The process id filter.
    pub pid: Option<i32>,
    /// The screenshot id for coordinate clicks.
    pub screenshot_id: Option<String>,
    /// The AX snapshot id for indexed clicks.
    pub snapshot_id: Option<String>,
    /// Opt in to AX postcondition verification.
    pub verify_after: Option<bool>,
    /// The window id.
    pub window_id: Option<u32>,
    /// The screenshot pixel x coordinate.
    pub x: Option<f64>,
    /// The screenshot pixel y coordinate.
    pub y: Option<f64>,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            allow_foreground_fallback: None,
            app: None,
            button: None,
            channel: None,
            count: None,
            hold_ms: HOLD_MS_DEFAULT,
            hover_ms: None,
            index: None,
            mouse_button: None,
            pid: None,
            screenshot_id: None,
            snapshot_id: None,
            verify_after: None,
            window_id: None,
            x: None,
            y: None,
        }
    }
}

/// Return the `click` input schema without description prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "allow_foreground_fallback": {"type": "boolean"},
            "app": {"type": "string"},
            "button": {
                "enum": ["left", "right", "middle"],
                "type": "string"
            },
            "channel": {
                "enum": ["auto", "skylight", "public"],
                "type": "string"
            },
            "count": {"type": "integer"},
            "hold_ms": {"type": "integer"},
            "hover_ms": {"type": "integer"},
            "index": {"type": "integer"},
            "mouse_button": {
                "enum": ["left", "right", "middle"],
                "type": "string"
            },
            "pid": {"type": "integer"},
            "screenshot_id": {"type": "string"},
            "snapshot_id": {"type": "string"},
            "verify_after": {"type": "boolean"},
            "window_id": {"type": "integer"},
            "x": {"type": "number"},
            "y": {"type": "number"}
        },
        "type": "object"
    })
}

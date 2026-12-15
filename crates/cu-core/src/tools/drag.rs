// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `drag` arguments and schema.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The decoded arguments of `drag`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Args {
    /// The app name or bundle id filter.
    pub app: Option<String>,
    /// The required start x coordinate.
    pub from_x: f64,
    /// The required start y coordinate.
    pub from_y: f64,
    /// The press-and-hold duration in milliseconds.
    pub hold_ms: Option<i64>,
    /// The process id filter.
    pub pid: Option<i32>,
    /// The screenshot id.
    pub screenshot_id: Option<String>,
    /// The gap between interpolated moves in milliseconds.
    pub step_ms: Option<i64>,
    /// The number of interpolated steps.
    pub steps: Option<i64>,
    /// The required end x coordinate.
    pub to_x: f64,
    /// The required end y coordinate.
    pub to_y: f64,
    /// The window id.
    pub window_id: Option<u32>,
}

/// Return the `drag` input schema without description prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "app": {"type": "string"},
            "from_x": {"type": "number"},
            "from_y": {"type": "number"},
            "hold_ms": {"type": "integer"},
            "pid": {"type": "integer"},
            "screenshot_id": {"type": "string"},
            "step_ms": {"type": "integer"},
            "steps": {"type": "integer"},
            "to_x": {"type": "number"},
            "to_y": {"type": "number"},
            "window_id": {"type": "integer"}
        },
        "required": ["from_x", "from_y", "to_x", "to_y"],
        "type": "object"
    })
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `scroll` arguments and schema.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The decoded arguments of `scroll`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Args {
    /// The app name or bundle id filter.
    pub app: Option<String>,
    /// Legacy horizontal delta; positive scrolls right.
    pub dx: Option<i64>,
    /// Legacy vertical delta; positive scrolls up.
    pub dy: Option<i64>,
    /// The node index from `get_app_state`.
    pub index: Option<i64>,
    /// Page count; positive scrolls up, negative scrolls down.
    pub page: Option<i64>,
    /// The process id filter.
    pub pid: Option<i32>,
    /// The screenshot id.
    pub screenshot_id: Option<String>,
    /// The AX snapshot id for the index.
    pub snapshot_id: Option<String>,
    /// The window id.
    pub window_id: Option<u32>,
    /// The screenshot pixel x coordinate.
    pub x: Option<f64>,
    /// The screenshot pixel y coordinate.
    pub y: Option<f64>,
}

/// Return the `scroll` input schema without description prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "app": {"type": "string"},
            "dx": {"type": "integer"},
            "dy": {"type": "integer"},
            "index": {"type": "integer"},
            "page": {"type": "integer"},
            "pid": {"type": "integer"},
            "screenshot_id": {"type": "string"},
            "snapshot_id": {"type": "string"},
            "window_id": {"type": "integer"},
            "x": {"type": "number"},
            "y": {"type": "number"}
        },
        "type": "object"
    })
}

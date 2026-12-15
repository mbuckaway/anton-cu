// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `type_text` arguments and schema.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The decoded arguments of `type_text`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Args {
    /// Force the foreground input path.
    pub activate: Option<bool>,
    /// The app name or bundle id filter.
    pub app: Option<String>,
    /// Select all and delete before typing.
    pub clear: Option<bool>,
    /// The snapshot index to click-focus before typing.
    pub index: Option<i64>,
    /// The process id filter.
    pub pid: Option<i32>,
    /// The screenshot id.
    pub screenshot_id: Option<String>,
    /// The AX snapshot id for the index.
    pub snapshot_id: Option<String>,
    /// Press Return after typing.
    pub submit: Option<bool>,
    /// The required text to type.
    pub text: String,
    /// The window id.
    pub window_id: Option<u32>,
    /// The screenshot pixel x coordinate.
    pub x: Option<f64>,
    /// The screenshot pixel y coordinate.
    pub y: Option<f64>,
}

/// Return the `type_text` input schema without description prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "activate": {"type": "boolean"},
            "app": {"type": "string"},
            "clear": {"type": "boolean"},
            "index": {"type": "integer"},
            "pid": {"type": "integer"},
            "screenshot_id": {"type": "string"},
            "snapshot_id": {"type": "string"},
            "submit": {"type": "boolean"},
            "text": {"type": "string"},
            "window_id": {"type": "integer"},
            "x": {"type": "number"},
            "y": {"type": "number"}
        },
        "required": ["text"],
        "type": "object"
    })
}

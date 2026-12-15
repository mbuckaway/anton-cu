// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `press_key` arguments and schema.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The decoded arguments of `press_key`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Args {
    /// Use the raise fallback path.
    pub activate: Option<bool>,
    /// The app name or bundle id filter.
    pub app: Option<String>,
    /// The required key or whitespace-separated key batch.
    pub keys: String,
    /// The process id filter.
    pub pid: Option<i32>,
    /// The screenshot id.
    pub screenshot_id: Option<String>,
    /// The window id.
    pub window_id: Option<u32>,
}

/// Return the `press_key` input schema without description prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "activate": {"type": "boolean"},
            "app": {"type": "string"},
            "keys": {"type": "string"},
            "pid": {"type": "integer"},
            "screenshot_id": {"type": "string"},
            "window_id": {"type": "integer"}
        },
        "required": ["keys"],
        "type": "object"
    })
}

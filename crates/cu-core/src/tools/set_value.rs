// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `set_value` arguments and schema.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The decoded arguments of `set_value`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Args {
    /// The app name or bundle id filter.
    pub app: Option<String>,
    /// Submit an `AXSearchField` after a verified write.
    pub autosubmit: Option<bool>,
    /// The required node index.
    pub index: i64,
    /// The process id filter.
    pub pid: Option<i32>,
    /// The screenshot id.
    pub screenshot_id: Option<String>,
    /// The AX snapshot id for the index.
    pub snapshot_id: Option<String>,
    /// The required value to set.
    pub value: String,
    /// The window id.
    pub window_id: Option<u32>,
}

/// Return the `set_value` input schema without description prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "app": {"type": "string"},
            "autosubmit": {"type": "boolean"},
            "index": {"type": "integer"},
            "pid": {"type": "integer"},
            "screenshot_id": {"type": "string"},
            "snapshot_id": {"type": "string"},
            "value": {"type": "string"},
            "window_id": {"type": "integer"}
        },
        "required": ["index", "value"],
        "type": "object"
    })
}

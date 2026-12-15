// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `perform_secondary_action` arguments and schema.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The default secondary action name.
pub const DEFAULT_ACTION: &str = "AXShowMenu";

fn default_action() -> String {
    DEFAULT_ACTION.to_owned()
}

/// The decoded arguments of `perform_secondary_action`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Args {
    /// The action name; default `AXShowMenu`.
    #[serde(default = "default_action")]
    pub action: String,
    /// The app name or bundle id filter.
    pub app: Option<String>,
    /// The required node index.
    pub index: i64,
    /// The process id filter.
    pub pid: Option<i32>,
    /// The screenshot id.
    pub screenshot_id: Option<String>,
    /// The AX snapshot id for the index.
    pub snapshot_id: Option<String>,
    /// The window id.
    pub window_id: Option<u32>,
}

/// Return the `perform_secondary_action` input schema without description
/// prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "action": {"type": "string"},
            "app": {"type": "string"},
            "index": {"type": "integer"},
            "pid": {"type": "integer"},
            "screenshot_id": {"type": "string"},
            "snapshot_id": {"type": "string"},
            "window_id": {"type": "integer"}
        },
        "required": ["index"],
        "type": "object"
    })
}

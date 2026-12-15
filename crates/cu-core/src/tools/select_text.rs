// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `select_text` arguments and schema.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The selection style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Selection {
    /// Select the requested content; the default.
    #[default]
    Text,
    /// Place the caret before the match.
    CursorBefore,
    /// Place the caret after the match.
    CursorAfter,
}

/// The decoded arguments of `select_text`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Args {
    /// The app name or bundle id filter.
    pub app: Option<String>,
    /// The required node index.
    pub index: i64,
    /// The selection length.
    pub length: Option<i64>,
    /// The process id filter.
    pub pid: Option<i32>,
    /// The text before the match used to disambiguate.
    pub prefix: Option<String>,
    /// The screenshot id.
    pub screenshot_id: Option<String>,
    /// The selection style; default text.
    #[serde(default)]
    pub selection: Selection,
    /// The AX snapshot id for the index.
    pub snapshot_id: Option<String>,
    /// The selection start offset.
    pub start: Option<i64>,
    /// The text after the match used to disambiguate.
    pub suffix: Option<String>,
    /// The text to select.
    pub text: Option<String>,
    /// The window id.
    pub window_id: Option<u32>,
}

/// Return the `select_text` input schema without description prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "app": {"type": "string"},
            "index": {"type": "integer"},
            "length": {"type": "integer"},
            "pid": {"type": "integer"},
            "prefix": {"type": "string"},
            "screenshot_id": {"type": "string"},
            "selection": {
                "enum": ["text", "cursor_before", "cursor_after"],
                "type": "string"
            },
            "snapshot_id": {"type": "string"},
            "start": {"type": "integer"},
            "suffix": {"type": "string"},
            "text": {"type": "string"},
            "window_id": {"type": "integer"}
        },
        "required": ["index"],
        "type": "object"
    })
}

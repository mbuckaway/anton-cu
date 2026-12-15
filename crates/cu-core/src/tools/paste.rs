// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `paste` arguments and schema.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The clipboard representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// Plain text; the default.
    #[default]
    Text,
    /// Markdown source.
    Md,
    /// Rich-text HTML.
    Html,
}

/// The decoded arguments of `paste`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Args {
    /// The app name or bundle id filter.
    pub app: Option<String>,
    /// The clipboard format; default text.
    #[serde(default)]
    pub format: Format,
    /// The process id filter.
    pub pid: Option<i32>,
    /// The screenshot id.
    pub screenshot_id: Option<String>,
    /// The required text to paste.
    pub text: String,
    /// The window id.
    pub window_id: Option<u32>,
}

/// Return the `paste` input schema without description prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "app": {"type": "string"},
            "format": {
                "default": "text",
                "enum": ["text", "md", "html"],
                "type": "string"
            },
            "pid": {"type": "integer"},
            "screenshot_id": {"type": "string"},
            "text": {"type": "string"},
            "window_id": {"type": "integer"}
        },
        "required": ["text"],
        "type": "object"
    })
}

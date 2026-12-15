// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `debug_tap` arguments and schema.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The default tap duration in seconds.
pub const SECONDS_DEFAULT: f64 = 30.0;

fn default_seconds() -> f64 {
    SECONDS_DEFAULT
}

/// The decoded arguments of `debug_tap`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Args {
    /// The app name or bundle id filter.
    pub app: Option<String>,
    /// The process id filter.
    pub pid: Option<i32>,
    /// The tap duration in seconds; default 30.0.
    pub seconds: f64,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            app: None,
            pid: None,
            seconds: default_seconds(),
        }
    }
}

/// Return the `debug_tap` input schema without description prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "app": {"type": "string"},
            "pid": {"type": "integer"},
            "seconds": {"type": "number"}
        },
        "type": "object"
    })
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `debug_tap` arguments and schema.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The default tap duration in seconds.
pub const SECONDS_DEFAULT: f64 = 30.0;

/// The environment key that selects the mouse-only event set.
///
/// It selects only the mask when the `debug-tap` feature is on; no
/// environment variable enables the tool (RD-19/D-22).
pub const MOUSE_ONLY_ENV: &str = "ANTON_CU_TAP_MOUSE_ONLY";

/// The event types tapped when [`MOUSE_ONLY_ENV`] is `1`.
pub const MOUSE_ONLY_EVENT_TYPES: [u8; 2] = [1, 2];

/// The full event type list of the session tap.
pub const FULL_EVENT_TYPES: [u8; 11] = [1, 2, 3, 4, 5, 6, 7, 22, 10, 11, 12];

/// Return the event type list for `mouse_only`.
///
/// Return `[1, 2]` when `mouse_only` is true, else the full 11-type list.
#[must_use]
pub fn debug_tap_mask(mouse_only: bool) -> &'static [u8] {
    if mouse_only {
        &MOUSE_ONLY_EVENT_TYPES
    } else {
        &FULL_EVENT_TYPES
    }
}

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

/// Return whether `debug_tap` is available in this build.
///
/// RD-19/D-22: the `debug-tap` Cargo feature is the only gate. It is off by
/// default, and no environment variable enables the tool.
#[must_use]
pub const fn available() -> bool {
    cfg!(feature = "debug-tap")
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

#[cfg(test)]
mod tests;

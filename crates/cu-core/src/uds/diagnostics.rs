// SPDX-License-Identifier: LicenseRef-Proprietary

//! The interruption diagnostics line.
//!
//! One compact JSON object is written to stderr for each interrupted request,
//! followed by a single newline. The line carries `request_id`, `method` and
//! `error_code` merged over the per-request stage timings (`stage`, `queue_ms`,
//! `permission_ms`, `ax_ms`, `capture_ms`).

use serde_json::{Map, Value};

use super::json::WireKeys;

/// The reason that a logical close records for each interrupted request.
pub const REASON_DISCONNECTED: &str = super::pending::DISCONNECTED_REASON;

/// The reason that a client cancel records.
pub const REASON_CANCELLED: &str = "cancelled";

/// The reason that a deadline expiry records.
pub const REASON_DEADLINE_EXCEEDED: &str = "deadline_exceeded";

/// The stage name that a request carries before a handler enters one.
pub const DEFAULT_STAGE: &str = "queue";

/// The per-request stage timings merged into an interruption line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostics {
    /// The current request stage.
    pub stage: String,
    /// The time spent queued, in milliseconds.
    pub queue_ms: u64,
    /// The time spent checking permissions, in milliseconds.
    pub permission_ms: u64,
    /// The time spent in accessibility work, in milliseconds.
    pub ax_ms: u64,
    /// The time spent capturing, in milliseconds.
    pub capture_ms: u64,
}

impl Default for Diagnostics {
    fn default() -> Self {
        Self {
            stage: DEFAULT_STAGE.to_owned(),
            queue_ms: 0,
            permission_ms: 0,
            ax_ms: 0,
            capture_ms: 0,
        }
    }
}

/// Format one compact interruption line with the default diagnostics snapshot.
///
/// The returned string is one JSON object followed by exactly one newline.
#[must_use]
pub fn record(request_id: &str, method: &str, error_code: &str) -> String {
    record_with(request_id, method, error_code, &Diagnostics::default())
}

/// Format one compact interruption line from a diagnostics snapshot.
///
/// `request_id`, `method` and `error_code` are merged over the snapshot's
/// `stage` and timing keys. The returned string is one JSON object followed by
/// exactly one newline.
#[must_use]
pub fn record_with(
    request_id: &str,
    method: &str,
    error_code: &str,
    diagnostics: &Diagnostics,
) -> String {
    let mut object = Map::new();
    object.insert(
        WireKeys::STAGE.to_owned(),
        Value::String(diagnostics.stage.clone()),
    );
    object.insert(
        WireKeys::QUEUE_MS.to_owned(),
        Value::from(diagnostics.queue_ms),
    );
    object.insert(
        WireKeys::PERMISSION_MS.to_owned(),
        Value::from(diagnostics.permission_ms),
    );
    object.insert(WireKeys::AX_MS.to_owned(), Value::from(diagnostics.ax_ms));
    object.insert(
        WireKeys::CAPTURE_MS.to_owned(),
        Value::from(diagnostics.capture_ms),
    );
    object.insert(
        WireKeys::REQUEST_ID.to_owned(),
        Value::String(request_id.to_owned()),
    );
    object.insert(
        WireKeys::METHOD.to_owned(),
        Value::String(method.to_owned()),
    );
    object.insert(
        WireKeys::ERROR_CODE.to_owned(),
        Value::String(error_code.to_owned()),
    );
    let mut line = serde_json::to_string(&Value::Object(object)).unwrap_or_default();
    line.push('\n');
    line
}

#[cfg(test)]
mod tests;

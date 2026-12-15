// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `launch_app` arguments, schema and result envelope.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::platform::ProcessAndWindows;
use crate::tools::resolve::resolve_pid;

/// The refusal for a missing or empty app argument.
pub const ERROR_REQUIRES_APP: &str = "launch_app requires app";

/// The prefix of the launch-resolution failure text.
const ERROR_LAUNCH_PREFIX: &str = "could not launch or resolve app: ";

/// The success message prefix.
const LAUNCHED_PREFIX: &str = "launched ";

/// The delivery backend reported on success.
const USED_BACKEND: &str = "launch_services";

/// The minimum timeout budget in milliseconds.
pub const TIMEOUT_MS_MIN: i64 = 0;

/// The maximum timeout budget in milliseconds.
pub const TIMEOUT_MS_MAX: i64 = 10_000;

/// The default timeout budget in milliseconds.
pub const TIMEOUT_MS_DEFAULT: i64 = 5_000;

fn default_timeout_ms() -> i64 {
    TIMEOUT_MS_DEFAULT
}

/// The decoded arguments of `launch_app`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Args {
    /// The app name or bundle id to launch.
    pub app: String,
    /// Wait for the primary window without activating; default false.
    #[serde(default)]
    pub wait_for_window: bool,
    /// Primary-window wait budget in milliseconds; default 5000.
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: i64,
}

/// The `launch_app` result envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Result {
    /// Whether the call succeeded.
    pub ok: bool,
    /// The success message, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The delivery backend, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used_backend: Option<String>,
    /// Whether the frontmost app changed, when measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foreground_changed: Option<bool>,
    /// The failure text, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Result {
    /// Build the success envelope for `app`.
    #[must_use]
    pub fn success(app: &str) -> Self {
        Self {
            ok: true,
            message: Some(format!("{LAUNCHED_PREFIX}{app}")),
            used_backend: Some(USED_BACKEND.to_owned()),
            foreground_changed: Some(false),
            error: None,
        }
    }

    /// Build the failure envelope.
    #[must_use]
    pub fn failure(error: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: None,
            used_backend: None,
            foreground_changed: None,
            error: Some(error.into()),
        }
    }

    /// Convert the envelope to its JSON wire value.
    #[must_use]
    pub fn into_value(self) -> Value {
        let mut map = Map::new();
        map.insert("ok".to_owned(), json!(self.ok));
        if let Some(message) = self.message {
            map.insert("message".to_owned(), json!(message));
        }
        if let Some(used_backend) = self.used_backend {
            map.insert("used_backend".to_owned(), json!(used_backend));
        }
        if let Some(foreground_changed) = self.foreground_changed {
            map.insert("foreground_changed".to_owned(), json!(foreground_changed));
        }
        if let Some(error) = self.error {
            map.insert("error".to_owned(), json!(error));
        }
        Value::Object(map)
    }
}

/// Report one `launch_app` decode failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgsError {
    /// The `app` argument is missing or malformed.
    RequiresApp,
}

impl std::fmt::Display for ArgsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(ERROR_REQUIRES_APP)
    }
}

impl std::error::Error for ArgsError {}

impl From<ArgsError> for String {
    fn from(error: ArgsError) -> Self {
        error.to_string()
    }
}

/// Decode `launch_app` arguments from a JSON object.
///
/// # Errors
///
/// Return [`ArgsError`] when the object does not decode.
pub fn from_arguments(arguments: &Map<String, Value>) -> std::result::Result<Args, ArgsError> {
    crate::tools::decode_arguments(arguments).map_err(|_| ArgsError::RequiresApp)
}

/// Run `launch_app` over the platform seam without activating the app.
#[must_use]
pub fn run(apps: &impl ProcessAndWindows, args: &Args) -> Result {
    if args.app.is_empty() {
        return Result::failure(ERROR_REQUIRES_APP);
    }
    match resolve_pid(apps, None, Some(&args.app), true) {
        Ok(Some(_pid)) => Result::success(&args.app),
        Ok(None) | Err(_) => Result::failure(format!("{ERROR_LAUNCH_PREFIX}{}", args.app)),
    }
}

/// Return the `launch_app` input schema without description prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "app": {"type": "string"},
            "wait_for_window": {"type": "boolean", "default": false},
            "timeout_ms": {
                "type": "integer",
                "minimum": TIMEOUT_MS_MIN,
                "maximum": TIMEOUT_MS_MAX,
                "default": TIMEOUT_MS_DEFAULT
            }
        },
        "required": ["app"],
        "type": "object"
    })
}

#[cfg(test)]
mod tests;

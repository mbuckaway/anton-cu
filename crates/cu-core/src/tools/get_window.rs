// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `get_window` arguments, schema and typed result envelope.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::platform::ProcessAndWindows;
use crate::tools::list_windows::WindowEntry;
use crate::tools::resolve::{resolve_pid, stale_window_message};

/// The pinned refusal for a zero id and any decode failure.
pub const ERROR_WINDOW_ID_REQUIRED: &str = "get_window requires a non-zero window_id";

/// The refusal for an unresolved app selector.
pub const ERROR_NO_TARGET_APP: &str = crate::tools::resolve::ERROR_NO_TARGET_APP;

/// The literal app-resolution failure with the un-substituted backslash text.
pub const ERROR_RESOLVE_APP_LITERAL: &str =
    "could not resolve app for window_id \\(args.window_id)";

/// The stable machine code for a missing window.
pub const ERROR_CODE_STALE_WINDOW: &str = "stale_window";

/// The decoded arguments of `get_window`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Args {
    /// The app name or bundle id filter.
    pub app: Option<String>,
    /// The process id filter.
    pub pid: Option<i32>,
    /// The required window id.
    pub window_id: u32,
}

/// The bespoke `get_window` result envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Result {
    /// Whether the call succeeded.
    pub ok: bool,
    /// The matched window, when found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowEntry>,
    /// The failure text, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The stable failure code, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
}

impl Result {
    /// Build the failure envelope without a stable code.
    #[must_use]
    pub fn failure(error: impl Into<String>) -> Self {
        Self {
            ok: false,
            window: None,
            error: Some(error.into()),
            error_code: None,
        }
    }

    /// Build the stale-window failure for `window_id`.
    #[must_use]
    pub fn stale(window_id: u32) -> Self {
        Self {
            ok: false,
            window: None,
            error: Some(stale_window_message(window_id)),
            error_code: Some(ERROR_CODE_STALE_WINDOW.to_owned()),
        }
    }

    /// Convert the envelope to its JSON wire value.
    #[must_use]
    pub fn into_value(self) -> Value {
        let mut map = Map::new();
        map.insert("ok".to_owned(), json!(self.ok));
        if let Some(window) = self.window {
            map.insert("window".to_owned(), json!(window));
        }
        if let Some(error) = self.error {
            map.insert("error".to_owned(), json!(error));
        }
        if let Some(error_code) = self.error_code {
            map.insert("error_code".to_owned(), json!(error_code));
        }
        Value::Object(map)
    }
}

/// Report one `get_window` argument failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowIdError {
    /// The window id is missing, malformed or zero.
    Required,
}

impl std::fmt::Display for WindowIdError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(ERROR_WINDOW_ID_REQUIRED)
    }
}

impl std::error::Error for WindowIdError {}

impl From<WindowIdError> for String {
    fn from(error: WindowIdError) -> Self {
        error.to_string()
    }
}

/// Decode `get_window` arguments from a JSON object.
///
/// # Errors
///
/// Return [`WindowIdError::Required`] when the object does not decode.
pub fn from_arguments(arguments: &Map<String, Value>) -> std::result::Result<Args, WindowIdError> {
    crate::tools::decode_arguments(arguments).map_err(|_| WindowIdError::Required)
}

/// Check that a window id is non-zero.
///
/// # Errors
///
/// Return [`WindowIdError::Required`] when `window_id` is zero.
pub fn validate_window_id(window_id: u32) -> std::result::Result<(), WindowIdError> {
    if window_id == 0 {
        Err(WindowIdError::Required)
    } else {
        Ok(())
    }
}

/// Run `get_window` over the platform seam.
#[must_use]
pub fn run(apps: &impl ProcessAndWindows, args: &Args) -> Result {
    if let Err(error) = validate_window_id(args.window_id) {
        return Result::failure(error.to_string());
    }
    let pid_filter = match args.app.as_deref() {
        None => None,
        Some(app) => match resolve_pid(apps, args.pid, Some(app), false) {
            Ok(Some(pid)) => Some(pid),
            Ok(None) => return Result::failure(ERROR_NO_TARGET_APP),
            Err(error) => return Result::failure(error.to_string()),
        },
    };
    let raw = match apps.windows() {
        Ok(windows) => windows,
        Err(error) => return Result::failure(error.to_string()),
    };
    let matched = raw.into_iter().find(|window| {
        pid_filter.is_none_or(|pid| window.pid == pid)
            && window.window_id == args.window_id
            && window.bounds.width > crate::tools::MIN_WINDOW_SIDE_POINTS
            && window.bounds.height > crate::tools::MIN_WINDOW_SIDE_POINTS
    });
    let Some(window) = matched else {
        return Result::stale(args.window_id);
    };
    let Some(app) = apps
        .app_label(window.pid)
        .and_then(|label| label.preferred_name().map(str::to_owned))
    else {
        return Result::failure(ERROR_RESOLVE_APP_LITERAL);
    };
    let title = (!window.title.is_empty()).then_some(window.title);
    Result {
        ok: true,
        window: Some(WindowEntry {
            app,
            pid: window.pid,
            window_id: window.window_id,
            title,
        }),
        error: None,
        error_code: None,
    }
}

/// Return the `get_window` input schema without description prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "app": {"type": "string"},
            "pid": {"type": "integer"},
            "window_id": {"type": "integer"}
        },
        "required": ["window_id"],
        "type": "object"
    })
}

#[cfg(test)]
mod tests;

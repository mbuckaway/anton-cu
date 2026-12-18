// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `activate_window` arguments, schema and result envelope.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::platform::{Permissions, PlatformError, PlatformWindow, ProcessAndWindows};
use crate::result::PermissionRecovery;
use crate::tools::resolve::{ERROR_NO_TARGET_APP, resolve_pid, stale_window_message};

/// The refusal for undecodable arguments.
pub const ERROR_BAD_ARGS: &str = "bad args";

/// The delivery backend label for a successful foreground-targeted activation.
pub const USED_BACKEND_FOREGROUND_TARGETED: &str = "foreground_targeted";

/// The refusal for an unresolved target.
pub const ERROR_NO_TARGET: &str = ERROR_NO_TARGET_APP;

/// The stable code for a missing window.
pub const ERROR_CODE_STALE_WINDOW: &str = "stale_window";

/// The refusal when activation fails while the window still exists.
pub const ERROR_ACTIVATION_FAILED: &str = "window activation failed";

/// The decoded arguments of `activate_window`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Args {
    /// The app name or bundle id filter.
    pub app: Option<String>,
    /// The process id filter.
    pub pid: Option<i32>,
    /// The window id.
    pub window_id: Option<u32>,
}

/// The `activate_window` result envelope.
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
    /// The qualitative outcome, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<String>,
    /// Whether the activation was verified, when measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified: Option<bool>,
    /// Whether the frontmost app changed, when measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foreground_changed: Option<bool>,
    /// The failure text, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The stable failure code, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    /// The activated window id, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_id: Option<u32>,
    /// The permission recovery record, when a permission gate refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery: Option<PermissionRecovery>,
}

impl Result {
    /// Build a failure envelope without a stable code.
    #[must_use]
    pub fn failure(error: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: None,
            used_backend: None,
            effect: None,
            verified: None,
            foreground_changed: None,
            error: Some(error.into()),
            error_code: None,
            window_id: None,
            recovery: None,
        }
    }

    /// Build the stale-window failure for `window_id`.
    #[must_use]
    pub fn stale(window_id: u32) -> Self {
        Self {
            ok: false,
            message: None,
            used_backend: None,
            effect: None,
            verified: None,
            foreground_changed: None,
            error: Some(stale_window_message(window_id)),
            error_code: Some(ERROR_CODE_STALE_WINDOW.to_owned()),
            window_id: None,
            recovery: None,
        }
    }

    /// Build a permission failure carrying its recovery record.
    #[must_use]
    pub fn permission_failure(recovery: PermissionRecovery, message: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: None,
            used_backend: None,
            effect: None,
            verified: None,
            foreground_changed: None,
            error: Some(message.into()),
            error_code: None,
            window_id: None,
            recovery: Some(recovery),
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
        if let Some(effect) = self.effect {
            map.insert("effect".to_owned(), json!(effect));
        }
        if let Some(verified) = self.verified {
            map.insert("verified".to_owned(), json!(verified));
        }
        if let Some(foreground_changed) = self.foreground_changed {
            map.insert("foreground_changed".to_owned(), json!(foreground_changed));
        }
        if let Some(error) = self.error {
            map.insert("error".to_owned(), json!(error));
        }
        if let Some(error_code) = self.error_code {
            map.insert("error_code".to_owned(), json!(error_code));
        }
        if let Some(window_id) = self.window_id {
            map.insert("window_id".to_owned(), json!(window_id));
        }
        if let Some(recovery) = self.recovery {
            map.insert("recovery".to_owned(), json!(recovery));
        }
        Value::Object(map)
    }
}

/// Hold the pid-keyed window bindings shared by keyboard and activation paths.
#[derive(Debug, Default)]
pub struct WindowBindings {
    windows: HashMap<i32, PlatformWindow>,
}

impl WindowBindings {
    /// Bind `window` for its pid.
    pub fn bind(&mut self, window: PlatformWindow) {
        let pid = window.pid;
        self.windows.insert(pid, window);
    }

    /// Return the keyboard window bound for `pid`.
    #[must_use]
    pub fn keyboard(&self, pid: i32) -> Option<&PlatformWindow> {
        self.windows.get(&pid)
    }

    /// Return the activation window bound for `pid`.
    #[must_use]
    pub fn activation(&self, pid: i32) -> Option<&PlatformWindow> {
        self.windows.get(&pid)
    }
}

/// Hold the platform and state references for one activation.
pub struct RunContext<'a> {
    /// The process and window platform seam.
    pub apps: &'a dyn ProcessAndWindows,
    /// The permission probe.
    pub permissions: &'a dyn Permissions,
    /// The per-connection window bindings.
    pub bindings: &'a mut WindowBindings,
}

impl std::fmt::Debug for RunContext<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RunContext")
            .field("apps", &"<dyn ProcessAndWindows>")
            .field("permissions", &"<dyn Permissions>")
            .field("bindings", self.bindings)
            .finish()
    }
}

/// Report one `activate_window` decode failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgsError {
    /// The arguments did not decode.
    BadArgs,
}

impl std::fmt::Display for ArgsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(ERROR_BAD_ARGS)
    }
}

impl std::error::Error for ArgsError {}

impl From<ArgsError> for String {
    fn from(error: ArgsError) -> Self {
        error.to_string()
    }
}

/// Decode `activate_window` arguments from a JSON object.
///
/// # Errors
///
/// Return [`ArgsError::BadArgs`] when the object does not decode.
pub fn from_arguments(arguments: &Map<String, Value>) -> std::result::Result<Args, ArgsError> {
    crate::tools::decode_arguments(arguments).map_err(|_| ArgsError::BadArgs)
}

/// Run `activate_window` over the platform seam.
#[must_use]
pub fn run(context: RunContext<'_>, args: &Args) -> Result {
    let (pid, bound_window) = match target(&context, args) {
        Ok(target) => target,
        Err(result) => return *result,
    };
    if !context.permissions.status().accessibility {
        return Result::permission_failure(
            PermissionRecovery::accessibility(),
            PlatformError::Denied.to_string(),
        );
    }
    let before = context.apps.frontmost_pid();
    if context
        .apps
        .activate_application(pid, args.window_id)
        .is_err()
    {
        if let Some(window_id) = args.window_id {
            let windows = match context.apps.windows() {
                Ok(windows) => windows,
                Err(error) => return Result::failure(error.to_string()),
            };
            let still_present = windows
                .into_iter()
                .find(|window| window.window_id == window_id)
                .is_some_and(|window| window.pid == pid);
            if !still_present {
                return Result::stale(window_id);
            }
        }
        return Result::failure(ERROR_ACTIVATION_FAILED);
    }
    let after = context.apps.frontmost_pid();
    let changed = before != after;
    if let Some(window) = bound_window {
        context.bindings.bind(window);
    }
    Result {
        ok: true,
        message: None,
        used_backend: Some(USED_BACKEND_FOREGROUND_TARGETED.to_owned()),
        effect: None,
        verified: Some(true),
        foreground_changed: Some(changed),
        error: None,
        error_code: None,
        window_id: args.window_id,
        recovery: None,
    }
}

fn target(
    context: &RunContext<'_>,
    args: &Args,
) -> std::result::Result<(i32, Option<PlatformWindow>), Box<Result>> {
    if let Some(window_id) = args.window_id {
        if window_id == 0 {
            return Err(Box::new(Result::stale(0)));
        }
        let window = lookup_window(context, window_id)?;
        let resolved = resolve_pid(context.apps, args.pid, args.app.as_deref(), false)
            .map_err(|error| Box::new(Result::failure(error.to_string())))?;
        if resolved != Some(window.pid) {
            return Err(Box::new(Result::stale(window_id)));
        }
        return Ok((window.pid, Some(window)));
    }
    let pid = resolve_pid(context.apps, args.pid, args.app.as_deref(), true)
        .map_err(|error| Box::new(Result::failure(error.to_string())))?
        .ok_or_else(|| Box::new(Result::failure(ERROR_NO_TARGET)))?;
    Ok((pid, None))
}

fn lookup_window(
    context: &RunContext<'_>,
    window_id: u32,
) -> std::result::Result<PlatformWindow, Box<Result>> {
    context
        .apps
        .windows()
        .map_err(|error| Box::new(Result::failure(error.to_string())))?
        .into_iter()
        .find(|window| window.window_id == window_id)
        .ok_or_else(|| Box::new(Result::stale(window_id)))
}

/// Return the `activate_window` input schema without description prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "app": {"type": "string"},
            "pid": {"type": "integer"},
            "window_id": {"type": "integer"}
        },
        "type": "object"
    })
}

#[cfg(test)]
mod tests;

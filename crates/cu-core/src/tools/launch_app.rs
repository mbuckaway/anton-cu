// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `launch_app` arguments, schema and result envelope.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::clock::Clock;
use crate::platform::{PlatformError, PlatformWindow, ProcessAndWindows};
use crate::tools::resolve::{LAUNCH_WAIT_TIMEOUT, find_running_entry};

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

/// The primary-window readiness polling interval in milliseconds.
pub const POLL_INTERVAL_MS: u64 = 50;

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
    /// Whether the primary window became ready, when wait_for_window was true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_ready: Option<bool>,
    /// The primary window id, when readiness found one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_id: Option<u32>,
    /// Whether an already-running app was reused, when wait_for_window was true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reused_existing: Option<bool>,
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
            window_ready: None,
            window_id: None,
            reused_existing: None,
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
            window_ready: None,
            window_id: None,
            reused_existing: None,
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
        if let Some(window_ready) = self.window_ready {
            map.insert("window_ready".to_owned(), json!(window_ready));
        }
        if let Some(window_id) = self.window_id {
            map.insert("window_id".to_owned(), json!(window_id));
        }
        if let Some(reused_existing) = self.reused_existing {
            map.insert("reused_existing".to_owned(), json!(reused_existing));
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

/// Clamp the wait budget to the schema bounds `0..=10000` ms.
fn clamped_timeout_ms(timeout_ms: i64) -> u64 {
    u64::try_from(timeout_ms.clamp(TIMEOUT_MS_MIN, TIMEOUT_MS_MAX)).unwrap_or(0)
}

/// Resolve an installed/running app or launch it, reporting whether it was reused.
fn resolve_or_launch(
    apps: &impl ProcessAndWindows,
    app: &str,
) -> std::result::Result<Option<(i32, bool)>, PlatformError> {
    let entries = apps.list_apps(true)?;
    if let Some(entry) = find_running_entry(&entries, app) {
        return Ok(Some((entry.pid, true)));
    }
    Ok(apps
        .launch_app(app, LAUNCH_WAIT_TIMEOUT)?
        .map(|pid| (pid, false)))
}

fn primary_window_for(windows: &[PlatformWindow], pid: i32) -> Option<u32> {
    windows
        .iter()
        .find(|window| window.pid == pid && window.layer == 0)
        .map(|window| window.window_id)
}

fn wait_for_primary_window_with(
    pid: i32,
    timeout_ms: u64,
    poll_ms: u64,
    mut windows: impl FnMut() -> Vec<PlatformWindow>,
    mut now_ms: impl FnMut() -> u64,
    mut sleep: impl FnMut(u64),
) -> Option<u32> {
    if let Some(window_id) = primary_window_for(&windows(), pid) {
        return Some(window_id);
    }
    if timeout_ms == 0 {
        return None;
    }
    let poll = poll_ms.max(1);
    let deadline = now_ms().saturating_add(timeout_ms);
    loop {
        let current = now_ms();
        if current >= deadline {
            return None;
        }
        let wait = poll.min(deadline.saturating_sub(current));
        sleep(wait);
        if let Some(window_id) = primary_window_for(&windows(), pid) {
            return Some(window_id);
        }
    }
}

fn now_ms(clock: &dyn Clock) -> u64 {
    u64::try_from(clock.now().as_millis()).unwrap_or(u64::MAX)
}

fn wait_for_primary_window(
    apps: &impl ProcessAndWindows,
    clock: &dyn Clock,
    mut sleep: impl FnMut(Duration),
    pid: i32,
    timeout_ms: u64,
) -> Option<u32> {
    wait_for_primary_window_with(
        pid,
        timeout_ms,
        POLL_INTERVAL_MS,
        || apps.windows().unwrap_or_default(),
        || now_ms(clock),
        |millis| sleep(Duration::from_millis(millis)),
    )
}

/// Run `launch_app` over the platform seam without activating the app.
#[must_use]
pub fn run(
    apps: &impl ProcessAndWindows,
    clock: &dyn Clock,
    sleep: impl FnMut(Duration),
    args: &Args,
) -> Result {
    if args.app.is_empty() {
        return Result::failure(ERROR_REQUIRES_APP);
    }
    let before_frontmost = apps.frontmost_pid();
    let (pid, reused) = match resolve_or_launch(apps, &args.app) {
        Ok(Some(outcome)) => outcome,
        Ok(None) | Err(_) => return Result::failure(format!("{ERROR_LAUNCH_PREFIX}{}", args.app)),
    };
    let after_frontmost = apps.frontmost_pid();
    let mut result = Result::success(&args.app);
    result.foreground_changed = Some(before_frontmost != after_frontmost);
    if args.wait_for_window {
        let window_id =
            wait_for_primary_window(apps, clock, sleep, pid, clamped_timeout_ms(args.timeout_ms));
        result.window_ready = Some(window_id.is_some());
        result.window_id = window_id;
        result.reused_existing = Some(reused);
    }
    result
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

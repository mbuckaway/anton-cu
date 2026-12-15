// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `list_windows` arguments, schema and bespoke result envelope.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::platform::{
    AX_MESSAGING_TIMEOUT_SECONDS, PlatformError, PlatformWindow, ProcessAndWindows,
};
use crate::tools::resolve::resolve_pid;

/// The refusal for malformed `list_windows` arguments.
pub const ERROR_INVALID_ARGS: &str = "invalid window listing arguments";

/// The refusal for an app filter that trims to empty.
pub const ERROR_EMPTY_APP_FILTER: &str = "empty app filter";

/// The refusal for an unresolved app filter.
pub const ERROR_NO_TARGET_APP: &str = crate::tools::resolve::ERROR_NO_TARGET_APP;

/// The accessibility subrole accepted by the supplemental window list.
const AX_STANDARD_WINDOW_SUBROLE: &str = "AXStandardWindow";

/// The area tie epsilon used by the stable window sort.
const AREA_TIE_EPSILON: f64 = 0.5;

/// Name one window by its owning process and window id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowKey {
    /// The owning process id.
    pub pid: i32,
    /// The window-server id.
    pub window_id: u32,
}

/// One targetable window entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowEntry {
    /// The owning application name.
    pub app: String,
    /// The owning process id.
    pub pid: i32,
    /// The window id.
    pub window_id: u32,
    /// The window title, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// The decoded arguments of `list_windows`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Args {
    /// The app name or bundle id filter.
    pub app: Option<String>,
    /// The process id filter.
    pub pid: Option<i32>,
}

/// The bespoke `list_windows` result envelope.
///
/// `error` is always present: `null` on success and a string on failure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Result {
    /// Whether the call succeeded.
    pub ok: bool,
    /// The listed windows.
    pub windows: Vec<WindowEntry>,
    /// The failure text, or `null` on success.
    #[serde(default)]
    pub error: Option<String>,
}

impl Result {
    /// Build the success envelope.
    #[must_use]
    pub fn success(windows: Vec<WindowEntry>) -> Self {
        Self {
            ok: true,
            windows,
            error: None,
        }
    }

    /// Build the failure envelope with an empty window list.
    #[must_use]
    pub fn failure(error: impl Into<String>) -> Self {
        Self {
            ok: false,
            windows: Vec::new(),
            error: Some(error.into()),
        }
    }

    /// Convert the envelope to its JSON wire value, keeping `error: null`.
    #[must_use]
    pub fn into_value(self) -> Value {
        match self.error {
            Some(error) => json!({
                "ok": self.ok,
                "windows": self.windows,
                "error": error,
            }),
            None => json!({
                "ok": self.ok,
                "windows": self.windows,
                "error": null,
            }),
        }
    }
}

/// Report one `list_windows` decode or run failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListWindowsError {
    /// The arguments did not decode.
    InvalidArguments,
    /// The app filter trims to empty.
    EmptyAppFilter,
    /// The app filter resolved to no running app.
    NoTargetApp,
    /// The platform call failed.
    Platform(PlatformError),
}

impl ListWindowsError {
    /// Return the exact pinned failure text.
    #[must_use]
    pub fn message(self) -> String {
        match self {
            Self::InvalidArguments => ERROR_INVALID_ARGS.to_owned(),
            Self::EmptyAppFilter => ERROR_EMPTY_APP_FILTER.to_owned(),
            Self::NoTargetApp => ERROR_NO_TARGET_APP.to_owned(),
            Self::Platform(error) => error.to_string(),
        }
    }
}

impl std::fmt::Display for ListWindowsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidArguments => formatter.write_str(ERROR_INVALID_ARGS),
            Self::EmptyAppFilter => formatter.write_str(ERROR_EMPTY_APP_FILTER),
            Self::NoTargetApp => formatter.write_str(ERROR_NO_TARGET_APP),
            Self::Platform(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for ListWindowsError {}

impl From<ListWindowsError> for String {
    fn from(error: ListWindowsError) -> Self {
        error.to_string()
    }
}

impl From<PlatformError> for ListWindowsError {
    fn from(error: PlatformError) -> Self {
        Self::Platform(error)
    }
}

/// Decode `list_windows` arguments from a JSON object.
///
/// The source decodes the full observation argument set and reads only `app`
/// and `pid`; invalid typed fields therefore fail with the one pinned error.
///
/// # Errors
///
/// Return [`ListWindowsError::InvalidArguments`] when the JSON object does not
/// decode.
pub fn from_arguments(
    arguments: &Map<String, Value>,
) -> std::result::Result<Args, ListWindowsError> {
    let full: crate::tools::get_app_state::Args = crate::tools::decode_arguments(arguments)
        .map_err(|_| ListWindowsError::InvalidArguments)?;
    Ok(Args {
        app: full.app,
        pid: full.pid,
    })
}

/// Run `list_windows` over the platform seam.
#[must_use]
pub fn run(apps: &impl ProcessAndWindows, args: &Args) -> Result {
    let scope = match listing_scope(apps, args) {
        Ok(scope) => scope,
        Err(error) => return Result::failure(error.to_string()),
    };
    let raw = match apps.windows() {
        Ok(windows) => windows,
        Err(error) => return Result::failure(error.to_string()),
    };
    let mut candidates: Vec<PlatformWindow> = raw
        .into_iter()
        .filter(|window| scope.is_none_or(|pid| window.pid == pid))
        .filter(|window| window.layer == crate::tools::MAIN_WINDOW_LAYER)
        .filter(|window| {
            window.bounds.width > crate::tools::MIN_WINDOW_SIDE_POINTS
                && window.bounds.height > crate::tools::MIN_WINDOW_SIDE_POINTS
        })
        .collect();
    candidates.sort_by(compare_windows);
    let mut entries = map_entries(apps, candidates);
    if let Some(pid) = args.pid {
        match supplement_entries(apps, pid, &entries) {
            Ok(extra) => entries.extend(extra),
            Err(error) => return Result::failure(error.to_string()),
        }
    }
    Result::success(entries)
}

fn listing_scope(
    apps: &impl ProcessAndWindows,
    args: &Args,
) -> std::result::Result<Option<i32>, ListWindowsError> {
    if let Some(pid) = args.pid {
        return Ok(Some(pid));
    }
    let Some(app) = args.app.as_deref() else {
        return Ok(None);
    };
    let trimmed = app.trim();
    if trimmed.is_empty() {
        return Err(ListWindowsError::EmptyAppFilter);
    }
    match resolve_pid(apps, None, Some(trimmed), true) {
        Ok(Some(pid)) => Ok(Some(pid)),
        Ok(None) => Err(ListWindowsError::NoTargetApp),
        Err(error) => Err(ListWindowsError::Platform(error)),
    }
}

fn compare_windows(left: &PlatformWindow, right: &PlatformWindow) -> Ordering {
    let left_area = left.bounds.width * left.bounds.height;
    let right_area = right.bounds.width * right.bounds.height;
    if (left_area - right_area).abs() <= AREA_TIE_EPSILON {
        let left_name = left.title.trim();
        let right_name = right.title.trim();
        match (left_name.is_empty(), right_name.is_empty()) {
            (true, false) => return Ordering::Less,
            (false, true) => return Ordering::Greater,
            _ => return left_name.cmp(right_name),
        }
    }
    if left_area > right_area {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

fn map_entries(apps: &impl ProcessAndWindows, windows: Vec<PlatformWindow>) -> Vec<WindowEntry> {
    let mut entries = Vec::new();
    for window in windows {
        let Some(app) = app_name(apps, window.pid) else {
            continue;
        };
        let title = (!window.title.is_empty()).then_some(window.title);
        entries.push(WindowEntry {
            app,
            pid: window.pid,
            window_id: window.window_id,
            title,
        });
    }
    entries
}

fn app_name(apps: &impl ProcessAndWindows, pid: i32) -> Option<String> {
    apps.app_label(pid)
        .and_then(|label| label.preferred_name().map(str::to_owned))
}

fn supplement_entries(
    apps: &impl ProcessAndWindows,
    pid: i32,
    entries: &[WindowEntry],
) -> std::result::Result<Vec<WindowEntry>, ListWindowsError> {
    let supplemental = apps
        .supplemental_windows(pid, AX_MESSAGING_TIMEOUT_SECONDS)
        .map_err(ListWindowsError::Platform)?;
    let Some(app) = app_name(apps, pid) else {
        return Ok(Vec::new());
    };
    let mut extra = Vec::new();
    for window in supplemental {
        let valid = window.subrole == AX_STANDARD_WINDOW_SUBROLE
            && window.window_id != 0
            && !window.title.is_empty()
            && window.bounds.width > crate::tools::MIN_WINDOW_SIDE_POINTS
            && window.bounds.height > crate::tools::MIN_WINDOW_SIDE_POINTS
            && !entries
                .iter()
                .any(|entry| entry.window_id == window.window_id)
            && !extra
                .iter()
                .any(|entry: &WindowEntry| entry.window_id == window.window_id);
        if valid {
            extra.push(WindowEntry {
                app: app.clone(),
                pid,
                window_id: window.window_id,
                title: Some(window.title),
            });
        }
    }
    Ok(extra)
}

/// Return the `list_windows` input schema without description prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "app": {"type": "string"},
            "pid": {"type": "integer"}
        },
        "type": "object"
    })
}

#[cfg(test)]
mod tests;

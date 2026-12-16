// SPDX-License-Identifier: LicenseRef-Proprietary

//! Shared app-to-pid resolution and stale-window helpers.

use std::time::Duration;

use crate::platform::{AppEntry, PlatformError, ProcessAndWindows};

/// The bounded wait for a launched app to report its pid.
pub const LAUNCH_WAIT_TIMEOUT: Duration = Duration::from_secs(2);

/// The refusal when an app selector resolves to no running app.
pub const ERROR_NO_TARGET_APP: &str = "no target app";

/// Find the running app matching `app` by exact bundle id first, then name.
pub(crate) fn find_running_entry<'a>(entries: &'a [AppEntry], app: &str) -> Option<&'a AppEntry> {
    entries
        .iter()
        .find(|entry| entry.pid > 0 && entry.bundle_id == app)
        .or_else(|| {
            entries
                .iter()
                .find(|entry| entry.pid > 0 && entry.name == app)
        })
}

/// Resolve an optional explicit pid or app selector to a process id.
///
/// An explicit pid wins. Otherwise the running apps are matched by exact
/// bundle id first and by localized name second. When `allow_launch` is true
/// and nothing matches, the platform may launch the app and wait up to two
/// seconds for its pid.
///
/// # Errors
///
/// Return [`PlatformError`] when the platform cannot list apps or launch the
/// requested app.
pub fn resolve_pid<P>(
    apps: &P,
    pid: Option<i32>,
    app: Option<&str>,
    allow_launch: bool,
) -> Result<Option<i32>, PlatformError>
where
    P: ProcessAndWindows + ?Sized,
{
    if let Some(pid) = pid {
        return Ok(Some(pid));
    }
    let Some(app) = app else {
        return Ok(apps.frontmost_pid());
    };
    if app.is_empty() {
        return Ok(apps.frontmost_pid());
    }
    let entries = apps.list_apps(true)?;
    if let Some(entry) = find_running_entry(&entries, app) {
        return Ok(Some(entry.pid));
    }
    if !allow_launch {
        return Ok(None);
    }
    apps.launch_app(app, LAUNCH_WAIT_TIMEOUT)
}

/// Build the exact stale-window failure text for `window_id`.
#[must_use]
pub fn stale_window_message(window_id: u32) -> String {
    format!("window_id {window_id} is no longer available for this app — call list_windows again")
}

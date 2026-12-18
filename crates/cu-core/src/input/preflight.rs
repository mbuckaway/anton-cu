// SPDX-License-Identifier: LicenseRef-Proprietary

//! The shared input preflight (RE4 RT36).
//!
//! Every input tool uses the same decode collapse, AX permission gate and
//! explicit-action window preparation. A preflight failure is returned to the
//! caller verbatim.

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::error::{PermissionRecovery, ToolFailure};
use crate::platform::{Permissions, ProcessAndWindows};
use crate::tools::resolve::{ERROR_NO_TARGET_APP, resolve_pid};

/// Decode the typed arguments of an input tool.
///
/// Any decode failure collapses to `{ok:false,error:"bad args"}` with no
/// decoder text.
///
/// # Errors
///
/// Return [`ToolFailure::BadArgs`] when `arguments` does not decode as `T`.
pub fn decode_args<T: DeserializeOwned>(arguments: &Map<String, Value>) -> Result<T, ToolFailure> {
    crate::tools::decode_arguments(arguments).map_err(|_| ToolFailure::BadArgs)
}

/// Hold the platform seams used by the AX permission gate.
pub struct GateContext<'a> {
    /// The running-app and window provider.
    pub apps: &'a dyn ProcessAndWindows,
    /// The permission probe.
    pub permissions: &'a dyn Permissions,
}

/// Validate the explicit-action window and anchor state.
///
/// This trait sits at the platform boundary so unit tests can mock each
/// lookup.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait ActionWindowState {
    /// Return true when `window_id` names a live window of `pid`.
    fn window_exists(&self, pid: i32, window_id: u32) -> bool;

    /// Return true when `screenshot_id` matches the current anchor.
    fn screenshot_current(&self, pid: i32, window_id: Option<u32>, screenshot_id: &str) -> bool;

    /// Return true when a cached snapshot is available for the target.
    fn snapshot_available(&self, pid: i32, window_id: Option<u32>) -> bool;

    /// Return true when cached geometry is available for the target.
    fn geometry_available(&self, pid: i32, window_id: Option<u32>) -> bool;
}

/// Hold the decoded input selectors and explicit-action window request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreflightRequest<'a> {
    /// The explicit process id filter.
    pub pid: Option<i32>,
    /// The app name or bundle id filter.
    pub app: Option<&'a str>,
    /// The explicit window id.
    pub window_id: Option<u32>,
    /// The screenshot id anchor.
    pub screenshot_id: Option<&'a str>,
    /// Whether a snapshot must be available.
    pub needs_snapshot: bool,
    /// Whether cached geometry must be available.
    pub needs_geometry: bool,
}

/// Resolve the target pid and require the Accessibility permission.
///
/// # Errors
///
/// Return [`ToolFailure::Permission`] with [`PermissionRecovery::accessibility`]
/// when Accessibility is missing, or a preflight failure when the target does
/// not resolve or the platform listing fails.
pub fn gate_ax(
    pid: Option<i32>,
    app: Option<&str>,
    context: &GateContext<'_>,
) -> Result<i32, ToolFailure> {
    let resolved = resolve_pid(context.apps, pid, app, false)
        .map_err(|error| ToolFailure::preflight(error.to_string()))?;
    let Some(resolved) = resolved else {
        return Err(ToolFailure::preflight(ERROR_NO_TARGET_APP));
    };
    if !context.permissions.status().accessibility {
        return Err(ToolFailure::Permission(PermissionRecovery::accessibility()));
    }
    Ok(resolved)
}

/// Check the explicit-action window and its snapshot, geometry and anchor.
///
/// Return `None` when every required check passes, or the first failure.
#[must_use]
pub fn prepare_explicit_action_window(
    pid: i32,
    request: &PreflightRequest<'_>,
    state: &(impl ActionWindowState + ?Sized),
) -> Option<ToolFailure> {
    if let Some(window_id) = request.window_id {
        if !state.window_exists(pid, window_id) {
            return Some(ToolFailure::preflight(format!(
                "window_id {window_id} is no longer available for pid {pid}"
            )));
        }
    }
    if let Some(screenshot_id) = request.screenshot_id {
        if !state.screenshot_current(pid, request.window_id, screenshot_id) {
            return Some(ToolFailure::preflight(format!(
                "screenshot_id {screenshot_id} is stale; call get_app_state again"
            )));
        }
    }
    if request.needs_snapshot && !state.snapshot_available(pid, request.window_id) {
        return Some(ToolFailure::preflight(format!(
            "no snapshot is available for pid {pid}; call get_app_state first"
        )));
    }
    if request.needs_geometry && !state.geometry_available(pid, request.window_id) {
        return Some(ToolFailure::preflight(format!(
            "no cached geometry is available for pid {pid}; call get_app_state first"
        )));
    }
    None
}

/// Run the shared input preflight and return the resolved target pid.
///
/// The gates run in order: decode (by the caller before this function),
/// AX permission gate, then explicit-action window preparation. Any failure is
/// returned verbatim.
///
/// # Errors
///
/// Return the gate failure or the explicit-action window failure unchanged.
pub fn preflight(
    request: &PreflightRequest<'_>,
    gate: &GateContext<'_>,
    state: &(impl ActionWindowState + ?Sized),
) -> Result<i32, ToolFailure> {
    let pid = gate_ax(request.pid, request.app, gate)?;
    if let Some(failure) = prepare_explicit_action_window(pid, request, state) {
        return Err(failure);
    }
    Ok(pid)
}

#[cfg(test)]
mod tests;

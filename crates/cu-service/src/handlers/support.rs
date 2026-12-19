// SPDX-License-Identifier: LicenseRef-Proprietary

//! Shared handler support: preflight, the persistent input state, the clock
//! deadline and the result encoder.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use cu_core::clock::Clock;
use cu_core::error::ToolFailure;
use cu_core::input::burst::BurstContextCache;
use cu_core::input::pending_writes::{
    AssessRequest, LaunchDate, Operation, PendingEditorWrites, Scope,
};
use cu_core::input::preflight::{self, ActionWindowState, GateContext, PreflightRequest};
use cu_core::observation::binding::{BindingContext, BindingFields, validate_binding};
use cu_core::observation::snapshot::store::ObservedSnapshotStore;
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;
use serde::Serialize;
use serde_json::Value;

use super::{EngineState, HandlerPlatform};

/// The default request deadline added to the injected clock.
pub const DEFAULT_INPUT_DEADLINE: Duration = Duration::from_secs(30);

/// The exact internal encode-failure text.
pub const ERROR_ENCODE_RESULT: &str = "result could not be encoded";

/// The exact refusal when the pending-write launch date is unknown.
pub const ERROR_PENDING_SCOPE_UNAVAILABLE: &str =
    "pending editor write tracking is unavailable: launch date is unknown";

/// Hold the shared pending-write table and burst cache for the daemon.
#[derive(Clone, Default)]
pub struct SharedInputState {
    pending: Arc<Mutex<PendingEditorWrites>>,
    burst: BurstContextCache,
    click_release: Arc<Mutex<Option<i32>>>,
    dropped_element: Arc<Mutex<Option<i32>>>,
}

impl SharedInputState {
    /// Create an empty shared input state.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Lock the pending-write table.
    ///
    /// # Panics
    ///
    /// Panic when a panic poisoned the lock; a poisoned lock is a bug.
    #[expect(clippy::expect_used, reason = "a poisoned lock is a bug")]
    pub fn pending(&self) -> MutexGuard<'_, PendingEditorWrites> {
        self.pending.lock().expect("a poisoned lock is a bug")
    }

    /// Record the release of the public-click lease for `pid`.
    ///
    /// # Panics
    ///
    /// Panic when a panic poisoned the lock; a poisoned lock is a bug.
    #[expect(clippy::expect_used, reason = "a poisoned lock is a bug")]
    pub fn release_public_click(&self, pid: i32) {
        *self.click_release.lock().expect("a poisoned lock is a bug") = Some(pid);
    }

    /// Return the last released public-click pid, when present.
    ///
    /// # Panics
    ///
    /// Panic when a panic poisoned the lock; a poisoned lock is a bug.
    #[cfg(test)]
    #[must_use]
    #[expect(clippy::expect_used, reason = "a poisoned lock is a bug")]
    pub fn last_click_release(&self) -> Option<i32> {
        *self.click_release.lock().expect("a poisoned lock is a bug")
    }

    /// Record the drop of the cached AX element for `pid`.
    ///
    /// # Panics
    ///
    /// Panic when a panic poisoned the lock; a poisoned lock is a bug.
    #[expect(clippy::expect_used, reason = "a poisoned lock is a bug")]
    pub fn drop_cached_ax_element(&self, pid: i32) {
        *self
            .dropped_element
            .lock()
            .expect("a poisoned lock is a bug") = Some(pid);
    }

    /// Return the last pid whose cached AX element was dropped, when present.
    ///
    /// # Panics
    ///
    /// Panic when a panic poisoned the lock; a poisoned lock is a bug.
    #[cfg(test)]
    #[must_use]
    #[expect(clippy::expect_used, reason = "a poisoned lock is a bug")]
    pub fn last_dropped_element(&self) -> Option<i32> {
        *self
            .dropped_element
            .lock()
            .expect("a poisoned lock is a bug")
    }
}

impl std::fmt::Debug for SharedInputState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SharedInputState")
            .field("pending", &self.pending())
            .field("burst", &self.burst)
            .finish_non_exhaustive()
    }
}

impl SharedInputState {
    /// Return the shared burst-context cache.
    #[must_use]
    pub fn burst_cache(&self) -> BurstContextCache {
        self.burst.clone()
    }

    /// Return true when a pending write applies to `pid` and `window_id`.
    #[must_use]
    pub fn has_pending(&self, pid: i32, window_id: Option<u32>) -> bool {
        let window = window_id.map(|id| id.to_string());
        self.pending().has_pending(pid, window.as_deref())
    }
}

fn pending_scope(
    platform: &impl HandlerPlatform,
    pid: i32,
    window_id: Option<u32>,
) -> Option<Scope> {
    platform.launch_date_bits(pid).map(|bits| Scope {
        pid,
        launch_date: LaunchDate::from_bits(bits),
        window: window_id.map(|id| id.to_string()),
    })
}

/// Assess one editor write against the shared pending-write ladder.
///
/// # Errors
///
/// Return a typed refusal when the pending-write decision blocks the write.
pub(super) fn assess_pending(
    platform: &impl HandlerPlatform,
    state: &EngineState,
    pid: i32,
    window_id: Option<u32>,
    operation: &Operation,
) -> Result<(), ToolFailure> {
    let scope = pending_scope(platform, pid, window_id);
    let request = AssessRequest {
        pid,
        scope: scope.as_ref(),
        operation,
        requested_target: None,
    };
    let decision = state.input.pending().assess(&request, |_| false);
    match decision.blocked_id() {
        Some(id) => Err(ToolFailure::preflight(format!(
            "pending editor write {id} blocks this write; observe the field with get_app_state before retrying"
        ))),
        None => Ok(()),
    }
}

/// Record one delivered but unverified editor write in the shared table.
///
/// # Errors
///
/// Return a typed refusal when the app launch date is unknown.
pub(super) fn record_pending(
    platform: &impl HandlerPlatform,
    state: &EngineState,
    pid: i32,
    window_id: Option<u32>,
    operation: Operation,
) -> Result<(), ToolFailure> {
    let Some(scope) = pending_scope(platform, pid, window_id) else {
        return Err(ToolFailure::preflight(ERROR_PENDING_SCOPE_UNAVAILABLE));
    };
    state.input.pending().record_unverified(scope, operation);
    Ok(())
}

/// Return true when the result reports an editor write that may have landed.
#[must_use]
pub(super) fn should_record_pending(result: &OkResult) -> bool {
    result.verified != Some(true)
        && (result.effect.is_some() || result.editor_write_diagnosis.is_some())
}

/// The production action-window state over snapshots and the window list.
pub(super) struct HandlerActionState<'a, P: HandlerPlatform + ?Sized> {
    /// The platform window provider.
    pub platform: &'a P,
    /// The observed snapshot store.
    pub snapshots: &'a ObservedSnapshotStore,
}

impl<P: HandlerPlatform + ?Sized> ActionWindowState for HandlerActionState<'_, P> {
    fn window_exists(&self, pid: i32, window_id: u32) -> Result<bool, ToolFailure> {
        let windows = self
            .platform
            .windows()
            .map_err(|error| ToolFailure::preflight(error.to_string()))?;
        Ok(windows
            .iter()
            .any(|window| window.window_id == window_id && window.pid == pid))
    }

    fn screenshot_current(
        &self,
        pid: i32,
        window_id: Option<u32>,
        screenshot_id: &str,
    ) -> Result<bool, ToolFailure> {
        let Some(entry) = self.snapshots.entry_ref(pid) else {
            return Ok(false);
        };
        let window_matches = window_id.is_none_or(|id| {
            entry.snapshot.primary_window_id.is_none()
                || entry.snapshot.primary_window_id == Some(id)
        });
        let anchor_matches =
            entry.id.as_deref() == Some(screenshot_id) || screenshot_id == "screenshot";
        Ok(window_matches && anchor_matches)
    }

    fn snapshot_available(&self, pid: i32, window_id: Option<u32>) -> Result<bool, ToolFailure> {
        let Some(entry) = self.snapshots.entry_ref(pid) else {
            return Ok(false);
        };
        Ok(window_id.is_none_or(|id| {
            entry.snapshot.primary_window_id.is_none()
                || entry.snapshot.primary_window_id == Some(id)
        }))
    }

    fn geometry_available(&self, pid: i32, window_id: Option<u32>) -> Result<bool, ToolFailure> {
        let windows = self
            .platform
            .windows()
            .map_err(|error| ToolFailure::preflight(error.to_string()))?;
        Ok(windows
            .iter()
            .any(|window| window.pid == pid && window_id.is_none_or(|id| window.window_id == id)))
    }
}

/// Hold the per-request preflight selectors.
pub(super) struct PreflightInputs<'a> {
    /// The explicit process id filter.
    pub pid: Option<i32>,
    /// The app name or bundle id filter.
    pub app: Option<&'a str>,
    /// The explicit window id.
    pub window_id: Option<u32>,
    /// The screenshot id anchor.
    pub screenshot_id: Option<&'a str>,
    /// The snapshot id binding, when supplied.
    pub snapshot_id: Option<&'a str>,
    /// The element index binding, when supplied.
    pub index: Option<i64>,
    /// Whether cached geometry is required.
    pub needs_geometry: bool,
}

/// Run the shared input preflight against real window and snapshot state.
///
/// # Errors
///
/// Return the permission gate, the binding refusal or the explicit-action
/// window failure verbatim.
pub(super) fn run_preflight<P: HandlerPlatform>(
    platform: &P,
    state: &EngineState,
    inputs: &PreflightInputs<'_>,
) -> Result<i32, ToolFailure> {
    let Some(permissions) = platform.permissions() else {
        return Err(ToolFailure::preflight(
            PlatformError::Unavailable.to_string(),
        ));
    };
    let gate = GateContext {
        apps: platform,
        permissions,
    };
    let pid = preflight::gate_ax(inputs.pid, inputs.app, &gate)?;
    check_binding(platform, state, inputs, pid)?;
    let request = PreflightRequest {
        pid: inputs.pid,
        app: inputs.app,
        window_id: inputs.window_id,
        screenshot_id: inputs.screenshot_id,
        needs_snapshot: inputs.snapshot_id.is_some(),
        needs_geometry: inputs.needs_geometry,
    };
    let action_state = HandlerActionState {
        platform,
        snapshots: &state.snapshots,
    };
    if let Some(failure) = preflight::prepare_explicit_action_window(pid, &request, &action_state) {
        return Err(failure);
    }
    Ok(pid)
}

fn check_binding<P: HandlerPlatform>(
    platform: &P,
    state: &EngineState,
    inputs: &PreflightInputs<'_>,
    pid: i32,
) -> Result<(), ToolFailure> {
    let fields = BindingFields {
        pid,
        app: inputs.app,
        snapshot_id: inputs.snapshot_id,
        index: inputs.index,
        screenshot_id: inputs.screenshot_id,
        window_id: inputs.window_id,
    };
    if !fields.is_bound() {
        return Ok(());
    }
    let Some(clock) = platform.clock() else {
        return Err(ToolFailure::preflight(
            PlatformError::Unavailable.to_string(),
        ));
    };
    let context = BindingContext {
        store: &state.snapshots,
        lease: state.snapshots.page_lease(),
        now: clock.now().as_secs_f64(),
    };
    validate_binding(&context, &fields)
        .map_err(|error| ToolFailure::preflight(error.to_string()))?;
    Ok(())
}

/// Hold the injected clock and its derived request deadline.
pub(super) struct InputClock<'a> {
    /// The platform monotonic clock.
    pub clock: &'a dyn Clock,
    /// The absolute request deadline.
    pub deadline: Duration,
}

/// Build the input clock and deadline from the platform clock.
///
/// # Errors
///
/// Return a typed unavailable failure when the platform has no clock.
pub(super) fn input_clock<P: HandlerPlatform>(platform: &P) -> Result<InputClock<'_>, ToolFailure> {
    let Some(clock) = platform.clock() else {
        return Err(ToolFailure::preflight(
            PlatformError::Unavailable.to_string(),
        ));
    };
    let deadline = clock.now().saturating_add(DEFAULT_INPUT_DEADLINE);
    Ok(InputClock { clock, deadline })
}

/// Build the shared unavailable-result failure.
#[must_use]
pub(super) fn unavailable_result() -> OkResult {
    ToolFailure::preflight(PlatformError::Unavailable.to_string()).into_result()
}

fn internal_error_value() -> Value {
    serde_json::json!({"ok": false, "error": ERROR_ENCODE_RESULT})
}

/// Encode any serializable value, or return the typed internal-error value.
#[must_use]
pub(super) fn serialize_or_failure<T: Serialize>(value: &T) -> Value {
    match serde_json::to_value(value) {
        Ok(value) => value,
        Err(_) => internal_error_value(),
    }
}

/// Encode one `OkResult`, or return the typed internal-error value.
#[must_use]
pub(super) fn encode_result(result: OkResult) -> Value {
    serialize_or_failure(&result)
}

/// Encode the original scroll body, or return the typed internal-error result.
///
/// # Errors
///
/// Return the internal-error [`OkResult`] when the body cannot be serialized.
pub(super) fn encode_body<T: Serialize>(value: &T) -> Result<String, Box<OkResult>> {
    serde_json::to_string(value)
        .map_err(|_| Box::new(ToolFailure::preflight(ERROR_ENCODE_RESULT).into_result()))
}

#[cfg(test)]
mod tests;

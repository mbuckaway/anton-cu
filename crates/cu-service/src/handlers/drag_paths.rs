// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `drag_paths` handler at the engine edge (RE4 RT45).

use std::time::Duration;

use cu_core::error::ToolFailure;
use cu_core::input::burst::{BurstContextPolicy, TTL_ENV};
use cu_core::input::drag_paths::{
    AnchorCheck, BurstPolicyCheck, CursorSample, DragPathsControl, DragPathsHost, DragPathsRequest,
    Result as DragPathsResult, drag_paths,
};
use cu_core::input::pending_writes::Operation;
use cu_core::input::preflight;
use cu_core::platform::{PlatformError, WindowBounds};
use cu_core::tools::drag_paths::{Args, Path};
use serde_json::{Map, Value};

use super::support::{
    PreflightInputs, assess_pending, input_clock, run_preflight, serialize_or_failure,
};
use super::{EngineState, HandlerPlatform};

/// Decode the arguments, run the shared preflight and the `drag_paths` batch,
/// then encode the bespoke result envelope.
#[must_use]
pub fn handle<P: HandlerPlatform>(
    platform: &P,
    arguments: &Map<String, Value>,
    state: &mut EngineState,
) -> Value {
    let args = match preflight::decode_args::<Args>(arguments) {
        Ok(args) => args,
        Err(failure) => return serialize_or_failure(&failure_result(failure, 0)),
    };
    let total = args.paths.len();
    let pid = match run_preflight(
        platform,
        state,
        &PreflightInputs {
            pid: args.pid,
            app: args.app.as_deref(),
            window_id: args.window_id,
            screenshot_id: args.screenshot_id.as_deref(),
            snapshot_id: None,
            index: None,
            needs_geometry: false,
            needs_snapshot: false,
        },
    ) {
        Ok(pid) => pid,
        Err(failure) => return serialize_or_failure(&failure_result(failure, total)),
    };
    let Some(host) = platform.drag_paths_host() else {
        return serialize_or_failure(&DragPathsResult::failure(
            PlatformError::Unavailable.to_string(),
            total,
            0,
            None,
        ));
    };
    let clock = match input_clock(platform) {
        Ok(clock) => clock,
        Err(failure) => return serialize_or_failure(&failure_result(failure, total)),
    };
    let window_id = args.window_id;
    if let Err(failure) = assess_pending(platform, state, pid, window_id, &Operation::Other) {
        return serialize_or_failure(&failure_result(failure, total));
    }
    let request = DragPathsRequest::from_args(pid, args);
    let pending_host = PendingAwareHost { inner: host, state };
    let policy =
        BurstContextPolicy::from_env_value(pending_host.inner.env_value(TTL_ENV).as_deref());
    let burst = BurstPolicyCheck::with_shared_cache(
        &pending_host,
        clock.clock,
        policy,
        pending_host.state.input.burst_cache(),
    );
    let cancel = cu_core::input::Cancellation::new();
    let control = DragPathsControl {
        cancel: &cancel,
        clock: clock.clock,
        deadline: Some(clock.deadline),
    };
    serialize_or_failure(&drag_paths(&request, &pending_host, &burst, &control))
}

fn failure_result(failure: ToolFailure, total: usize) -> DragPathsResult {
    DragPathsResult::failure(failure.to_string(), total, 0, None)
}

/// A host adapter that supplies the shared pending-write guard result.
struct PendingAwareHost<'a> {
    inner: &'a dyn DragPathsHost,
    state: &'a EngineState,
}

impl DragPathsHost for PendingAwareHost<'_> {
    fn env_value(&self, key: &str) -> Option<String> {
        self.inner.env_value(key)
    }

    fn permissions_granted(&self) -> bool {
        self.inner.permissions_granted()
    }

    fn anchor_check(
        &self,
        pid: i32,
        window_id: Option<u32>,
        screenshot_id: Option<String>,
    ) -> AnchorCheck {
        self.inner.anchor_check(pid, window_id, screenshot_id)
    }

    fn clear_anchor(&self, pid: i32, window_id: Option<u32>) -> Result<(), PlatformError> {
        self.inner.clear_anchor(pid, window_id)
    }

    fn has_pending_editor_write(&self, pid: i32, window_id: Option<u32>) -> Option<bool> {
        Some(self.state.input.has_pending(pid, window_id))
    }

    fn window_frame(&self, pid: i32, window_id: Option<u32>) -> Option<WindowBounds> {
        self.inner.window_frame(pid, window_id)
    }

    fn cursor_sample(&self) -> Option<CursorSample> {
        self.inner.cursor_sample()
    }

    fn sleep(&self, duration: Duration) {
        self.inner.sleep(duration);
    }

    fn begin_activation(&self, pid: i32) -> bool {
        self.inner.begin_activation(pid)
    }

    fn end_activation(&self, pid: i32, activated: bool) {
        self.inner.end_activation(pid, activated);
    }

    fn deliver_stroke(&self, pid: i32, path: &Path) -> Result<(), PlatformError> {
        self.inner.deliver_stroke(pid, path)
    }
}

#[cfg(test)]
mod tests;

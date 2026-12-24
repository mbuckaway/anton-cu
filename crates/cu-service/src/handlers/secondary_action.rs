// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `perform_secondary_action` handler at the engine edge (RE4 RT42).

use std::time::Duration;

use cu_core::input::Cancellation;
use cu_core::input::pending_writes::Operation;
use cu_core::input::preflight;
use cu_core::input::secondary_action::{
    ElementHandle, SecondaryActionControl, SecondaryActionHost, SecondaryActionRequest,
    TargetLookup, perform_secondary_action,
};
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;
use cu_core::tools::secondary_action as secondary_action_tool;
use serde_json::{Map, Value};

use super::support::{
    PreflightInputs, assess_pending, encode_result, input_clock, run_preflight, unavailable_result,
};
use super::{EngineState, HandlerPlatform};

/// Decode the arguments, run the shared preflight and the secondary-action
/// match, guards, recovery arm and menu verification, then encode the
/// `OkResult` envelope.
#[must_use]
pub fn handle<P: HandlerPlatform>(
    platform: &P,
    arguments: &Map<String, Value>,
    state: &mut EngineState,
) -> Value {
    let args = match preflight::decode_args::<secondary_action_tool::Args>(arguments) {
        Ok(args) => args,
        Err(failure) => return encode_result(failure.into_result()),
    };
    let pid = match run_preflight(
        platform,
        state,
        &PreflightInputs {
            pid: args.pid,
            app: args.app.as_deref(),
            window_id: args.window_id,
            screenshot_id: args.screenshot_id.as_deref(),
            snapshot_id: args.snapshot_id.as_deref(),
            index: Some(args.index),
            needs_geometry: false,
            needs_snapshot: args.snapshot_id.is_some(),
        },
    ) {
        Ok(pid) => pid,
        Err(failure) => return encode_result(failure.into_result()),
    };
    let Some(host) = platform.secondary_action_host() else {
        return encode_result(unavailable_result());
    };
    let clock = match input_clock(platform) {
        Ok(clock) => clock,
        Err(failure) => return encode_result(failure.into_result()),
    };
    let request = SecondaryActionRequest::from_args(pid, &args);
    let recovery = platform.context_menu_recovery();
    let cancel = Cancellation::new();
    let control = SecondaryActionControl {
        cancel: &cancel,
        clock: clock.clock,
        deadline: Some(clock.deadline),
    };
    let pending_host = PendingAwareHost {
        inner: host,
        platform,
        state,
    };
    encode_result(perform_secondary_action(
        &request,
        &pending_host,
        recovery,
        &control,
    ))
}

/// A host adapter that supplies the shared pending-editor-write guard result
/// to the semantic menu path.
struct PendingAwareHost<'a, P: HandlerPlatform> {
    inner: &'a dyn SecondaryActionHost,
    platform: &'a P,
    state: &'a EngineState,
}

impl<P: HandlerPlatform> SecondaryActionHost for PendingAwareHost<'_, P> {
    fn lookup_target(&self, pid: i32, index: i64) -> TargetLookup {
        self.inner.lookup_target(pid, index)
    }

    fn record_action(&self, pid: i32, index: i64, kind: u8) {
        self.inner.record_action(pid, index, kind);
    }

    fn release_context_menu(&self, pid: i32) {
        self.inner.release_context_menu(pid);
    }

    fn native_sheet_blocked(&self, pid: i32, index: i64, element: ElementHandle) -> Option<bool> {
        self.inner.native_sheet_blocked(pid, index, element)
    }

    fn host_window_id(&self, pid: i32, element: ElementHandle) -> Option<u32> {
        self.inner.host_window_id(pid, element)
    }

    fn burst_invalidate(&self, pid: i32) {
        self.inner.burst_invalidate(pid);
    }

    fn perform_action(
        &self,
        pid: i32,
        element: ElementHandle,
        action: &str,
    ) -> Result<(), PlatformError> {
        self.inner.perform_action(pid, element, action)
    }

    fn perform_semantic_menu_action(
        &self,
        pid: i32,
        index: i64,
        action: &str,
        window_id: Option<u32>,
    ) -> OkResult {
        if let Err(failure) =
            assess_pending(self.platform, self.state, pid, window_id, &Operation::Other)
        {
            return failure.into_result();
        }
        self.inner
            .perform_semantic_menu_action(pid, index, action, window_id)
    }

    fn observe_open_menu(&self, pid: i32) -> Option<bool> {
        self.inner.observe_open_menu(pid)
    }

    fn sleep(&self, duration: Duration) {
        self.inner.sleep(duration);
    }
}

#[cfg(test)]
mod tests;

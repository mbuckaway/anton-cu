// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `perform_secondary_action` handler at the engine edge (RE4 RT42).

use cu_core::input::Cancellation;
use cu_core::input::preflight;
use cu_core::input::secondary_action::{
    SecondaryActionControl, SecondaryActionRequest, perform_secondary_action,
};
use cu_core::tools::secondary_action as secondary_action_tool;
use serde_json::{Map, Value};

use super::support::{
    PreflightInputs, encode_result, input_clock, run_preflight, unavailable_result,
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
    encode_result(perform_secondary_action(&request, host, recovery, &control))
}

#[cfg(test)]
mod tests;

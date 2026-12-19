// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `press_key` handler at the engine edge (RE4 RT39).

use cu_core::input::Cancellation;
use cu_core::input::preflight;
use cu_core::input::press_key::{PressKeyControl, PressKeyRequest, press_key};
use cu_core::tools::press_key as press_key_tool;
use serde_json::{Map, Value};

use super::support::{
    PreflightInputs, encode_result, input_clock, run_preflight, unavailable_result,
};
use super::{EngineState, HandlerPlatform};

/// Decode the arguments, run the shared preflight and the `press_key` route,
/// then encode the `OkResult` envelope.
#[must_use]
pub fn handle<P: HandlerPlatform>(
    platform: &P,
    arguments: &Map<String, Value>,
    state: &mut EngineState,
) -> Value {
    let args = match preflight::decode_args::<press_key_tool::Args>(arguments) {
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
            snapshot_id: None,
            index: None,
            needs_geometry: false,
            needs_snapshot: false,
        },
    ) {
        Ok(pid) => pid,
        Err(failure) => return encode_result(failure.into_result()),
    };
    let Some(host) = platform.press_key_host() else {
        return encode_result(unavailable_result());
    };
    let clock = match input_clock(platform) {
        Ok(clock) => clock,
        Err(failure) => return encode_result(failure.into_result()),
    };
    let request = PressKeyRequest::from_args(pid, &args);
    let cancel = Cancellation::new();
    let control = PressKeyControl {
        cancel: &cancel,
        clock: clock.clock,
        deadline: Some(clock.deadline),
    };
    encode_result(press_key(&request, host, &control))
}

#[cfg(test)]
mod tests;

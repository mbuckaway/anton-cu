// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `select_text` handler at the engine edge (RE4 RT42).

use cu_core::input::Cancellation;
use cu_core::input::preflight;
use cu_core::input::select_text::{SelectTextControl, SelectTextRequest, select_text};
use cu_core::tools::select_text as select_text_tool;
use serde_json::{Map, Value};

use super::support::{
    PreflightInputs, encode_result, input_clock, run_preflight, unavailable_result,
};
use super::{EngineState, HandlerPlatform};

/// Decode the arguments, run the shared preflight and the `select_text`
/// semantics, then encode the `OkResult` envelope.
#[must_use]
pub fn handle<P: HandlerPlatform>(
    platform: &P,
    arguments: &Map<String, Value>,
    state: &mut EngineState,
) -> Value {
    let args = match preflight::decode_args::<select_text_tool::Args>(arguments) {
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
    let Some(host) = platform.select_text_host() else {
        return encode_result(unavailable_result());
    };
    let clock = match input_clock(platform) {
        Ok(clock) => clock,
        Err(failure) => return encode_result(failure.into_result()),
    };
    let request = SelectTextRequest::from_args(pid, &args);
    let cancel = Cancellation::new();
    let control = SelectTextControl {
        cancel: &cancel,
        clock: clock.clock,
        deadline: Some(clock.deadline),
    };
    encode_result(select_text(&request, host, &control))
}

#[cfg(test)]
mod tests;

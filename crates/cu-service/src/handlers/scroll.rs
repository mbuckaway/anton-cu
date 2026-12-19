// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `scroll` handler at the engine edge (RE4 RT40).

use cu_core::input::Cancellation;
use cu_core::input::preflight;
use cu_core::input::scroll::{ScrollControl, ScrollRequest, scroll};
use cu_core::tools::scroll as scroll_tool;
use serde_json::{Map, Value};

use super::support::{
    PreflightInputs, encode_body, encode_result, input_clock, run_preflight, unavailable_result,
};
use super::{EngineState, HandlerPlatform};

/// Decode the arguments, run the shared preflight and the `scroll` wrapper,
/// then encode the `OkResult` envelope.
#[must_use]
pub fn handle<P: HandlerPlatform>(
    platform: &P,
    arguments: &Map<String, Value>,
    state: &mut EngineState,
) -> Value {
    let args = match preflight::decode_args::<scroll_tool::Args>(arguments) {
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
            index: args.index,
            needs_geometry: !(args.x.is_some() && args.y.is_some()),
            needs_snapshot: args.index.is_none(),
        },
    ) {
        Ok(pid) => pid,
        Err(failure) => return encode_result(failure.into_result()),
    };
    let Some(host) = platform.scroll_host() else {
        return encode_result(unavailable_result());
    };
    let clock = match input_clock(platform) {
        Ok(clock) => clock,
        Err(failure) => return encode_result(failure.into_result()),
    };
    let body = match encode_body(arguments) {
        Ok(body) => body,
        Err(result) => return encode_result(*result),
    };
    let request = ScrollRequest::from_args(pid, &args, body);
    let cancel = Cancellation::new();
    let control = ScrollControl {
        cancel: &cancel,
        clock: clock.clock,
        deadline: Some(clock.deadline),
    };
    encode_result(scroll(&request, host, &control))
}

#[cfg(test)]
mod tests;

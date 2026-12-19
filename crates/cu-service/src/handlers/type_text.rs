// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `type_text` handler at the engine edge (RE4 RT38).

use cu_core::input::Cancellation;
use cu_core::input::pending_writes::{FORMAT_TEXT, Operation};
use cu_core::input::preflight;
use cu_core::input::type_text::{TypeTextControl, TypeTextRequest, type_text};
use cu_core::tools::type_text as type_text_tool;
use serde_json::{Map, Value};

use super::support::{
    PreflightInputs, assess_pending, encode_result, input_clock, record_pending, run_preflight,
    should_record_pending, unavailable_result,
};
use super::{EngineState, HandlerPlatform};

/// Decode the arguments, run the shared preflight and the `type_text` ladder,
/// then encode the `OkResult` envelope.
#[must_use]
pub fn handle<P: HandlerPlatform>(
    platform: &P,
    arguments: &Map<String, Value>,
    state: &mut EngineState,
) -> Value {
    let args = match preflight::decode_args::<type_text_tool::Args>(arguments) {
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
            needs_geometry: args.x.is_some() || args.y.is_some(),
            needs_snapshot: args.snapshot_id.is_some(),
        },
    ) {
        Ok(pid) => pid,
        Err(failure) => return encode_result(failure.into_result()),
    };
    let Some(host) = platform.type_text_host() else {
        return encode_result(unavailable_result());
    };
    let clock = match input_clock(platform) {
        Ok(clock) => clock,
        Err(failure) => return encode_result(failure.into_result()),
    };
    let operation = Operation::Edit {
        text: args.text.clone(),
        clear: args.clear.unwrap_or(false),
        format: FORMAT_TEXT.to_owned(),
    };
    if let Err(failure) = assess_pending(platform, state, pid, args.window_id, &operation) {
        return encode_result(failure.into_result());
    }
    let request = TypeTextRequest::from_args(pid, &args);
    let cancel = Cancellation::new();
    let control = TypeTextControl {
        cancel: &cancel,
        clock: clock.clock,
        deadline: Some(clock.deadline),
    };
    let result = type_text(&request, host, &control);
    if should_record_pending(&result) {
        if let Err(failure) = record_pending(platform, state, pid, args.window_id, operation) {
            return encode_result(failure.into_result());
        }
    }
    encode_result(result)
}

#[cfg(test)]
mod tests;

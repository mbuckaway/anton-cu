// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `paste` handler at the engine edge (RE4 RT43).

use std::borrow::Cow;

use cu_core::error::ToolFailure;
use cu_core::input::Cancellation;
use cu_core::input::paste::{PasteControl, PasteRequest, format_name, normalize_format, paste};
use cu_core::input::pending_writes::Operation;
use cu_core::input::preflight;
use cu_core::result::OkResult;
use cu_core::tools::paste as paste_tool;
use serde_json::{Map, Value};

use super::support::{
    PreflightInputs, assess_pending, encode_result, input_clock, record_pending, run_preflight,
    should_record_pending, unavailable_result,
};
use super::{EngineState, HandlerPlatform};

/// Decode the arguments, normalize the format, run the shared preflight and
/// the paste orchestration, then encode the `OkResult` envelope.
#[must_use]
pub fn handle<P: HandlerPlatform>(
    platform: &P,
    arguments: &Map<String, Value>,
    state: &mut EngineState,
) -> Value {
    let normalized = match normalize_arguments(arguments) {
        Ok(normalized) => normalized,
        Err(message) => return encode_result(failure_result(&message)),
    };
    let args = match preflight::decode_args::<paste_tool::Args>(&normalized) {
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
    let Some(host) = platform.paste_host() else {
        return encode_result(unavailable_result());
    };
    let clock = match input_clock(platform) {
        Ok(clock) => clock,
        Err(failure) => return encode_result(failure.into_result()),
    };
    let operation = Operation::Edit {
        text: args.text.clone(),
        clear: true,
        format: format_name(args.format).to_owned(),
    };
    if let Err(failure) = assess_pending(platform, state, pid, args.window_id, &operation) {
        return encode_result(failure.into_result());
    }
    let request = PasteRequest::from_args(pid, &args);
    let cancel = Cancellation::new();
    let control = PasteControl {
        cancel: &cancel,
        clock: clock.clock,
        deadline: Some(clock.deadline),
    };
    let result = paste(&request, host, &control);
    if should_record_pending(&result) {
        if let Err(failure) = record_pending(platform, state, pid, args.window_id, operation) {
            return encode_result(failure.into_result());
        }
    }
    encode_result(result)
}

fn normalize_arguments(
    arguments: &Map<String, Value>,
) -> Result<Cow<'_, Map<String, Value>>, String> {
    let Some(raw) = arguments.get("format").and_then(Value::as_str) else {
        return Ok(Cow::Borrowed(arguments));
    };
    let format = normalize_format(raw)?;
    if format == raw {
        return Ok(Cow::Borrowed(arguments));
    }
    let mut normalised = arguments.clone();
    normalised.insert("format".to_owned(), Value::String(format));
    Ok(Cow::Owned(normalised))
}

fn failure_result(error: &str) -> OkResult {
    let mut result = ToolFailure::preflight(error).into_result();
    result.ok = false;
    result
}

#[cfg(test)]
mod tests;

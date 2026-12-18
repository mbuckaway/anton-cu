// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `paste` handler at the engine edge (RE4 RT43).

use std::borrow::Cow;
use std::time::Duration;

use cu_core::clock::Clock;
use cu_core::error::ToolFailure;
use cu_core::input::Cancellation;
use cu_core::input::paste::{PasteControl, PasteRequest, normalize_format, paste};
use cu_core::input::preflight::{self, GateContext};
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;
use cu_core::tools::paste as paste_tool;
use serde_json::{Map, Value};

use super::HandlerPlatform;

/// The clock used when the request has no deadline to poll.
struct ZeroClock;

impl Clock for ZeroClock {
    fn now(&self) -> Duration {
        Duration::ZERO
    }
}

static ZERO_CLOCK: ZeroClock = ZeroClock;

/// Decode the arguments, normalize the format, run the shared preflight and
/// the paste orchestration, then encode the `OkResult` envelope.
#[must_use]
pub fn handle<P: HandlerPlatform>(platform: &P, arguments: &Map<String, Value>) -> Value {
    let normalized = match normalize_arguments(arguments) {
        Ok(normalized) => normalized,
        Err(message) => return encode(failure_result(&message)),
    };
    let args = match preflight::decode_args::<paste_tool::Args>(&normalized) {
        Ok(args) => args,
        Err(failure) => return encode(failure.into_result()),
    };
    let Some(permissions) = platform.permissions() else {
        return encode(unavailable_result());
    };
    let gate = GateContext {
        apps: platform,
        permissions,
    };
    let pid = match preflight::gate_ax(args.pid, args.app.as_deref(), &gate) {
        Ok(pid) => pid,
        Err(failure) => return encode(failure.into_result()),
    };
    let Some(host) = platform.paste_host() else {
        return encode(unavailable_result());
    };
    let request = PasteRequest::from_args(pid, &args);
    let cancel = Cancellation::new();
    let control = PasteControl {
        cancel: &cancel,
        clock: &ZERO_CLOCK,
        deadline: None,
    };
    encode(paste(&request, host, &control))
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

fn unavailable_result() -> OkResult {
    ToolFailure::preflight(PlatformError::Unavailable.to_string()).into_result()
}

fn encode(result: OkResult) -> Value {
    serde_json::to_value(result).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests;

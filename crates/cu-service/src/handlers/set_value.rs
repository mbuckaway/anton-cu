// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `set_value` handler at the engine edge (RE4 RT41).

use std::time::Duration;

use cu_core::clock::Clock;
use cu_core::error::ToolFailure;
use cu_core::input::Cancellation;
use cu_core::input::preflight::{self, GateContext};
use cu_core::input::set_value::{SetValueControl, SetValueRequest, set_value};
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;
use cu_core::tools::set_value as set_value_tool;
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

/// Decode the arguments, run the shared preflight and the `set_value` paths,
/// then encode the `OkResult` envelope.
#[must_use]
pub fn handle<P: HandlerPlatform>(platform: &P, arguments: &Map<String, Value>) -> Value {
    let args = match preflight::decode_args::<set_value_tool::Args>(arguments) {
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
    let Some(host) = platform.set_value_host() else {
        return encode(unavailable_result());
    };
    let request = SetValueRequest::from_args(pid, &args);
    let cancel = Cancellation::new();
    let control = SetValueControl {
        cancel: &cancel,
        clock: &ZERO_CLOCK,
        deadline: None,
    };
    encode(set_value(&request, host, &control))
}

fn unavailable_result() -> OkResult {
    ToolFailure::preflight(PlatformError::Unavailable.to_string()).into_result()
}

fn encode(result: OkResult) -> Value {
    serde_json::to_value(result).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests;

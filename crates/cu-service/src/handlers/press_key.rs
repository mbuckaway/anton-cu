// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `press_key` handler at the engine edge (RE4 RT39).

use std::time::Duration;

use cu_core::clock::Clock;
use cu_core::error::ToolFailure;
use cu_core::input::Cancellation;
use cu_core::input::preflight::{self, GateContext};
use cu_core::input::press_key::{PressKeyControl, PressKeyRequest, press_key};
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;
use cu_core::tools::press_key as press_key_tool;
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

/// Decode the arguments, run the shared preflight and the `press_key` route,
/// then encode the `OkResult` envelope.
#[must_use]
pub fn handle<P: HandlerPlatform>(platform: &P, arguments: &Map<String, Value>) -> Value {
    let args = match preflight::decode_args::<press_key_tool::Args>(arguments) {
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
    let Some(host) = platform.press_key_host() else {
        return encode(unavailable_result());
    };
    let request = PressKeyRequest::from_args(pid, &args);
    let cancel = Cancellation::new();
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &ZERO_CLOCK,
        deadline: None,
    };
    encode(press_key(&request, host, &control))
}

fn unavailable_result() -> OkResult {
    ToolFailure::preflight(PlatformError::Unavailable.to_string()).into_result()
}

fn encode(result: OkResult) -> Value {
    serde_json::to_value(result).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests;

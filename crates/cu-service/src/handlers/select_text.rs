// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `select_text` handler at the engine edge (RE4 RT42).

use std::time::Duration;

use cu_core::clock::Clock;
use cu_core::error::ToolFailure;
use cu_core::input::Cancellation;
use cu_core::input::preflight::{self, GateContext};
use cu_core::input::select_text::{SelectTextControl, SelectTextRequest, select_text};
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;
use cu_core::tools::select_text as select_text_tool;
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

/// Decode the arguments, run the shared preflight and the `select_text`
/// semantics, then encode the `OkResult` envelope.
#[must_use]
pub fn handle<P: HandlerPlatform>(platform: &P, arguments: &Map<String, Value>) -> Value {
    let args = match preflight::decode_args::<select_text_tool::Args>(arguments) {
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
    let Some(host) = platform.select_text_host() else {
        return encode(unavailable_result());
    };
    let request = SelectTextRequest::from_args(pid, &args);
    let cancel = Cancellation::new();
    let control = SelectTextControl {
        cancel: &cancel,
        clock: &ZERO_CLOCK,
        deadline: None,
    };
    encode(select_text(&request, host, &control))
}

fn unavailable_result() -> OkResult {
    ToolFailure::preflight(PlatformError::Unavailable.to_string()).into_result()
}

fn encode(result: OkResult) -> Value {
    serde_json::to_value(result).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests;

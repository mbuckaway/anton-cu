// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `drag_paths` handler at the engine edge (RE4 RT45).

use std::time::Duration;

use cu_core::clock::Clock;
use cu_core::error::ToolFailure;
use cu_core::input::Cancellation;
use cu_core::input::drag_paths::{
    BurstPolicyCheck, DragPathsControl, DragPathsRequest, drag_paths, validate_paths,
};
use cu_core::input::preflight::{self, GateContext};
use cu_core::platform::PlatformError;
use cu_core::tools::drag_paths as drag_paths_tool;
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

/// Decode the arguments, validate the paths, run the shared preflight and the
/// `drag_paths` batch, then encode the bespoke result envelope.
#[must_use]
pub fn handle<P: HandlerPlatform>(platform: &P, arguments: &Map<String, Value>) -> Value {
    let args = match preflight::decode_args::<drag_paths_tool::Args>(arguments) {
        Ok(args) => args,
        Err(failure) => return encode(failure_result(failure, 0)),
    };
    let total = args.paths.len();
    if let Err(error) = validate_paths(&args.paths) {
        return encode(drag_paths_tool::Result::failure(error, total, 0, None));
    }
    let Some(permissions) = platform.permissions() else {
        return encode(drag_paths_tool::Result::failure(
            PlatformError::Unavailable.to_string(),
            total,
            0,
            None,
        ));
    };
    let gate = GateContext {
        apps: platform,
        permissions,
    };
    let pid = match preflight::gate_ax(args.pid, args.app.as_deref(), &gate) {
        Ok(pid) => pid,
        Err(failure) => return encode(failure_result(failure, total)),
    };
    let Some(host) = platform.drag_paths_host() else {
        return encode(drag_paths_tool::Result::failure(
            PlatformError::Unavailable.to_string(),
            total,
            0,
            None,
        ));
    };
    let request = DragPathsRequest::from_args(pid, &args);
    let cancel = Cancellation::new();
    let clock = platform.clock().unwrap_or(&ZERO_CLOCK as &dyn Clock);
    let burst = BurstPolicyCheck::new(host, clock);
    let control = DragPathsControl {
        cancel: &cancel,
        clock,
        deadline: None,
    };
    encode(drag_paths(&request, host, &burst, &control))
}

fn failure_result(failure: ToolFailure, total: usize) -> drag_paths_tool::Result {
    drag_paths_tool::Result::failure(failure.to_string(), total, 0, None)
}

fn encode(result: drag_paths_tool::Result) -> Value {
    serde_json::to_value(result).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests;

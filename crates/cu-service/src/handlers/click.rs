// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `click` handler at the engine edge.

use cu_core::error::ToolFailure;
use cu_core::input::click::{
    BurstActionContext, ClickAnchor, ClickChannel, ClickDelivery, ClickRouteHost,
    ClickRouteRequest, channel_error_result, parse_channel, route,
};
use cu_core::input::preflight::{self, GateContext};
use cu_core::input::verify::unverifiable;
use cu_core::platform::{EventBoundary, InputEvent, PlatformError, post_event_to_pid};
use cu_core::result::OkResult;
use cu_core::tools::click as click_tool;
use serde_json::{Map, Value};

use super::HandlerPlatform;

/// Decode the arguments, validate the channel, run the click route and encode
/// the `OkResult` envelope.
#[must_use]
pub fn handle<P: HandlerPlatform>(platform: &P, arguments: &Map<String, Value>) -> Value {
    let raw_channel = arguments.get("channel").and_then(Value::as_str);
    if raw_channel.is_some() && parse_channel(raw_channel).is_err() {
        return encode(channel_error_result());
    }
    let args = match preflight::decode_args::<click_tool::Args>(arguments) {
        Ok(args) => args,
        Err(failure) => return encode(failure.into_result()),
    };
    let Some(permissions) = platform.permissions() else {
        return encode(
            ToolFailure::preflight(PlatformError::Unavailable.to_string()).into_result(),
        );
    };
    let gate = GateContext {
        apps: platform,
        permissions,
    };
    let pid = match preflight::gate_ax(args.pid, args.app.as_deref(), &gate) {
        Ok(pid) => pid,
        Err(failure) => return encode(failure.into_result()),
    };
    let mut request = ClickRouteRequest::from_args(&args);
    request.channel = raw_channel.map(str::to_owned);
    let host = PlatformClickHost { platform };
    encode(route(pid, &request, &host))
}

fn encode(result: OkResult) -> Value {
    serde_json::to_value(result).unwrap_or(Value::Null)
}

/// Deliver one click through the platform event boundary.
///
/// The result is the shared `unverifiable` outcome on a successful post
/// because no postcondition readback exists in this phase.
pub(crate) fn deliver_via_boundary(
    boundary: Option<&dyn EventBoundary>,
    pid: i32,
    request: &ClickRouteRequest,
) -> ClickDelivery {
    let Some(boundary) = boundary else {
        return failure_delivery(ToolFailure::preflight(
            PlatformError::Unavailable.to_string(),
        ));
    };
    let Some(x) = request.x else {
        return failure_delivery(ToolFailure::BadArgs);
    };
    let Some(y) = request.y else {
        return failure_delivery(ToolFailure::BadArgs);
    };
    let event = InputEvent::Click {
        x: coordinate(x),
        y: coordinate(y),
    };
    match post_event_to_pid(boundary, pid, &event) {
        Ok(()) => ClickDelivery {
            result: unverifiable(),
            diagnostic: None,
        },
        Err(error) => failure_delivery(ToolFailure::preflight(error.to_string())),
    }
}

fn coordinate(value: f64) -> i32 {
    value.round() as i32
}

fn failure_delivery(failure: ToolFailure) -> ClickDelivery {
    ClickDelivery {
        result: failure.into_result(),
        diagnostic: None,
    }
}

/// The production click route host backed by the handler platform.
struct PlatformClickHost<'a, P: HandlerPlatform> {
    platform: &'a P,
}

impl<P: HandlerPlatform> ClickRouteHost for PlatformClickHost<'_, P> {
    fn release_public_click(&self, _pid: i32) {}

    fn menu_command(&self, _pid: i32) -> Option<OkResult> {
        None
    }

    fn release_context_menu(&self) {}

    fn drop_cached_ax_element(&self, _pid: i32) {}

    fn indexed_ax_press(&self, _pid: i32) -> Option<OkResult> {
        None
    }

    fn anchor(&self, _pid: i32) -> Option<ClickAnchor> {
        None
    }

    fn burst_validate(
        &self,
        _pid: i32,
        _window_id: Option<u32>,
        _verify_after: bool,
    ) -> Option<BurstActionContext> {
        None
    }

    fn deliver(
        &self,
        pid: i32,
        request: &ClickRouteRequest,
        _burst: Option<BurstActionContext>,
    ) -> ClickDelivery {
        deliver_via_boundary(self.platform.event_boundary(), pid, request)
    }

    fn current_window_title(&self, _pid: i32, _window_id: u32) -> Option<String> {
        None
    }

    fn click_with_explicit_channel(
        &self,
        pid: i32,
        _channel: ClickChannel,
        request: &ClickRouteRequest,
    ) -> OkResult {
        deliver_via_boundary(self.platform.event_boundary(), pid, request).result
    }
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `click` handler at the engine edge.

use cu_core::error::ToolFailure;
use cu_core::input::burst::{
    BurstContextKey, BurstContextPolicy, BurstContextSnapshot, BurstDecision, FrameProbe,
};
use cu_core::input::click::{
    BurstActionContext, ClickAnchor, ClickChannel, ClickDelivery, ClickRouteHost,
    ClickRouteRequest, channel_error_result, parse_channel, route, unconfirmed_delivery,
};
use cu_core::input::context_menu::stop_context_menu;
use cu_core::input::preflight;
use cu_core::input::verify::unverifiable;
use cu_core::platform::{
    EventBoundary, InputEvent, PlatformError, WindowBounds, post_event_to_pid,
};
use cu_core::result::OkResult;
use cu_core::tools::click as click_tool;
use serde_json::{Map, Value};

use super::support::{
    PreflightInputs, encode_result, input_clock, run_preflight, unavailable_result,
};
use super::{EngineState, HandlerPlatform};

/// The typed refusal when the SkyLight channel is unavailable.
pub const ERROR_SKYLIGHT_UNAVAILABLE: &str = "skylight channel is unavailable";

/// Decode the arguments, validate the channel, run the click route and encode
/// the `OkResult` envelope.
#[must_use]
pub fn handle<P: HandlerPlatform>(
    platform: &P,
    arguments: &Map<String, Value>,
    state: &mut EngineState,
) -> Value {
    let raw_channel = arguments.get("channel").and_then(Value::as_str);
    if raw_channel.is_some() && parse_channel(raw_channel).is_err() {
        return encode_result(channel_error_result());
    }
    let args = match preflight::decode_args::<click_tool::Args>(arguments) {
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
        },
    ) {
        Ok(pid) => pid,
        Err(failure) => return encode_result(failure.into_result()),
    };
    if let Err(failure) = input_clock(platform) {
        return encode_result(failure.into_result());
    }
    let mut request = ClickRouteRequest::from_args(&args);
    request.channel = raw_channel.map(str::to_owned);
    let host = PlatformClickHost { platform, state };
    encode_result(route(pid, &request, &host))
}

/// Deliver one click through the platform event boundary.
///
/// A successful post returns the unconfirmed delivery outcome because no
/// postcondition readback exists in this phase.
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
    let event = match click_event(request) {
        Ok(event) => event,
        Err(failure) => return failure_delivery(failure),
    };
    match post_event_to_pid(boundary, pid, &event) {
        Ok(()) => ClickDelivery {
            result: unconfirmed_delivery(request.window_id),
            diagnostic: None,
        },
        Err(error) => failure_delivery(ToolFailure::preflight(error.to_string())),
    }
}

fn click_event(request: &ClickRouteRequest) -> Result<InputEvent, ToolFailure> {
    let Some(x) = request.x else {
        return Err(ToolFailure::BadArgs);
    };
    let Some(y) = request.y else {
        return Err(ToolFailure::BadArgs);
    };
    Ok(InputEvent::Click {
        x: coordinate(x),
        y: coordinate(y),
        count: request.count,
        button: request.button,
        hold_ms: request.hold_ms,
        hover_ms: request.hover_ms,
    })
}

fn deliver_via_skylight(
    boundary: Option<&dyn EventBoundary>,
    pid: i32,
    request: &ClickRouteRequest,
) -> OkResult {
    let Some(boundary) = boundary else {
        return unavailable_result();
    };
    let event = match click_event(request) {
        Ok(event) => event,
        Err(failure) => return failure.into_result(),
    };
    match boundary.post_to_pid_skylight(pid, &event) {
        Ok(()) => unverifiable(),
        Err(PlatformError::Unavailable) => {
            ToolFailure::preflight(ERROR_SKYLIGHT_UNAVAILABLE).into_result()
        }
        Err(error) => ToolFailure::preflight(error.to_string()).into_result(),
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
    state: &'a mut EngineState,
}

impl<P: HandlerPlatform> ClickRouteHost for PlatformClickHost<'_, P> {
    fn release_public_click(&self, pid: i32) {
        self.state.input.release_public_click(pid);
    }

    fn menu_command(&self, _pid: i32) -> Option<OkResult> {
        None
    }

    fn release_context_menu(&self) {
        if let Some(recovery) = self.platform.context_menu_recovery() {
            stop_context_menu(recovery);
        }
    }

    fn drop_cached_ax_element(&self, pid: i32) {
        self.state.input.drop_cached_ax_element(pid);
    }

    fn indexed_ax_press(&self, _pid: i32) -> Option<OkResult> {
        None
    }

    fn anchor(&self, pid: i32) -> Option<ClickAnchor> {
        let snapshot = self.state.snapshots.snapshot_ref(pid)?;
        let window_id = snapshot.primary_window_id?;
        let title = snapshot
            .windows
            .iter()
            .find(|window| window.window_id == window_id)
            .map(|window| window.title.clone())
            .unwrap_or_default();
        Some(ClickAnchor { window_id, title })
    }

    fn burst_validate(
        &self,
        pid: i32,
        window_id: Option<u32>,
        verify_after: bool,
    ) -> Option<BurstActionContext> {
        let clock = self.platform.clock()?;
        let observation_context = self
            .state
            .snapshots
            .entry_ref(pid)
            .and_then(|entry| entry.id.clone())
            .unwrap_or_default();
        let key = BurstContextKey {
            pid,
            window_id: window_id.map_or(0, i64::from),
            observation_context,
        };
        let probe = self.burst_probe(pid, window_id);
        let now = clock.now();
        let cache = self.state.input.burst_cache();
        let cached = cache.get(&key);
        let decision = cu_core::input::burst::decide(
            &BurstContextPolicy::default(),
            cached.as_ref(),
            &key,
            now,
            verify_after,
            0,
            probe,
        );
        if decision.invalidates() {
            cache.remove(&key);
            return None;
        }
        if decision == BurstDecision::NoContext {
            if let FrameProbe::Live(frame) = probe {
                if !key.observation_context.is_empty() {
                    cache.insert(BurstContextSnapshot {
                        pid: key.pid,
                        window_id: key.window_id,
                        observation_context: key.observation_context.clone(),
                        refreshed_at: now,
                        anchor_generation: 0,
                        frame,
                    });
                }
            }
            return None;
        }
        if decision.is_skipped() {
            return None;
        }
        if decision == BurstDecision::Reuse {
            return cache
                .refresh(&key, now)
                .and(Some(BurstActionContext { window_id }));
        }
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

    fn current_window_title(&self, pid: i32, window_id: u32) -> Option<String> {
        let windows = self.platform.windows().ok()?;
        windows
            .iter()
            .find(|window| window.window_id == window_id && window.pid == pid)
            .map(|window| window.title.clone())
    }

    fn click_with_explicit_channel(
        &self,
        pid: i32,
        channel: ClickChannel,
        request: &ClickRouteRequest,
    ) -> OkResult {
        match channel {
            ClickChannel::Skylight => {
                deliver_via_skylight(self.platform.event_boundary(), pid, request)
            }
            ClickChannel::Auto | ClickChannel::Public => {
                deliver_via_boundary(self.platform.event_boundary(), pid, request).result
            }
        }
    }
}

impl<P: HandlerPlatform> PlatformClickHost<'_, P> {
    fn burst_probe(&self, pid: i32, window_id: Option<u32>) -> FrameProbe {
        let frame = self.platform.windows().ok().and_then(|windows| {
            windows
                .iter()
                .find(|window| {
                    window.pid == pid && window_id.is_none_or(|id| window.window_id == id)
                })
                .map(|window| WindowBounds {
                    x: window.bounds.x,
                    y: window.bounds.y,
                    width: window.bounds.width,
                    height: window.bounds.height,
                })
        });
        match frame {
            Some(frame) => FrameProbe::Live(frame),
            None => FrameProbe::NoWindow(WindowBounds {
                x: 1.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            }),
        }
    }
}

#[cfg(test)]
mod tests;

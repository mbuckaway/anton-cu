// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `click` handler at the engine edge (RE4 RT37, remediation task 4.9).

use std::time::Duration;

use cu_core::error::{PermissionRecovery, ToolFailure};
use cu_core::input::burst::{
    BurstContextKey, BurstContextPolicy, BurstContextSnapshot, BurstDecision, FrameProbe, TTL_ENV,
};
use cu_core::input::click::{
    BurstActionContext, ClickAnchor, ClickAuxHost, ClickChannel, ClickControl, ClickDelivery,
    ClickLoopStop, ClickPoint, ClickRouteHost, ClickRouteRequest, ClickSnapshot, ClickSnapshotNode,
    ERROR_CANCELLED, ERROR_DEADLINE_EXCEEDED, channel_error_result,
    click_indexed_semantic_ax_press, click_menu_command_if_needed, deliver_click_states,
    observable_ax_state_signature, parse_channel, route_with_control, unconfirmed_delivery,
};
use cu_core::input::context_menu::stop_context_menu;
use cu_core::input::preflight::{self, PreflightRequest};
use cu_core::input::secondary_action::{
    ElementHandle as SecondaryElementHandle, SecondaryActionHost, TargetLookup,
};
use cu_core::input::verify::unverifiable;
use cu_core::input::{Cancellation, StopReason};
use cu_core::observation::snapshot::AxSnapshot;
use cu_core::platform::{
    CaptureRequest, EventBoundary, InputEvent, ObservationProvider, PlatformError, WindowBounds,
    post_event_to_pid,
};
use cu_core::result::OkResult;
use cu_core::tools::click as click_tool;
use cu_core::tools::click::COUNT_MIN;
use serde_json::{Map, Value};

use super::support::{
    HandlerActionState, PreflightInputs, encode_result, input_clock, run_preflight,
    unavailable_result,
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
            needs_snapshot: args.snapshot_id.is_some(),
        },
    ) {
        Ok(pid) => pid,
        Err(failure) => return encode_result(failure.into_result()),
    };
    let clock = match input_clock(platform) {
        Ok(clock) => clock,
        Err(failure) => return encode_result(failure.into_result()),
    };
    let mut request = ClickRouteRequest::from_args(&args);
    request.channel = raw_channel.map(str::to_owned);
    request.hold_ms_present = arguments.contains_key("hold_ms");
    let cancel = Cancellation::new();
    let control = ClickControl {
        cancel: &cancel,
        clock: clock.clock,
        deadline: Some(clock.deadline),
    };
    let host = PlatformClickHost {
        platform,
        state,
        control: Some(&control),
    };
    encode_result(route_with_control(pid, &request, &host, &control))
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

/// Deliver one click through the platform event boundary while polling
/// cancellation and the deadline between click states.
pub(crate) fn deliver_via_boundary_controlled(
    boundary: Option<&dyn EventBoundary>,
    pid: i32,
    request: &ClickRouteRequest,
    control: &ClickControl<'_>,
    mut sleep: impl FnMut(Duration),
) -> ClickDelivery {
    let Some(boundary) = boundary else {
        return failure_delivery(ToolFailure::preflight(
            PlatformError::Unavailable.to_string(),
        ));
    };
    let (Some(x), Some(y)) = (request.x, request.y) else {
        return failure_delivery(ToolFailure::BadArgs);
    };
    // Each state carries its per-state click count through the event, and the
    // state loop preserves hover/hold timing and cancellation polling between
    // states.
    let outcome = deliver_click_states(
        request.count,
        request.hold_ms,
        request.hover_ms,
        control,
        &mut sleep,
        |step| post_event_to_pid(boundary, pid, &click_state_event(step, x, y, request)),
    );
    match outcome {
        Ok(()) => ClickDelivery {
            result: unconfirmed_delivery(request.window_id),
            diagnostic: None,
        },
        Err(ClickLoopStop::Stopped(reason)) => {
            failure_delivery(ToolFailure::preflight(stop_text(reason)))
        }
        Err(ClickLoopStop::Failed(error)) => {
            failure_delivery(ToolFailure::preflight(error.to_string()))
        }
    }
}

fn stop_text(reason: StopReason) -> &'static str {
    match reason {
        StopReason::Cancelled => ERROR_CANCELLED,
        StopReason::Deadline => ERROR_DEADLINE_EXCEEDED,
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

fn click_state_event(
    step: &cu_core::input::click::ClickStep,
    x: f64,
    y: f64,
    request: &ClickRouteRequest,
) -> InputEvent {
    InputEvent::Click {
        x: coordinate(x),
        y: coordinate(y),
        count: u32::try_from(step.click_state).unwrap_or(COUNT_MIN),
        button: request.button,
        hold_ms: request.hold_ms,
        hover_ms: None,
    }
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

/// Deliver one click through the SkyLight channel while polling cancellation
/// and the deadline between click states.
pub(crate) fn deliver_via_skylight_controlled(
    boundary: Option<&dyn EventBoundary>,
    pid: i32,
    request: &ClickRouteRequest,
    control: &ClickControl<'_>,
    mut sleep: impl FnMut(Duration),
) -> OkResult {
    let Some(boundary) = boundary else {
        return unavailable_result();
    };
    let (Some(x), Some(y)) = (request.x, request.y) else {
        return ToolFailure::BadArgs.into_result();
    };
    let outcome = deliver_click_states(
        request.count,
        request.hold_ms,
        request.hover_ms,
        control,
        &mut sleep,
        |step| boundary.post_to_pid_skylight(pid, &click_state_event(step, x, y, request)),
    );
    match outcome {
        Ok(()) => unverifiable(),
        Err(ClickLoopStop::Stopped(reason)) => {
            ToolFailure::preflight(stop_text(reason)).into_result()
        }
        Err(ClickLoopStop::Failed(PlatformError::Unavailable)) => {
            ToolFailure::preflight(ERROR_SKYLIGHT_UNAVAILABLE).into_result()
        }
        Err(ClickLoopStop::Failed(error)) => {
            ToolFailure::preflight(error.to_string()).into_result()
        }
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
struct PlatformClickHost<'a, 'c, 'd, P: HandlerPlatform> {
    platform: &'a P,
    state: &'a mut EngineState,
    control: Option<&'c ClickControl<'d>>,
}

impl<P: HandlerPlatform> ClickRouteHost for PlatformClickHost<'_, '_, '_, P> {
    fn release_public_click(&self, pid: i32) {
        self.state.input.release_public_click(pid);
    }

    fn menu_command(&self, pid: i32, request: &ClickRouteRequest) -> Option<OkResult> {
        let aux = PlatformClickAux {
            platform: self.platform,
            state: self.state,
        };
        click_menu_command_if_needed(pid, request, &aux)
    }

    fn release_context_menu(&self) {
        if let Some(recovery) = self.platform.context_menu_recovery() {
            stop_context_menu(recovery);
        }
    }

    fn drop_cached_ax_element(&self, pid: i32) {
        self.state.input.drop_cached_ax_element(pid);
    }

    fn indexed_ax_press(&self, pid: i32, request: &ClickRouteRequest) -> Option<OkResult> {
        let aux = PlatformClickAux {
            platform: self.platform,
            state: self.state,
        };
        click_indexed_semantic_ax_press(pid, request, &aux)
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
        let policy =
            BurstContextPolicy::from_env_value(self.platform.env_value(TTL_ENV).as_deref());
        let decision = cu_core::input::burst::decide(
            &policy,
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
        match self.control {
            Some(control) => deliver_via_boundary_controlled(
                self.platform.event_boundary(),
                pid,
                request,
                control,
                |duration| self.platform.sleep(duration),
            ),
            None => deliver_via_boundary(self.platform.event_boundary(), pid, request),
        }
    }

    fn current_window_title(&self, pid: i32, window_id: u32) -> Option<String> {
        let windows = self.platform.windows().ok()?;
        windows
            .iter()
            .find(|window| window.window_id == window_id && window.pid == pid)
            .map(|window| window.title.clone())
    }

    fn click_with_explicit_channel<'a>(
        &self,
        pid: i32,
        channel: ClickChannel,
        request: &ClickRouteRequest,
        control: Option<&'a ClickControl<'a>>,
    ) -> OkResult {
        if let Some(control) = control {
            return self.deliver_explicit_controlled(pid, channel, request, control);
        }
        if let Some(control) = self.control {
            return self.deliver_explicit_controlled(pid, channel, request, control);
        }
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

impl<P: HandlerPlatform> PlatformClickHost<'_, '_, '_, P> {
    fn deliver_explicit_controlled(
        &self,
        pid: i32,
        channel: ClickChannel,
        request: &ClickRouteRequest,
        control: &ClickControl<'_>,
    ) -> OkResult {
        match channel {
            ClickChannel::Skylight => deliver_via_skylight_controlled(
                self.platform.event_boundary(),
                pid,
                request,
                control,
                |duration| self.platform.sleep(duration),
            ),
            ClickChannel::Auto | ClickChannel::Public => {
                deliver_via_boundary_controlled(
                    self.platform.event_boundary(),
                    pid,
                    request,
                    control,
                    |duration| self.platform.sleep(duration),
                )
                .result
            }
        }
    }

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

/// The production adapter for the semantic click helper seam.
struct PlatformClickAux<'a, P: HandlerPlatform> {
    platform: &'a P,
    state: &'a EngineState,
}

impl<P: HandlerPlatform> PlatformClickAux<'_, P> {
    fn build_snapshot(&self, snapshot: &AxSnapshot) -> ClickSnapshot {
        self.build_snapshot_with(self.platform.observation(), snapshot)
    }

    fn build_snapshot_with(
        &self,
        observation: Option<&dyn ObservationProvider>,
        snapshot: &AxSnapshot,
    ) -> ClickSnapshot {
        let action_host = self.platform.secondary_action_host();
        let nodes = snapshot
            .nodes
            .iter()
            .enumerate()
            .map(|(position, node)| {
                let node_ref = snapshot.elements.get(position);
                let attrs = match (node_ref, observation) {
                    (Some(reference), Some(provider)) => provider.read_node_attrs(reference).ok(),
                    _ => None,
                };
                let role = attrs
                    .as_ref()
                    .and_then(|value| value.role.clone())
                    .filter(|value| !value.is_empty())
                    .unwrap_or_else(|| role_from_description(&node.description));
                ClickSnapshotNode {
                    depth: node.depth,
                    role,
                    actions: attrs
                        .as_ref()
                        .map(|value| value.actions.clone())
                        .unwrap_or_default(),
                    enabled: attrs.as_ref().and_then(|value| value.enabled),
                    position: attrs.as_ref().and_then(|value| value.position),
                    size: attrs.as_ref().and_then(|value| value.size),
                    handle: action_host
                        .and_then(|host| node_handle(host, snapshot.pid, node.index)),
                }
            })
            .collect();
        ClickSnapshot {
            active_modal: snapshot.active_surface.is_modal,
            nodes,
        }
    }
}

fn node_handle(host: &dyn SecondaryActionHost, pid: i32, index: i64) -> Option<u64> {
    match host.lookup_target(pid, index) {
        TargetLookup::Target(target) => Some(target.element.0),
        TargetLookup::IndexError(_)
        | TargetLookup::MissingSnapshot
        | TargetLookup::MissingHandle => None,
    }
}

fn role_from_description(description: &str) -> String {
    description
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_owned()
}

impl<P: HandlerPlatform> ClickAuxHost for PlatformClickAux<'_, P> {
    fn snapshot(&self, pid: i32) -> Option<ClickSnapshot> {
        let snapshot = self.state.snapshots.snapshot_ref(pid)?;
        Some(self.build_snapshot(snapshot))
    }

    fn snapshot_index_error(&self, pid: i32, index: i64) -> Option<String> {
        let snapshot = self
            .state
            .snapshots
            .snapshot_ref(pid)
            .map(|snapshot| self.build_snapshot(snapshot));
        cu_core::input::click::snapshot_index_error(snapshot.as_ref(), index)
    }

    fn ax_gate(&self, _pid: i32) -> Option<OkResult> {
        let Some(permissions) = self.platform.permissions() else {
            return Some(unavailable_result());
        };
        if permissions.status().accessibility {
            return None;
        }
        Some(ToolFailure::Permission(PermissionRecovery::accessibility()).into_result())
    }

    fn prepare_action_window(&self, pid: i32, request: &ClickRouteRequest) -> Option<OkResult> {
        let preflight_request = PreflightRequest {
            pid: Some(pid),
            app: None,
            window_id: request.window_id,
            screenshot_id: request.screenshot_id.as_deref(),
            needs_snapshot: true,
            needs_geometry: false,
        };
        let action_state = HandlerActionState {
            platform: self.platform,
            snapshots: &self.state.snapshots,
        };
        preflight::prepare_explicit_action_window(pid, &preflight_request, &action_state)
            .map(ToolFailure::into_result)
    }

    fn perform_semantic_menu_action(
        &self,
        pid: i32,
        index: i64,
        action: &str,
        window_id: Option<u32>,
    ) -> Option<OkResult> {
        self.platform
            .secondary_action_host()
            .map(|host| host.perform_semantic_menu_action(pid, index, action, window_id))
    }

    fn perform_action(&self, pid: i32, handle: u64, action: &str) -> Result<(), PlatformError> {
        let host = self
            .platform
            .secondary_action_host()
            .ok_or(PlatformError::Unavailable)?;
        host.perform_action(pid, SecondaryElementHandle(handle), action)
    }

    fn fresh_snapshot_signature(&self, pid: i32) -> Option<String> {
        let observation = self.platform.observation()?;
        let captured = observation
            .capture_snapshot(&CaptureRequest {
                pid,
                window_id: None,
            })
            .ok()?;
        let snapshot = self.build_snapshot_with(Some(observation), &captured);
        Some(observable_ax_state_signature(&snapshot))
    }

    fn cursor_position(&self) -> Option<ClickPoint> {
        let host = self.platform.drag_paths_host()?;
        let sample = host.cursor_sample()?;
        Some(ClickPoint {
            x: sample.point.x,
            y: sample.point.y,
        })
    }

    fn env_value(&self, key: &str) -> Option<String> {
        self.platform.env_value(key)
    }

    fn sleep(&self, duration: Duration) {
        self.platform.sleep(duration);
    }
}

#[cfg(test)]
mod tests;

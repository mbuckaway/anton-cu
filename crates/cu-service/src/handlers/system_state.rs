// SPDX-License-Identifier: LicenseRef-Proprietary

//! The three system-state subscription handlers at the engine edge.

use std::sync::Arc;

use cu_core::platform::PlatformError;
use cu_core::tools::resolve::resolve_pid;
use cu_core::tools::system_state::{
    FocusState, FrontmostState, Registry, SharedSystemStateObserver, SubscribeArgs,
    SubscriptionOwner, SystemStateError, SystemStateObserver, SystemStateSnapshot,
    SystemStateTarget, ToolResult, subscribe as registry_subscribe, subscribe_from_arguments,
};
use serde_json::{Map, Value};

use super::{HandlerPlatform, SharedSystemStateRegistry};

struct PreparedSubscription {
    args: SubscribeArgs,
    observer: Arc<dyn SystemStateObserver>,
}

/// Handle `subscribe_system_state` for one subscription owner.
#[must_use]
pub fn handle<P: HandlerPlatform>(
    platform: &P,
    arguments: &Map<String, Value>,
    owner: &SubscriptionOwner,
    shared: &SharedSystemStateRegistry,
) -> Value {
    let args = match subscribe_from_arguments(arguments) {
        Ok(args) => args,
        Err(error) => return ToolResult::failure(error).into_value(),
    };
    let target = match known_target(&args) {
        Some(target) => target,
        None => match resolve_target(platform, &args) {
            Ok(target) => target,
            Err(error) => return ToolResult::failure(error).into_value(),
        },
    };
    if let Some(reply) = existing_reply(shared, owner, &target) {
        return reply;
    }
    let prepared = match prepare(platform, target) {
        Ok(prepared) => prepared,
        Err(value) => return value,
    };
    let mut registry = shared.lock();
    subscribe(&prepared, owner, platform, &mut registry)
}

fn known_target(args: &SubscribeArgs) -> Option<SystemStateTarget> {
    match (args.pid, args.app.as_deref()) {
        (None, None) | (None, Some("")) => Some(SystemStateTarget::Frontmost),
        (Some(pid), _) => Some(SystemStateTarget::App { pid }),
        (None, Some(_)) => None,
    }
}

fn existing_reply(
    shared: &SharedSystemStateRegistry,
    owner: &SubscriptionOwner,
    target: &SystemStateTarget,
) -> Option<Value> {
    let registry = shared.lock();
    registry.existing(owner, target).map(|outcome| {
        ToolResult::subscribe_success(outcome.subscription_id, outcome.state).into_value()
    })
}

fn prepare<P: HandlerPlatform>(
    platform: &P,
    target: SystemStateTarget,
) -> Result<PreparedSubscription, Value> {
    let snapshot = snapshot(platform, &target).map_err(platform_failure)?;
    let observer = SharedSystemStateObserver::new(SystemStateSnapshot::default());
    observer.publish_update(snapshot);
    let observer: Arc<dyn SystemStateObserver> = Arc::new(observer);
    let args = match target {
        SystemStateTarget::Frontmost => SubscribeArgs::default(),
        SystemStateTarget::App { pid } => SubscribeArgs {
            app: None,
            pid: Some(pid),
        },
    };
    Ok(PreparedSubscription { args, observer })
}

fn subscribe<P: HandlerPlatform>(
    prepared: &PreparedSubscription,
    owner: &SubscriptionOwner,
    platform: &P,
    registry: &mut Registry,
) -> Value {
    let observer = Arc::clone(&prepared.observer);
    let factory = move |_target: &SystemStateTarget| -> Option<Arc<dyn SystemStateObserver>> {
        Some(Arc::clone(&observer))
    };
    match registry_subscribe(registry, owner, &prepared.args, platform, &factory) {
        Ok(outcome) => {
            ToolResult::subscribe_success(outcome.subscription_id, outcome.state).into_value()
        }
        Err(error) => ToolResult::failure(error).into_value(),
    }
}

fn resolve_target<P: HandlerPlatform>(
    platform: &P,
    args: &SubscribeArgs,
) -> Result<SystemStateTarget, SystemStateError> {
    match resolve_pid(platform, args.pid, args.app.as_deref(), false) {
        Ok(Some(pid)) => Ok(SystemStateTarget::App { pid }),
        Ok(None) | Err(_) => Err(SystemStateError::TargetNotFound),
    }
}

fn snapshot<P: HandlerPlatform>(
    platform: &P,
    target: &SystemStateTarget,
) -> Result<SystemStateSnapshot, PlatformError> {
    let clock = platform.clock().ok_or(PlatformError::Unavailable)?;
    let observed_at = clock.now().as_secs_f64();
    let ax_available = match target {
        SystemStateTarget::Frontmost => false,
        SystemStateTarget::App { .. } => {
            let permissions = platform.permissions().ok_or(PlatformError::Unavailable)?;
            permissions.status().accessibility
        }
    };
    let frontmost_pid = platform.frontmost_pid();
    let frontmost_label = frontmost_pid.and_then(|pid| platform.app_label(pid));
    let frontmost = FrontmostState {
        bundle_id: frontmost_label
            .as_ref()
            .and_then(|label| label.bundle_id.clone()),
        name: frontmost_label
            .as_ref()
            .and_then(|label| label.name.clone()),
        pid: frontmost_pid,
    };
    let focus = match target {
        SystemStateTarget::Frontmost => FocusState::default(),
        SystemStateTarget::App { pid } => {
            let windows = platform.windows()?;
            FocusState {
                app_is_frontmost: frontmost_pid == Some(*pid),
                ax_available,
                focused_element_role: None,
                focused_element_subrole: None,
                focused_window_role: None,
                focused_window_title: None,
                menu_open: false,
                panel_visible: false,
                process_alive: platform.app_label(*pid).is_some(),
                registration_issues: Vec::new(),
                window_count: windows.len(),
            }
        }
    };
    Ok(SystemStateSnapshot {
        focus,
        frontmost,
        latest_reason: None,
        observed_at,
        revision: 0,
    })
}

fn platform_failure(error: PlatformError) -> Value {
    ToolResult {
        ok: false,
        subscription_id: None,
        state: None,
        error: Some(error.to_string()),
        error_code: Some(SystemStateError::ObserverUnavailable.code().to_owned()),
    }
    .into_value()
}

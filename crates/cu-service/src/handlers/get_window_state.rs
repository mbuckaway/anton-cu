// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `get_window_state` handler at the engine edge.

use cu_core::observation::snapshot::store::ObservedSnapshotStore;
use cu_core::platform::PlatformError;
use cu_core::tools::{get_app_state, get_window_state};
use serde_json::{Map, Value};

use super::HandlerPlatform;

/// Decode the arguments, run the adapter and encode the result value.
#[must_use]
pub fn handle<P: HandlerPlatform>(
    platform: &P,
    arguments: &Map<String, Value>,
    snapshots: &mut ObservedSnapshotStore,
) -> Value {
    let args = match get_window_state::from_arguments(arguments) {
        Ok(args) => args,
        Err(error) => return get_app_state::Result::failure(error).into_value(),
    };
    if args.rejects() {
        return get_app_state::Result::failure(get_window_state::ERROR_REQUEST_REQUIRED)
            .into_value();
    }
    let unavailable = get_app_state::Result::failure(PlatformError::Unavailable.to_string());
    let Some(provider) = platform.observation() else {
        return unavailable.into_value();
    };
    let Some(permissions) = platform.permissions() else {
        return unavailable.into_value();
    };
    let Some(clock) = platform.clock() else {
        return unavailable.into_value();
    };
    let capture = platform.capture();
    let context = get_app_state::RunContext {
        apps: platform,
        provider,
        permissions,
        clock,
        store: snapshots,
        capture: capture.as_deref(),
    };
    get_window_state::run(context, &args).into_value()
}

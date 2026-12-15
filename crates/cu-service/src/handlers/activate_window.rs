// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `activate_window` handler at the engine edge.

use cu_core::platform::PlatformError;
use cu_core::tools::activate_window::{self, WindowBindings};
use serde_json::{Map, Value};

use super::HandlerPlatform;

/// Decode the arguments, run the activation and encode the envelope value.
#[must_use]
pub fn handle<P: HandlerPlatform>(
    platform: &P,
    arguments: &Map<String, Value>,
    bindings: &mut WindowBindings,
) -> Value {
    let args = match activate_window::from_arguments(arguments) {
        Ok(args) => args,
        Err(error) => return activate_window::Result::failure(error).into_value(),
    };
    let Some(permissions) = platform.permissions() else {
        return activate_window::Result::failure(PlatformError::Unavailable.to_string())
            .into_value();
    };
    let context = activate_window::RunContext {
        apps: platform,
        permissions,
        bindings,
    };
    activate_window::run(context, &args).into_value()
}

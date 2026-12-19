// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `launch_app` handler at the engine edge.

use cu_core::platform::PlatformError;
use cu_core::tools::launch_app;
use serde_json::{Map, Value};

use super::HandlerPlatform;

/// Decode the arguments, launch the app and encode the envelope value.
#[must_use]
pub fn handle<P: HandlerPlatform>(platform: &P, arguments: &Map<String, Value>) -> Value {
    match launch_app::from_arguments(arguments) {
        Ok(args) => {
            let Some(clock) = platform.clock() else {
                return launch_app::Result::failure(PlatformError::Unavailable.to_string())
                    .into_value();
            };
            launch_app::run(platform, clock, |duration| platform.sleep(duration), &args)
                .into_value()
        }
        Err(error) => launch_app::Result::failure(error).into_value(),
    }
}

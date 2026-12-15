// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `launch_app` handler at the engine edge.

use cu_core::platform::ProcessAndWindows;
use cu_core::tools::launch_app;
use serde_json::{Map, Value};

/// Decode the arguments, launch the app and encode the envelope value.
#[must_use]
pub fn handle(apps: &impl ProcessAndWindows, arguments: &Map<String, Value>) -> Value {
    match launch_app::from_arguments(arguments) {
        Ok(args) => launch_app::run(apps, &args).into_value(),
        Err(error) => launch_app::Result::failure(error).into_value(),
    }
}

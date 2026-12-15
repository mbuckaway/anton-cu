// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `get_window` handler at the engine edge.

use cu_core::platform::ProcessAndWindows;
use cu_core::tools::get_window;
use serde_json::{Map, Value};

/// Decode the arguments, run the window lookup and encode the envelope value.
#[must_use]
pub fn handle(apps: &impl ProcessAndWindows, arguments: &Map<String, Value>) -> Value {
    match get_window::from_arguments(arguments) {
        Ok(args) => get_window::run(apps, &args).into_value(),
        Err(error) => get_window::Result::failure(error).into_value(),
    }
}

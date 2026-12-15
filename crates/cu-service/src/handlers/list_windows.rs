// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `list_windows` handler at the engine edge.

use cu_core::platform::ProcessAndWindows;
use cu_core::tools::list_windows;
use serde_json::{Map, Value};

/// Decode the arguments, run the window listing and encode the envelope value.
#[must_use]
pub fn handle(apps: &impl ProcessAndWindows, arguments: &Map<String, Value>) -> Value {
    match list_windows::from_arguments(arguments) {
        Ok(args) => list_windows::run(apps, &args).into_value(),
        Err(error) => list_windows::Result::failure(error).into_value(),
    }
}

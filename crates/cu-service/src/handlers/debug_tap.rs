// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `debug_tap` handler at the engine edge (RE10 RT97).

use cu_core::input::preflight;
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;
use cu_core::tools::debug_tap::{self as tool, MOUSE_ONLY_ENV};
use cu_core::tools::resolve::resolve_pid;
use serde_json::{Map, Value};

use super::HandlerPlatform;
use super::support::encode_result;

/// The refusal when neither a pid nor a resolvable app is given.
pub const ERROR_PID_OR_APP_REQUIRED: &str = "pid or app required";

/// Handle one `debug_tap` call: decode the arguments, resolve the target pid,
/// select the event mask and start the host tap.
#[must_use]
pub fn handle<P: HandlerPlatform>(platform: &P, arguments: &Map<String, Value>) -> Value {
    let args = match preflight::decode_args::<tool::Args>(arguments) {
        Ok(args) => args,
        Err(failure) => return encode_result(failure.into_result()),
    };
    let pid = match resolve_target_pid(platform, &args) {
        Ok(Some(pid)) => pid,
        Ok(None) => return encode_result(failure(ERROR_PID_OR_APP_REQUIRED)),
        Err(error) => return encode_result(failure(&error.to_string())),
    };
    let mouse_only = platform.env_value(MOUSE_ONLY_ENV).as_deref() == Some("1");
    let mask = tool::debug_tap_mask(mouse_only);
    let Some(host) = platform.debug_tap_host() else {
        return encode_result(failure(&PlatformError::Unavailable.to_string()));
    };
    match host.tap_for_pid(pid, mask, args.seconds) {
        Ok(()) => encode_result(result(true, None)),
        Err(error) => encode_result(failure(&error.to_string())),
    }
}

/// Resolve the optional explicit pid or app selector.
///
/// An explicit pid wins. Otherwise the trimmed app name resolves through the
/// shared running-app lookup with launch allowed; an absent or blank app
/// resolves to `None`.
fn resolve_target_pid<P: HandlerPlatform>(
    platform: &P,
    args: &tool::Args,
) -> Result<Option<i32>, PlatformError> {
    if let Some(pid) = args.pid {
        return Ok(Some(pid));
    }
    let Some(app) = args
        .app
        .as_deref()
        .map(str::trim)
        .filter(|app| !app.is_empty())
    else {
        return Ok(None);
    };
    resolve_pid(platform, None, Some(app), true)
}

fn failure(error: &str) -> OkResult {
    result(false, Some(error.to_owned()))
}

fn result(ok: bool, error: Option<String>) -> OkResult {
    OkResult {
        error_code: None,
        recovery: None,
        ax_error: None,
        ok,
        error,
        editor_write_diagnosis: None,
        selected_text: None,
        occluded: None,
        verified: None,
        verification_required: None,
        effect: None,
        message: None,
        used_backend: None,
        foreground_changed: None,
        user_intervened: None,
        window_id: None,
        window_ready: None,
        reused_existing: None,
    }
}

#[cfg(test)]
mod tests;

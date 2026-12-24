// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `get_window_state` arguments and schema.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub use crate::tools::get_app_state::{Rect, Result, ScreenshotDetail};

use crate::tools::get_app_state::{self, Mode, rect_schema};

/// The lossy decode refusal for `get_window_state`.
pub const ERROR_INVALID_ARGS: &str =
    "invalid window observation arguments; screenshot_detail must be standard or high";

/// The refusal when neither text nor a screenshot is requested.
pub const ERROR_REQUEST_REQUIRED: &str =
    "get_window_state must request include_text, include_screenshot, or both";

/// The refusal when the delegated observation cannot be encoded.
pub const ERROR_ENCODE: &str = "could not encode window state";

/// The decoded arguments of `get_window_state`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Args {
    /// The app name or bundle id filter.
    pub app: Option<String>,
    /// Request a screenshot.
    pub include_screenshot: Option<bool>,
    /// Request AX text.
    pub include_text: Option<bool>,
    /// The process id filter.
    pub pid: Option<i32>,
    /// A window-local capture sub-region.
    pub rect: Option<Rect>,
    /// The window id.
    pub window_id: Option<u32>,
    /// The screenshot detail level.
    pub screenshot_detail: Option<ScreenshotDetail>,
}

impl Args {
    /// Return true when the bug-compatible guard rejects the arguments.
    ///
    /// The source rejects exactly `include_screenshot == Some(false)` with
    /// `include_text != Some(true)`.
    #[must_use]
    pub fn rejects(&self) -> bool {
        self.include_screenshot == Some(false) && self.include_text != Some(true)
    }

    /// Map the window-scoped arguments onto the delegated observation args.
    #[must_use]
    pub fn to_observation_args(&self) -> get_app_state::Args {
        let include_text = self.include_text == Some(true);
        let include_screenshot = self.include_screenshot != Some(false);
        let mode = match (include_text, include_screenshot) {
            (true, true) => Mode::Full,
            (true, false) => Mode::Ax,
            _ => Mode::Image,
        };
        get_app_state::Args {
            app: self.app.clone(),
            pid: self.pid,
            window_id: self.window_id,
            rect: self.rect.clone(),
            screenshot_detail: self.screenshot_detail,
            mode,
            ..get_app_state::Args::default()
        }
    }
}

/// Report one `get_window_state` decode failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgsError {
    /// The arguments did not decode.
    InvalidArguments,
}

impl std::fmt::Display for ArgsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(ERROR_INVALID_ARGS)
    }
}

impl std::error::Error for ArgsError {}

impl From<ArgsError> for String {
    fn from(error: ArgsError) -> Self {
        error.to_string()
    }
}

/// Report one `get_window_state` argument-encoding failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncodeError;

impl std::fmt::Display for EncodeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(ERROR_ENCODE)
    }
}

impl std::error::Error for EncodeError {}

/// Serialize the converted observation args, mirroring the source JSONEncoder step.
///
/// # Errors
///
/// Return [`EncodeError`] when the value cannot be serialized to JSON.
pub(crate) fn encode_observation_args<T: Serialize>(
    value: &T,
) -> std::result::Result<Vec<u8>, EncodeError> {
    serde_json::to_vec(value).map_err(|_| EncodeError)
}

/// Decode the encoded observation args, mirroring the source JSONDecoder step.
///
/// # Errors
///
/// Return [`EncodeError`] when the bytes do not decode to observation args.
pub(crate) fn decode_observation_args(
    bytes: &[u8],
) -> std::result::Result<get_app_state::Args, EncodeError> {
    serde_json::from_slice(bytes).map_err(|_| EncodeError)
}

/// Decode `get_window_state` arguments from a JSON object.
///
/// # Errors
///
/// Return [`ArgsError::InvalidArguments`] when the object does not decode.
pub fn from_arguments(arguments: &Map<String, Value>) -> std::result::Result<Args, ArgsError> {
    crate::tools::decode_arguments(arguments).map_err(|_| ArgsError::InvalidArguments)
}

/// Run the pure window-state adapter over the observation engine.
#[must_use]
pub fn run(context: get_app_state::RunContext<'_>, args: &Args) -> Result {
    run_with_encoder(context, args, encode_observation_args)
}

/// Run the adapter with an injected encoder seam for unit tests.
///
/// The encoded bytes are decoded back into observation args and the decoded
/// value drives the delegated observation, mirroring the source encoder and
/// decoder round trip.
pub(crate) fn run_with_encoder<F>(
    context: get_app_state::RunContext<'_>,
    args: &Args,
    encoder: F,
) -> Result
where
    F: FnOnce(&get_app_state::Args) -> std::result::Result<Vec<u8>, EncodeError>,
{
    if args.rejects() {
        return Result::failure(ERROR_REQUEST_REQUIRED);
    }
    let converted = args.to_observation_args();
    let Ok(encoded) = encoder(&converted) else {
        return Result::failure(ERROR_ENCODE);
    };
    let Ok(decoded) = decode_observation_args(&encoded) else {
        return Result::failure(ERROR_ENCODE);
    };
    get_app_state::run(context, decoded)
}

/// Return the `get_window_state` input schema without description prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "app": {"type": "string"},
            "include_screenshot": {"type": "boolean"},
            "include_text": {"type": "boolean"},
            "pid": {"type": "integer"},
            "rect": rect_schema(),
            "window_id": {"type": "integer"},
            "screenshot_detail": {
                "type": "string",
                "enum": ["standard", "high"]
            }
        },
        "type": "object"
    })
}

#[cfg(test)]
mod tests;

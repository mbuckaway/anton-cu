// SPDX-License-Identifier: LicenseRef-Proprietary

//! The result envelope and its attachments.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::json::{RpcId, WireError, WireKeys};
#[cfg(test)]
pub(crate) use crate::attachment::decode_base64;
pub use crate::attachment::{Attachment, encode_base64, per_window, top_level};

/// Return the default success flag.
const fn default_ok() -> bool {
    true
}

/// The top-level image payload key.
const IMAGE_B64: &str = WireKeys::IMAGE_B64;

/// The per-window screenshot array key.
const SCREENSHOTS: &str = WireKeys::SCREENSHOTS;

/// The 0.7.10 error code for an over-limit response.
const ERROR_CODE_TOO_LARGE: &str = "response_too_large";

/// The 0.7.10 300-byte error text for an over-limit response.
const ERROR_TOO_LARGE: &str = "runtime response exceeds the frame limit; no result payload was delivered. The tool may already have executed. Re-observe read-only with mode:'ax', offset:0 for get_app_state, or use a smaller rect/ax_filter; request mode:'image' separately if a screenshot is needed. Do not blindly repeat an action.";

/// The result envelope.
///
/// The key set is `{id, ok, request_id, session_id, value, attachments}` plus
/// `error`, `error_code` and `meta` when present. `ok` defaults to true on
/// read, and every absent optional is omitted on write (`DESIGN.md` §6.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResultEnvelope {
    /// The echoed request id.
    #[serde(rename = "id", default)]
    pub id: RpcId,
    /// The success flag.
    #[serde(rename = "ok", default = "default_ok")]
    pub ok: bool,
    /// The tool request id.
    #[serde(
        rename = "request_id",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub request_id: Option<String>,
    /// The session id.
    #[serde(
        rename = "session_id",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub session_id: Option<String>,
    /// The tool result value.
    #[serde(rename = "value", default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    /// The result attachments.
    #[serde(rename = "attachments", default)]
    pub attachments: Vec<Attachment>,
    /// The failure message.
    #[serde(rename = "error", default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The failure code.
    #[serde(
        rename = "error_code",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub error_code: Option<String>,
    /// Optional result metadata.
    #[serde(rename = "meta", default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<serde_json::Map<String, Value>>,
}

/// The outcome of encoding an envelope under the response cap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrepareOutcome {
    /// The encoded body fits the limit.
    Body {
        /// The compact JSON body.
        body: Vec<u8>,
        /// Whether the over-limit fallback replaced the original payload.
        ///
        /// The dispatch layer may ignore it; it stays public so callers and
        /// tests can distinguish a fallback reply from a normal one.
        discarded: bool,
    },
    /// The response cannot fit the limit; close without sending a frame.
    Close,
}

impl ResultEnvelope {
    /// Build a successful envelope for `id`, with no optionals.
    #[must_use]
    pub fn new(id: RpcId) -> Self {
        Self {
            id,
            ok: true,
            request_id: None,
            session_id: None,
            value: None,
            attachments: Vec::new(),
            error: None,
            error_code: None,
            meta: None,
        }
    }

    /// Build the envelope for a tool result value.
    ///
    /// Take `ok` from the value when it is a boolean, and promote `error` and
    /// `error_code` only when they are strings. Move the top-level
    /// `image_b64` and `screenshots` payloads into `attachments`. The
    /// connection layer fills `request_id` and `session_id` before it sends
    /// the envelope.
    #[must_use]
    pub fn from_value(id: RpcId, value: Value) -> Self {
        let mut envelope = Self::new(id);
        envelope.ok = value
            .get(WireKeys::OK)
            .and_then(Value::as_bool)
            .unwrap_or(true);
        envelope.error = promoted(&value, WireKeys::ERROR);
        envelope.error_code = promoted(&value, WireKeys::ERROR_CODE);
        let mut value = value;
        if let Value::Object(map) = &mut value {
            if let Some(Value::Array(items)) = map.remove(WireKeys::ATTACHMENTS) {
                if let Ok(parsed) = serde_json::from_value::<Vec<Attachment>>(Value::Array(items)) {
                    envelope.attachments.extend(parsed);
                }
            }
        }
        envelope.value = Some(value);
        envelope.hydrate();
        envelope
    }

    /// Move `image_b64` and `screenshots` payloads into `attachments`.
    ///
    /// Remove each `image_b64` key before base64 decoding; an invalid or
    /// non-string payload adds no attachment. Each valid payload becomes an
    /// attachment with the original base64 string and the SHA-256 digest of
    /// the decoded bytes (RD-12). Drop a screenshot whose `id` equals the
    /// top-level `screenshot_id`, and preserve elements without `image_b64`.
    pub fn hydrate(&mut self) {
        let Self {
            value, attachments, ..
        } = self;
        let Some(Value::Object(map)) = value.as_mut() else {
            return;
        };
        let raw_top_id = crate::attachment::top_level_id(map);
        if let Some(Value::String(data_base64)) = map.remove(IMAGE_B64) {
            if let Some(attachment) = top_level(&data_base64, raw_top_id.as_deref()) {
                attachments.push(attachment);
            }
        }
        hydrate_screenshots(map, raw_top_id.as_deref(), attachments);
    }

    /// Encode the envelope as a JSON body.
    ///
    /// # Errors
    ///
    /// Return the `serde_json` error when the envelope cannot be encoded.
    pub fn to_body(&self) -> serde_json::Result<Vec<u8>> {
        serde_json::to_vec(self)
    }

    /// Decode a result envelope from a JSON body.
    ///
    /// # Errors
    ///
    /// Return `WireError::InvalidJson` for malformed JSON,
    /// `WireError::NotAnObject` for a non-object body, and
    /// `WireError::InvalidEnvelope` for a field of the wrong type.
    pub fn from_body(body: &[u8]) -> Result<Self, WireError> {
        let value: Value = serde_json::from_slice(body).map_err(|_| WireError::InvalidJson)?;
        if !value.is_object() {
            return Err(WireError::NotAnObject);
        }
        serde_json::from_value(value).map_err(|_| WireError::InvalidEnvelope)
    }
}

/// Encode an envelope under `limit` bytes (the 8 MiB response cap).
///
/// Hydrate the envelope first with [`ResultEnvelope::from_value`] or
/// [`ResultEnvelope::hydrate`] so `image_b64` is removed and decoded before
/// sizing. An over-limit envelope is replaced by the 0.7.10 fallback
/// `{ok:false, error_code:"response_too_large", error:<300-byte text>}` merged
/// with the original `id`, `request_id` and `session_id`. Return `Close` when
/// the fallback still exceeds `limit` or encoding fails.
#[must_use]
pub fn prepare(envelope: &ResultEnvelope, limit: usize) -> PrepareOutcome {
    let body = match envelope.to_body() {
        Ok(body) => body,
        Err(_) => return PrepareOutcome::Close,
    };
    if body.len() <= limit {
        return PrepareOutcome::Body {
            body,
            discarded: false,
        };
    }
    let fallback = fallback_body(envelope);
    if fallback.len() <= limit {
        PrepareOutcome::Body {
            body: fallback,
            discarded: true,
        }
    } else {
        PrepareOutcome::Close
    }
}

/// Encode the over-limit fallback with the original routing ids.
fn fallback_body(envelope: &ResultEnvelope) -> Vec<u8> {
    let mut object = Map::new();
    object.insert(
        WireKeys::ID.to_owned(),
        serde_json::to_value(&envelope.id).unwrap_or(Value::Null),
    );
    if let Some(request_id) = &envelope.request_id {
        object.insert(
            WireKeys::REQUEST_ID.to_owned(),
            Value::String(request_id.clone()),
        );
    }
    if let Some(session_id) = &envelope.session_id {
        object.insert(
            WireKeys::SESSION_ID.to_owned(),
            Value::String(session_id.clone()),
        );
    }
    object.insert(WireKeys::OK.to_owned(), Value::Bool(false));
    object.insert(
        WireKeys::ERROR_CODE.to_owned(),
        Value::String(ERROR_CODE_TOO_LARGE.to_owned()),
    );
    object.insert(
        WireKeys::ERROR.to_owned(),
        Value::String(ERROR_TOO_LARGE.to_owned()),
    );
    serde_json::to_vec(&Value::Object(object)).unwrap_or_default()
}

/// Hydrate each `screenshots` element that carries a valid `image_b64`.
fn hydrate_screenshots(
    map: &mut Map<String, Value>,
    raw_top_id: Option<&str>,
    attachments: &mut Vec<Attachment>,
) {
    let Some(Value::Array(elements)) = map.get_mut(SCREENSHOTS) else {
        return;
    };
    if !elements.iter().all(Value::is_object) {
        return;
    }
    for (index, object) in elements
        .iter_mut()
        .filter_map(Value::as_object_mut)
        .enumerate()
    {
        let Some(Value::String(data_base64)) = object.remove(IMAGE_B64) else {
            continue;
        };
        let element_id = object
            .get(WireKeys::ID)
            .and_then(Value::as_str)
            .map(str::to_owned);
        let window = object.get(WireKeys::WINDOW_ID).and_then(Value::as_i64);
        if let Some(attachment) = per_window(
            &data_base64,
            element_id.as_deref(),
            window,
            index,
            raw_top_id,
        ) {
            attachments.push(attachment);
        }
    }
}

/// Read `key` from `value` and return it only when it is a string.
fn promoted(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

#[cfg(test)]
mod tests;

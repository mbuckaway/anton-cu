// SPDX-License-Identifier: LicenseRef-Proprietary

//! The result envelope and its attachments.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::json::{RpcId, WireError, WireKeys};

/// Return the default success flag.
const fn default_ok() -> bool {
    true
}

/// One tool result attachment.
///
/// `sha256` is always populated (`DESIGN.md` §6.3; RD-12); `window_id` is
/// omitted when absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    /// The attachment id.
    #[serde(rename = "id")]
    pub id: String,
    /// The screenshot the attachment belongs to.
    #[serde(rename = "screenshot_id")]
    pub screenshot_id: String,
    /// The window the attachment belongs to, when known.
    #[serde(rename = "window_id", default, skip_serializing_if = "Option::is_none")]
    pub window_id: Option<String>,
    /// The media type of the decoded bytes.
    #[serde(rename = "mime_type")]
    pub mime_type: String,
    /// The decoded byte length.
    #[serde(rename = "byte_length")]
    pub byte_length: u64,
    /// The base64 payload.
    #[serde(rename = "data_base64")]
    pub data_base64: String,
    /// The hash of the decoded bytes.
    #[serde(rename = "sha256")]
    pub sha256: String,
}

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
    /// `error_code` only when they are strings. The connection layer fills
    /// `request_id` and `session_id` before it sends the envelope.
    #[must_use]
    pub fn from_value(id: RpcId, value: Value) -> Self {
        let mut envelope = Self::new(id);
        envelope.ok = value
            .get(WireKeys::OK)
            .and_then(Value::as_bool)
            .unwrap_or(true);
        envelope.error = promoted(&value, WireKeys::ERROR);
        envelope.error_code = promoted(&value, WireKeys::ERROR_CODE);
        envelope.value = Some(value);
        envelope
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

/// Read `key` from `value` and return it only when it is a string.
fn promoted(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

#[cfg(test)]
mod tests;

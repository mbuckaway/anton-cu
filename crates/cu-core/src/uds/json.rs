// SPDX-License-Identifier: LicenseRef-Proprietary

//! The wire keys, the preserved request id and the message types.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Number, Value};

/// The wire key of each result-envelope, attachment and message field.
///
/// The keys are explicit. `DESIGN.md` §6.1 freezes snake_case, and the wire
/// never takes a key from a Rust field name (RD-5A).
pub struct WireKeys;

impl WireKeys {
    /// The echoed request id.
    pub const ID: &str = "id";
    /// The success flag.
    pub const OK: &str = "ok";
    /// The tool request id.
    pub const REQUEST_ID: &str = "request_id";
    /// The session id.
    pub const SESSION_ID: &str = "session_id";
    /// The tool result value.
    pub const VALUE: &str = "value";
    /// The attachment list.
    pub const ATTACHMENTS: &str = "attachments";
    /// The failure message.
    pub const ERROR: &str = "error";
    /// The failure code.
    pub const ERROR_CODE: &str = "error_code";
    /// The optional result metadata.
    pub const META: &str = "meta";
    /// The message type.
    pub const TYPE: &str = "type";
    /// The attachment screenshot id.
    pub const SCREENSHOT_ID: &str = "screenshot_id";
    /// The attachment window id.
    pub const WINDOW_ID: &str = "window_id";
    /// The attachment media type.
    pub const MIME_TYPE: &str = "mime_type";
    /// The attachment byte length.
    pub const BYTE_LENGTH: &str = "byte_length";
    /// The attachment base64 payload.
    pub const DATA_BASE64: &str = "data_base64";
    /// The attachment payload hash.
    pub const SHA256: &str = "sha256";
}

/// Convert a lower camelCase identifier to its snake_case wire key.
///
/// A run of capitals stays together, so `requestID` becomes `request_id`
/// rather than `request_i_d`.
#[must_use]
pub fn snake_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    let mut previous_is_lower = false;
    for (index, character) in name.chars().enumerate() {
        if character.is_ascii_uppercase() {
            if index > 0 && previous_is_lower {
                out.push('_');
            }
            out.push(character.to_ascii_lowercase());
            previous_is_lower = false;
        } else {
            out.push(character);
            previous_is_lower = character.is_ascii_lowercase() || character.is_ascii_digit();
        }
    }
    out
}

/// A request id that keeps its JSON wire type.
///
/// The reply echoes the id exactly as received: a number stays a number, a
/// string stays a string, and JSON null stays null (protocol rule 5).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum RpcId {
    /// A JSON number.
    Number(Number),
    /// A JSON string.
    String(String),
    /// JSON null.
    #[default]
    Null,
}

impl Serialize for RpcId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::Number(number) => number.serialize(serializer),
            Self::String(text) => serializer.serialize_str(text),
            Self::Null => serializer.serialize_none(),
        }
    }
}

impl<'de> Deserialize<'de> for RpcId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Value::deserialize(deserializer)?;
        match value {
            Value::Number(number) => Ok(Self::Number(number)),
            Value::String(text) => Ok(Self::String(text)),
            Value::Null => Ok(Self::Null),
            _ => Err(serde::de::Error::custom(
                "the request id is not a number, a string or null",
            )),
        }
    }
}

/// One of the four version-1 message types.
///
/// `admin` is a later control-plane type that lands in RE5, so this version-1
/// list stays at four.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    /// The handshake request and reply.
    Hello,
    /// The menu-owner cell finish.
    FinishCell,
    /// The request cancellation.
    Cancel,
    /// The tool invocation.
    Invoke,
}

impl MessageKind {
    /// The message types in the order the protocol artifact lists them.
    pub const ALL: [Self; 4] = [Self::Hello, Self::FinishCell, Self::Cancel, Self::Invoke];

    /// Return the wire name of the message type.
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Hello => "hello",
            Self::FinishCell => "finish_cell",
            Self::Cancel => "cancel",
            Self::Invoke => "invoke",
        }
    }

    /// Read the `type` field of a JSON message body.
    ///
    /// # Errors
    ///
    /// Return `WireError::NotAnObject` for a non-object body,
    /// `WireError::MissingType` when `type` is absent, `WireError::TypeNotString`
    /// when it is not a string, and `WireError::UnknownType` when it names no
    /// version-1 message.
    pub fn from_body(body: &Value) -> Result<Self, WireError> {
        let object = body.as_object().ok_or(WireError::NotAnObject)?;
        let kind = object.get(WireKeys::TYPE).ok_or(WireError::MissingType)?;
        let name = kind.as_str().ok_or(WireError::TypeNotString)?;
        Self::ALL
            .into_iter()
            .find(|known| known.as_str() == name)
            .ok_or(WireError::UnknownType)
    }
}

/// A typed wire-decoding failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireError {
    /// The body was not a JSON object.
    NotAnObject,
    /// The body was not valid JSON.
    InvalidJson,
    /// The message carried no `type` field.
    MissingType,
    /// The `type` field was not a string.
    TypeNotString,
    /// The `type` field named no version-1 message.
    UnknownType,
    /// The envelope carried a field of the wrong type.
    InvalidEnvelope,
}

impl fmt::Display for WireError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::NotAnObject => "the body is not a JSON object",
            Self::InvalidJson => "the body is not valid JSON",
            Self::MissingType => "the message has no type field",
            Self::TypeNotString => "the message type is not a string",
            Self::UnknownType => "the message type is not a version-1 type",
            Self::InvalidEnvelope => "the envelope has the wrong field type",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for WireError {}

#[cfg(test)]
mod tests;

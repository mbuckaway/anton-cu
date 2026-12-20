// SPDX-License-Identifier: LicenseRef-Proprietary

//! The envelope rules, the message-type gate and the eight-code error vocabulary.
//!
//! The envelope must be a JSON object with a string `type`. `id` is optional
//! and defaults to JSON null. Parse failures, non-objects and `{}` close with
//! no reply. The four source types are `hello`, `finish_cell`, `cancel` and
//! `invoke`; the target adds `admin` without changing them (`D-14`).

use std::fmt;

use serde_json::{Map, Value};

use super::json::{RpcId, WireKeys};

/// The four version-1 source message types, in protocol order.
pub const SOURCE_MESSAGE_TYPES: [&str; 4] = ["hello", "finish_cell", "cancel", "invoke"];

/// The additive admin message type (`D-14`).
pub const ADMIN_MESSAGE_TYPE: &str = "admin";

/// The eight frozen error codes of the handshake vocabulary.
pub const ERROR_CODES: [&str; 8] = [
    "unauthorized",
    "invalid_request",
    "invalid_menu_owner",
    "duplicate_request",
    "request_not_found",
    "deadline_exceeded",
    "approval_required",
    "cancelled",
];

/// The extra over-limit error code, outside the eight-code list.
pub const RESPONSE_TOO_LARGE: &str = "response_too_large";

/// The message that a pre-authentication non-hello request receives.
pub const ERROR_HELLO_REQUIRED: &str = "hello required";

/// The message that an unknown message type receives.
pub const ERROR_ADMISSION: &str = "hello, matching session_id, and supported method required";

/// The message that any protocol, version or token refusal receives.
pub const ERROR_HANDSHAKE: &str = "invalid runtime protocol, version, or token";

/// The message that a duplicate request id receives.
pub const ERROR_DUPLICATE: &str = "request_id is already in flight";

/// The message that an empty request id receives.
pub const ERROR_REQUEST_ID: &str = "request_id must be a non-empty string";

/// The message that a session mismatch receives.
pub const ERROR_SESSION: &str = "session_id does not match";

/// The message that an unknown method receives.
pub const ERROR_METHOD: &str = "unsupported method";

/// The message that an absent or non-positive deadline receives.
pub const ERROR_DEADLINE: &str = "deadline_ms must be a positive integer";

/// The message that non-object arguments receive.
pub const ERROR_ARGUMENTS: &str = "arguments must be an object";

/// The message that an absent or invalid approval token receives.
pub const ERROR_APPROVAL: &str = "approval_token is invalid or missing";

/// A typed protocol refusal with its version-1 error code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtocolError {
    code: &'static str,
    message: String,
}

impl ProtocolError {
    /// Build an `unauthorized` refusal.
    #[must_use]
    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self {
            code: "unauthorized",
            message: message.into(),
        }
    }

    /// Build an `invalid_request` refusal.
    #[must_use]
    pub fn invalid_request(message: impl Into<String>) -> Self {
        Self {
            code: "invalid_request",
            message: message.into(),
        }
    }

    /// Build an `invalid_menu_owner` refusal.
    #[must_use]
    pub fn invalid_menu_owner(message: impl Into<String>) -> Self {
        Self {
            code: "invalid_menu_owner",
            message: message.into(),
        }
    }

    /// Build a `duplicate_request` refusal.
    #[must_use]
    pub fn duplicate_request(message: impl Into<String>) -> Self {
        Self {
            code: "duplicate_request",
            message: message.into(),
        }
    }

    /// Build a `request_not_found` refusal.
    #[must_use]
    pub fn request_not_found(message: impl Into<String>) -> Self {
        Self {
            code: "request_not_found",
            message: message.into(),
        }
    }

    /// Build a `deadline_exceeded` refusal.
    #[must_use]
    pub fn deadline_exceeded(message: impl Into<String>) -> Self {
        Self {
            code: "deadline_exceeded",
            message: message.into(),
        }
    }

    /// Build an `approval_required` refusal.
    #[must_use]
    pub fn approval_required(message: impl Into<String>) -> Self {
        Self {
            code: "approval_required",
            message: message.into(),
        }
    }

    /// Build a `cancelled` refusal.
    #[must_use]
    pub fn cancelled(message: impl Into<String>) -> Self {
        Self {
            code: "cancelled",
            message: message.into(),
        }
    }

    /// Build a `desktop_access_denied` refusal.
    #[must_use]
    pub fn desktop_access_denied(message: impl Into<String>) -> Self {
        Self {
            code: "desktop_access_denied",
            message: message.into(),
        }
    }

    /// Return the version-1 error code.
    #[must_use]
    pub fn code(&self) -> &'static str {
        self.code
    }

    /// Return the human-readable message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code(), self.message())
    }
}

impl std::error::Error for ProtocolError {}

/// One parsed wire envelope.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedEnvelope {
    /// The wire `type` string.
    pub kind: String,
    /// The echoed request id, defaulting to JSON null.
    pub id: RpcId,
    /// The full request object, including unknown fields.
    pub object: Map<String, Value>,
}

/// A typed envelope refusal; every variant closes the connection.
#[derive(Debug, Clone, PartialEq)]
pub enum EnvelopeError {
    /// Close with no reply.
    CloseNoReply,
    /// Reply `unauthorized` with the carried id and close.
    Unauthorized {
        /// The echoed request id.
        id: RpcId,
        /// The exact error message.
        message: &'static str,
    },
    /// Reply `invalid_request` with the carried id and close.
    InvalidRequest {
        /// The echoed request id.
        id: RpcId,
        /// The exact error message.
        message: &'static str,
    },
}

impl EnvelopeError {
    /// Return the echoed id, when the refusal carries one.
    #[must_use]
    pub fn id(&self) -> Option<&RpcId> {
        match self {
            Self::CloseNoReply => None,
            Self::Unauthorized { id, .. } | Self::InvalidRequest { id, .. } => Some(id),
        }
    }

    /// Return the protocol error to reply, when the refusal carries one.
    #[must_use]
    pub fn protocol_error(&self) -> Option<ProtocolError> {
        match self {
            Self::CloseNoReply => None,
            Self::Unauthorized { message, .. } => Some(ProtocolError::unauthorized(*message)),
            Self::InvalidRequest { message, .. } => Some(ProtocolError::invalid_request(*message)),
        }
    }
}

impl fmt::Display for EnvelopeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CloseNoReply => formatter.write_str("the envelope closes without a reply"),
            Self::Unauthorized { message, .. } | Self::InvalidRequest { message, .. } => {
                formatter.write_str(message)
            }
        }
    }
}

impl std::error::Error for EnvelopeError {}

/// Parse one frame body and apply the envelope and message-type rules.
///
/// # Errors
///
/// Return `EnvelopeError::CloseNoReply` for invalid JSON, a non-object, a
/// missing or non-string `type`, or an empty object; `EnvelopeError::Unauthorized`
/// for a pre-authentication non-hello message; and
/// `EnvelopeError::InvalidRequest` for an unknown message type.
pub fn parse_envelope(body: &[u8], authenticated: bool) -> Result<ParsedEnvelope, EnvelopeError> {
    let value: Value = serde_json::from_slice(body).map_err(|_| EnvelopeError::CloseNoReply)?;
    let Value::Object(object) = value else {
        return Err(EnvelopeError::CloseNoReply);
    };
    let Some(kind) = object.get(WireKeys::TYPE).and_then(Value::as_str) else {
        return Err(EnvelopeError::CloseNoReply);
    };
    let id = rpc_id(&object);
    if kind == "hello" {
        return Ok(ParsedEnvelope {
            kind: kind.to_owned(),
            id,
            object,
        });
    }
    let known = SOURCE_MESSAGE_TYPES.contains(&kind) || kind == ADMIN_MESSAGE_TYPE;
    if !known {
        return Err(EnvelopeError::InvalidRequest {
            id,
            message: ERROR_ADMISSION,
        });
    }
    if !authenticated {
        return Err(EnvelopeError::Unauthorized {
            id,
            message: ERROR_HELLO_REQUIRED,
        });
    }
    Ok(ParsedEnvelope {
        kind: kind.to_owned(),
        id,
        object,
    })
}

/// Read the optional UUID field `key`.
///
/// # Errors
///
/// Return `invalid_request` with `<key> must be a UUID` when the field is
/// present and is not a UUID string.
pub fn optional_uuid(
    object: &Map<String, Value>,
    key: &str,
) -> Result<Option<String>, ProtocolError> {
    match object.get(key) {
        None => Ok(None),
        Some(Value::String(text)) if crate::uds::is_uuid(text) => Ok(Some(text.clone())),
        Some(_) => Err(ProtocolError::invalid_request(format!(
            "{key} must be a UUID"
        ))),
    }
}

/// Read the request id, preserving its JSON type, or default to null.
fn rpc_id(object: &Map<String, Value>) -> RpcId {
    match object.get(WireKeys::ID) {
        Some(Value::Number(number)) => RpcId::Number(number.clone()),
        Some(Value::String(text)) => RpcId::String(text.clone()),
        _ => RpcId::Null,
    }
}

#[cfg(test)]
mod tests;

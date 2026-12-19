// SPDX-License-Identifier: LicenseRef-Proprietary

//! The wire keys, the preserved request id and the message types.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Number, Value};

pub mod wire_keys_golden;

/// The wire key of each result-envelope, attachment and message field.
///
/// The keys are explicit. `DESIGN.md` §6.1 freezes snake_case, and the wire
/// never takes a key from a Rust field name (RD-5A). The generated golden
/// in [`wire_keys_golden`] is the single mapping table.
pub struct WireKeys;

impl WireKeys {
    /// Each protocol message field as `(message, source, wire)`.
    pub const MESSAGE_FIELDS: &[(&str, &str, &str)] = wire_keys_golden::MESSAGE_FIELDS;
    /// The wire capability keys observed in the artifact.
    pub const CAPABILITY_KEYS: &[&str] = wire_keys_golden::CAPABILITY_KEYS;
    /// The `hello` reply wire fields observed in the artifact.
    pub const HANDSHAKE_REPLY_FIELDS: &[&str] = wire_keys_golden::HANDSHAKE_REPLY_FIELDS;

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
    /// The protocol name field.
    pub const PROTOCOL: &str = "protocol";
    /// The protocol name field on the legacy Swift types.
    pub const PROTOCOL_NAME: &str = "protocol_name";
    /// The protocol versions field.
    pub const VERSIONS: &str = "versions";
    /// The client name field.
    pub const CLIENT_NAME: &str = "client_name";
    /// The client version field.
    pub const CLIENT_VERSION: &str = "client_version";
    /// The protocol version field.
    pub const VERSION: &str = "version";
    /// The runtime version field.
    pub const RUNTIME_VERSION: &str = "runtime_version";
    /// The method field.
    pub const METHOD: &str = "method";
    /// The arguments field.
    pub const ARGUMENTS: &str = "arguments";
    /// The deadline field.
    pub const DEADLINE_MS: &str = "deadline_ms";
    /// The approval token field.
    pub const APPROVAL_TOKEN: &str = "approval_token";
    /// The input mode capability field.
    pub const INPUT_MODE: &str = "input_mode";
    /// The real-pointer capability field.
    pub const MOVES_REAL_POINTER: &str = "moves_real_pointer";
    /// The foreground requirement capability field.
    pub const FOREGROUND_REQUIRED: &str = "foreground_required";
    /// The foreground fallback capability field.
    pub const FOREGROUND_FALLBACK_SUPPORTED: &str = "foreground_fallback_supported";
    /// The state-diff capability field.
    pub const SUPPORTS_STATE_DIFF: &str = "supports_state_diff";
    /// The cancellation capability field.
    pub const SUPPORTS_CANCELLATION: &str = "supports_cancellation";
    /// The attachments capability field.
    pub const SUPPORTS_ATTACHMENTS: &str = "supports_attachments";
    /// The observation-contexts capability field.
    pub const SUPPORTS_OBSERVATION_CONTEXTS: &str = "supports_observation_contexts";
    /// The snapshot-binding capability field.
    pub const SUPPORTS_SNAPSHOT_BINDING: &str = "supports_snapshot_binding";
    /// The observation context field.
    pub const OBSERVATION_CONTEXT: &str = "observation_context";
    /// The methods field.
    pub const METHODS: &str = "methods";
    /// The capabilities field.
    pub const CAPABILITIES: &str = "capabilities";
    /// The context menu owner field.
    pub const CONTEXT_MENU_OWNER: &str = "context_menu_owner";
    /// The preserve context menu field.
    pub const PRESERVE_CONTEXT_MENU: &str = "preserve_context_menu";
    /// The service identity field.
    pub const SERVICE_IDENTITY: &str = "service_identity";
    /// The admin version field.
    pub const ADMIN_VERSION: &str = "admin_version";
    /// The admin op field.
    pub const OP: &str = "op";
    /// The admin args field.
    pub const ARGS: &str = "args";
    /// The diagnostics stage field.
    pub const STAGE: &str = "stage";
    /// The diagnostics queue timing field.
    pub const QUEUE_MS: &str = "queue_ms";
    /// The diagnostics permission timing field.
    pub const PERMISSION_MS: &str = "permission_ms";
    /// The diagnostics accessibility timing field.
    pub const AX_MS: &str = "ax_ms";
    /// The diagnostics capture timing field.
    pub const CAPTURE_MS: &str = "capture_ms";
    /// The top-level image payload key.
    pub const IMAGE_B64: &str = "image_b64";
    /// The per-window screenshot array key.
    pub const SCREENSHOTS: &str = "screenshots";

    /// Return the wire key for an artifact source field.
    #[must_use]
    pub fn for_source(source: &str) -> Option<&'static str> {
        Self::MESSAGE_FIELDS
            .iter()
            .find(|(_, field, _)| *field == source)
            .map(|(_, _, wire)| *wire)
    }

    /// Return the wire key for `field` on `message`.
    #[must_use]
    pub fn for_message(message: &str, field: &str) -> Option<&'static str> {
        Self::MESSAGE_FIELDS
            .iter()
            .find(|(name, source, _)| *name == message && *source == field)
            .map(|(_, _, wire)| *wire)
    }
}

/// The header of the generated wire-key golden source.
const GOLDEN_HEADER: &str = "\
// SPDX-License-Identifier: LicenseRef-Proprietary

// @generated from artifacts/kimicu-uds-protocol.json; do not edit by hand.

//! Golden wire-key mapping generated from the committed protocol artifact.

/// Each protocol message field as `(message, source, wire)`.
#[rustfmt::skip]
";

/// Generate the wire-key golden source from the committed protocol artifact.
///
/// # Errors
///
/// Return `WireError::InvalidArtifact` when the artifact lacks `messages`,
/// `wireCapabilities` or `handshake.replyFields`, or carries a malformed
/// message or reply field.
pub fn generate_wire_key_golden(artifact: &Value) -> Result<String, WireError> {
    let messages = artifact
        .get("messages")
        .and_then(Value::as_object)
        .ok_or(WireError::InvalidArtifact)?;
    let capabilities = artifact
        .get("wireCapabilities")
        .and_then(Value::as_object)
        .ok_or(WireError::InvalidArtifact)?;
    let reply_fields = artifact
        .get("handshake")
        .and_then(|handshake| handshake.get("replyFields"))
        .and_then(Value::as_array)
        .ok_or(WireError::InvalidArtifact)?;

    let mut out = String::from(GOLDEN_HEADER);
    out.push_str("pub const MESSAGE_FIELDS: &[(&str, &str, &str)] = &[\n");
    let mut message_names: Vec<&str> = messages.keys().map(String::as_str).collect();
    message_names.sort_unstable();
    for message in message_names {
        let fields = messages
            .get(message)
            .and_then(Value::as_object)
            .ok_or(WireError::InvalidArtifact)?;
        let mut field_names: Vec<&str> = fields.keys().map(String::as_str).collect();
        field_names.sort_unstable();
        for field in field_names {
            let wire = snake_case(field);
            out.push_str(&format!("    ({message:?}, {field:?}, {wire:?}),\n"));
        }
    }
    out.push_str("];\n\n/// The wire capability keys observed in the protocol artifact.\n");
    out.push_str("#[rustfmt::skip]\n");
    out.push_str("pub const CAPABILITY_KEYS: &[&str] = &[\n");
    let mut capability_names: Vec<&str> = capabilities.keys().map(String::as_str).collect();
    capability_names.sort_unstable();
    for key in capability_names {
        out.push_str(&format!("    {key:?},\n"));
    }
    out.push_str("];\n\n/// The `hello` reply wire fields observed in the protocol artifact.\n");
    out.push_str("#[rustfmt::skip]\n");
    out.push_str("pub const HANDSHAKE_REPLY_FIELDS: &[&str] = &[\n");
    for field in reply_fields {
        let name = field.as_str().ok_or(WireError::InvalidArtifact)?;
        out.push_str(&format!("    {:?},\n", name.trim_end_matches('?')));
    }
    out.push_str("];\n");
    Ok(out)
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
    /// The protocol artifact is malformed.
    InvalidArtifact,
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
            Self::InvalidArtifact => "the protocol artifact is malformed",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for WireError {}

#[cfg(test)]
mod tests;

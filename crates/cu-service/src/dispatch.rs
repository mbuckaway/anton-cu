// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `hello` handshake, the `invoke` admission and the `list_apps` handler.
//!
//! The gate order is pinned (`PARITY.md` `uds09`, `uds15`): protocol, version,
//! token, optional UUID fields for `hello`; request id, session, method,
//! duplicate guard, positive deadline and arguments for `invoke`. The first
//! three gates share the oracle's single refusal
//! (`fixtures/kimicu-0.7.10/uds/hello-token-compare.json`).

use std::collections::HashSet;
use std::fmt;

use cu_core::platform::AppLister;
use cu_core::uds::handshake::secure_eq;
use cu_core::uds::json::WireKeys;
use cu_core::uds::response::ResultEnvelope;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::server::ServerInfo;

/// The protocol name of the version-1 wire.
pub const PROTOCOL: &str = "ANTON-CU-UDS-1";

/// The protocol version of the version-1 wire.
pub const VERSION: u32 = 1;

/// The 21 tool names in the artifact's enum order.
pub const METHODS: [&str; 21] = [
    "list_apps",
    "list_windows",
    "get_window",
    "launch_app",
    "get_app_state",
    "get_window_state",
    "activate_window",
    "click",
    "type_text",
    "press_key",
    "scroll",
    "set_value",
    "perform_secondary_action",
    "select_text",
    "drag",
    "paste",
    "drag_paths",
    "debug_tap",
    "subscribe_system_state",
    "get_system_state",
    "unsubscribe_system_state",
];

/// The message that a pre-authentication non-hello request receives.
const ERROR_HELLO_REQUIRED: &str = "hello required";

/// The message that an unknown message type receives.
const ERROR_ADMISSION: &str = "hello, matching session_id, and supported method required";

/// The message that any protocol, version or token refusal receives.
const ERROR_HANDSHAKE: &str = "invalid runtime protocol, version, or token";

/// The message that a duplicate request id receives.
const ERROR_DUPLICATE: &str = "request_id is already in flight";

/// The message that an empty request id receives.
const ERROR_REQUEST_ID: &str = "request_id must be a non-empty string";

/// The message that a session mismatch receives.
const ERROR_SESSION: &str = "session_id does not match";

/// The message that an unknown method receives.
const ERROR_METHOD: &str = "unsupported method";

/// The message that an absent or non-positive deadline receives.
const ERROR_DEADLINE: &str = "deadline_ms must be a positive integer";

/// The message that non-object arguments receive.
const ERROR_ARGUMENTS: &str = "arguments must be an object";

/// The message that a reply which cannot be encoded receives.
const ERROR_ENCODE: &str = "response could not be encoded";

/// The prefix of the refusal for a known tool without a handler.
const ERROR_UNIMPLEMENTED: &str = "tool not implemented in Anton-CU RE1: ";

/// The required argument type of `list_apps`.
const ERROR_LIST_APPS_ARGS: &str = "bad args: running_only must be a boolean";

/// The 14 negotiated capability keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Capabilities {
    /// Whether the server computes observation diffs.
    #[serde(rename = "state_diff")]
    pub state_diff: bool,
    /// Whether results may carry attachments.
    #[serde(rename = "attachments")]
    pub attachments: bool,
    /// Whether input moves the real pointer.
    #[serde(rename = "moves_real_pointer")]
    pub moves_real_pointer: bool,
    /// Whether observation contexts are supported.
    #[serde(rename = "observation_contexts")]
    pub observation_contexts: bool,
    /// Whether actions bind to a snapshot.
    #[serde(rename = "snapshot_binding")]
    pub snapshot_binding: bool,
    /// Whether a foreground fallback exists.
    #[serde(rename = "foreground_fallback_supported")]
    pub foreground_fallback_supported: bool,
    /// Whether an in-flight request can be cancelled.
    #[serde(rename = "supports_cancellation")]
    pub supports_cancellation: bool,
    /// Whether non-exempt tools need an approval token.
    #[serde(rename = "requires_approval_token")]
    pub requires_approval_token: bool,
    /// Whether audio recording is supported.
    #[serde(rename = "supports_audio_recording")]
    pub supports_audio_recording: bool,
    /// Whether window objects are supported.
    #[serde(rename = "supports_window_objects")]
    pub supports_window_objects: bool,
    /// Whether app policy is supported.
    #[serde(rename = "supports_app_policy")]
    pub supports_app_policy: bool,
    /// Whether plain-text paste is supported.
    #[serde(rename = "supports_plain_text_paste")]
    pub supports_plain_text_paste: bool,
    /// Whether rich paste is supported.
    #[serde(rename = "supports_rich_paste")]
    pub supports_rich_paste: bool,
    /// Whether the context-menu handoff is supported.
    #[serde(rename = "context_menu_handoff")]
    pub context_menu_handoff: bool,
}

/// Return the 14 capabilities that the handshake advertises.
#[must_use]
pub const fn capabilities() -> Capabilities {
    Capabilities {
        state_diff: true,
        attachments: true,
        moves_real_pointer: false,
        observation_contexts: true,
        snapshot_binding: true,
        foreground_fallback_supported: true,
        supports_cancellation: true,
        requires_approval_token: false,
        supports_audio_recording: false,
        supports_window_objects: true,
        supports_app_policy: false,
        supports_plain_text_paste: true,
        supports_rich_paste: true,
        context_menu_handoff: true,
    }
}

/// The per-connection protocol state.
pub struct Session {
    token: [u8; 36],
    info: ServerInfo,
    authenticated: bool,
    session_id: String,
    observation_context: String,
    in_flight: HashSet<String>,
}

impl std::fmt::Debug for Session {
    /// Redact the token: a diagnostic must never print the credential.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("token", &"<redacted>")
            .field("info", &self.info)
            .field("authenticated", &self.authenticated)
            .field("session_id", &self.session_id)
            .field("observation_context", &self.observation_context)
            .field("in_flight", &self.in_flight)
            .finish()
    }
}

impl Session {
    /// Create an unauthenticated session for one connection.
    #[must_use]
    pub fn new(token: &[u8; 36], info: &ServerInfo) -> Self {
        Self {
            token: *token,
            info: *info,
            authenticated: false,
            session_id: String::new(),
            observation_context: String::new(),
            in_flight: HashSet::new(),
        }
    }

    /// Return whether the handshake admitted the session.
    #[must_use]
    pub fn is_authenticated(&self) -> bool {
        self.authenticated
    }

    /// Return the session id that the handshake minted.
    #[must_use]
    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// Return the observation context of the session.
    #[must_use]
    pub fn observation_context(&self) -> &str {
        &self.observation_context
    }

    /// Reserve a request id, or return false when it is already in flight.
    pub fn reserve(&mut self, request_id: &str) -> bool {
        self.in_flight.insert(request_id.to_owned())
    }

    /// Release a request id from the in-flight set.
    pub fn release(&mut self, request_id: &str) {
        self.in_flight.remove(request_id);
    }
}

/// The action that the connection loop takes after one message.
#[derive(Debug, Default)]
pub struct Outcome {
    /// The reply frame body, when the server sends one.
    pub reply: Option<Vec<u8>>,
    /// Whether the connection closes after the message.
    pub close: bool,
}

impl Outcome {
    /// Reply and keep the connection open.
    #[must_use]
    pub fn reply(body: Vec<u8>) -> Self {
        Self {
            reply: Some(body),
            close: false,
        }
    }

    /// Reply and close the connection.
    #[must_use]
    pub fn reply_and_close(body: Vec<u8>) -> Self {
        Self {
            reply: Some(body),
            close: true,
        }
    }

    /// Close the connection without a reply.
    #[must_use]
    pub fn close() -> Self {
        Self {
            reply: None,
            close: true,
        }
    }
}

/// A typed refusal with its version-1 error code.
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

    /// Build a `duplicate_request` refusal.
    #[must_use]
    pub fn duplicate_request(message: impl Into<String>) -> Self {
        Self {
            code: "duplicate_request",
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

/// Dispatch one frame body from one connection.
#[must_use]
pub fn handle(session: &mut Session, body: &[u8], apps: &impl AppLister) -> Outcome {
    let Ok(value) = serde_json::from_slice::<Value>(body) else {
        return Outcome::close();
    };
    let Some(object) = value.as_object() else {
        return Outcome::close();
    };
    let Some(kind) = object.get(WireKeys::TYPE).and_then(Value::as_str) else {
        return Outcome::close();
    };
    let id = rpc_id(object);
    match kind {
        "hello" => hello(session, object, &id),
        "invoke" => {
            if !session.authenticated {
                return refusal(
                    &id,
                    &ProtocolError::unauthorized(ERROR_HELLO_REQUIRED),
                    true,
                );
            }
            invoke(session, object, &id, apps)
        }
        "cancel" | "finish_cell" => {
            if !session.authenticated {
                return refusal(
                    &id,
                    &ProtocolError::unauthorized(ERROR_HELLO_REQUIRED),
                    true,
                );
            }
            let error = ProtocolError::invalid_request(format!(
                "message type not implemented in Anton-CU RE1: {kind}"
            ));
            refusal(&id, &error, false)
        }
        _ => refusal(&id, &ProtocolError::invalid_request(ERROR_ADMISSION), true),
    }
}

/// Encode one refusal, or close the connection when it cannot be encoded.
fn refusal(id: &cu_core::uds::json::RpcId, error: &ProtocolError, close: bool) -> Outcome {
    match error_body(id, error) {
        Ok(body) if close => Outcome::reply_and_close(body),
        Ok(body) => Outcome::reply(body),
        Err(_) => Outcome::close(),
    }
}

/// Handle one `hello` message.
fn hello(
    session: &mut Session,
    object: &Map<String, Value>,
    id: &cu_core::uds::json::RpcId,
) -> Outcome {
    if session.is_authenticated() {
        let error = ProtocolError::invalid_request("hello is accepted only once");
        return refusal(id, &error, true);
    }
    match authenticate(session, object) {
        Ok(()) => match hello_reply(session, id) {
            Ok(body) => Outcome::reply(body),
            Err(error) => refusal(id, &error, true),
        },
        Err(error) => refusal(id, &error, true),
    }
}

/// Run the four `hello` gates in the pinned order.
fn authenticate(session: &mut Session, object: &Map<String, Value>) -> Result<(), ProtocolError> {
    check_protocol(object)?;
    check_version(object)?;
    check_token(session, object)?;
    let observation_context =
        optional_uuid(object, "observation_context")?.unwrap_or_else(cu_core::uds::new_uuid);
    optional_uuid(object, "recording_task_id")?;
    session.authenticated = true;
    session.session_id = cu_core::uds::new_uuid();
    session.observation_context = observation_context;
    Ok(())
}

/// Refuse the handshake with the oracle's single protocol refusal.
fn refused_handshake() -> ProtocolError {
    ProtocolError::unauthorized(ERROR_HANDSHAKE)
}

/// Require the `ANTON-CU-UDS-1` protocol string.
fn check_protocol(object: &Map<String, Value>) -> Result<(), ProtocolError> {
    let protocol = object.get("protocol").and_then(Value::as_str);
    if protocol == Some(PROTOCOL) {
        Ok(())
    } else {
        Err(refused_handshake())
    }
}

/// Require a `versions` array that contains version 1.
fn check_version(object: &Map<String, Value>) -> Result<(), ProtocolError> {
    let compatible = object
        .get("versions")
        .and_then(Value::as_array)
        .is_some_and(|versions| {
            versions
                .iter()
                .any(|version| version.as_i64() == Some(i64::from(VERSION)))
        });
    if compatible {
        Ok(())
    } else {
        Err(refused_handshake())
    }
}

/// Require the runtime token under a constant-time compare.
fn check_token(session: &Session, object: &Map<String, Value>) -> Result<(), ProtocolError> {
    let Some(token) = object.get("token").and_then(Value::as_str) else {
        return Err(refused_handshake());
    };
    if secure_eq(token.as_bytes(), session.token.as_slice()) {
        Ok(())
    } else {
        Err(refused_handshake())
    }
}

/// Read an optional UUID field.
fn optional_uuid(object: &Map<String, Value>, key: &str) -> Result<Option<String>, ProtocolError> {
    match object.get(key) {
        None => Ok(None),
        Some(Value::String(text)) if cu_core::uds::is_uuid(text) => Ok(Some(text.clone())),
        Some(_) => Err(ProtocolError::invalid_request(format!(
            "{key} must be a UUID"
        ))),
    }
}

/// The `hello` reply fields, in the frozen wire order.
#[derive(Debug, Serialize)]
struct HelloReply<'a> {
    id: &'a cu_core::uds::json::RpcId,
    ok: bool,
    protocol: &'a str,
    version: u32,
    runtime_version: &'a str,
    session_id: &'a str,
    observation_context: &'a str,
    methods: &'a [&'static str; 21],
    capabilities: &'a Capabilities,
}

/// Encode the `hello` reply.
///
/// # Errors
///
/// Return the typed encode refusal when the reply cannot be encoded.
fn hello_reply(
    session: &Session,
    id: &cu_core::uds::json::RpcId,
) -> Result<Vec<u8>, ProtocolError> {
    let capabilities = capabilities();
    let reply = HelloReply {
        id,
        ok: true,
        protocol: PROTOCOL,
        version: VERSION,
        runtime_version: session.info.runtime_version,
        session_id: &session.session_id,
        observation_context: session.observation_context(),
        methods: &METHODS,
        capabilities: &capabilities,
    };
    encode(&reply)
}

/// Encode one reply value, or return the typed encode refusal.
fn encode(value: &impl Serialize) -> Result<Vec<u8>, ProtocolError> {
    serde_json::to_vec(value).map_err(|_| ProtocolError::invalid_request(ERROR_ENCODE))
}

/// One admitted invoke request.
#[derive(Debug)]
struct InvokeRequest {
    request_id: String,
    method: String,
    arguments: Map<String, Value>,
}

/// Handle one `invoke` message after authentication.
fn invoke(
    session: &mut Session,
    object: &Map<String, Value>,
    id: &cu_core::uds::json::RpcId,
    apps: &impl AppLister,
) -> Outcome {
    match admit(session, object) {
        Err(error) => refusal(id, &error, false),
        Ok(request) => dispatch(session, id, &request, apps),
    }
}

/// Run the `invoke` admission gates in the pinned order.
fn admit(
    session: &mut Session,
    object: &Map<String, Value>,
) -> Result<InvokeRequest, ProtocolError> {
    let request_id = object
        .get("request_id")
        .and_then(Value::as_str)
        .filter(|request_id| !request_id.is_empty())
        .ok_or_else(|| ProtocolError::invalid_request(ERROR_REQUEST_ID))?
        .to_owned();
    let session_id = object
        .get("session_id")
        .and_then(Value::as_str)
        .ok_or_else(|| ProtocolError::invalid_request(ERROR_SESSION))?;
    if session_id != session.session_id {
        return Err(ProtocolError::invalid_request(ERROR_SESSION));
    }
    let method = object
        .get("method")
        .and_then(Value::as_str)
        .ok_or_else(|| ProtocolError::invalid_request(ERROR_METHOD))?;
    if !METHODS.contains(&method) {
        return Err(ProtocolError::invalid_request(ERROR_METHOD));
    }
    if !session.reserve(&request_id) {
        return Err(ProtocolError::duplicate_request(ERROR_DUPLICATE));
    }
    if let Err(error) = check_deadline(object) {
        session.release(&request_id);
        return Err(error);
    }
    match arguments(object) {
        Ok(arguments) => Ok(InvokeRequest {
            request_id,
            method: method.to_owned(),
            arguments,
        }),
        Err(error) => {
            session.release(&request_id);
            Err(error)
        }
    }
}

/// Require a positive integer `deadline_ms`.
fn check_deadline(object: &Map<String, Value>) -> Result<(), ProtocolError> {
    let positive = object
        .get("deadline_ms")
        .and_then(Value::as_i64)
        .is_some_and(|deadline| deadline > 0);
    if positive {
        Ok(())
    } else {
        Err(ProtocolError::invalid_request(ERROR_DEADLINE))
    }
}

/// Read the `arguments` object, defaulting to an empty object.
fn arguments(object: &Map<String, Value>) -> Result<Map<String, Value>, ProtocolError> {
    match object.get("arguments") {
        None => Ok(Map::new()),
        Some(Value::Object(arguments)) => Ok(arguments.clone()),
        Some(_) => Err(ProtocolError::invalid_request(ERROR_ARGUMENTS)),
    }
}

/// Dispatch one admitted request to its handler.
fn dispatch(
    session: &mut Session,
    id: &cu_core::uds::json::RpcId,
    request: &InvokeRequest,
    apps: &impl AppLister,
) -> Outcome {
    let value = match request.method.as_str() {
        "list_apps" => list_apps_value(apps, &request.arguments),
        other => {
            session.release(&request.request_id);
            let error = ProtocolError::invalid_request(format!("{ERROR_UNIMPLEMENTED}{other}"));
            return refusal(id, &error, false);
        }
    };
    session.release(&request.request_id);
    result_outcome(id, request, session.session_id(), value)
}

/// Encode the tool result in the result envelope.
fn result_outcome(
    id: &cu_core::uds::json::RpcId,
    request: &InvokeRequest,
    session_id: &str,
    value: Value,
) -> Outcome {
    let mut envelope = ResultEnvelope::from_value(id.clone(), value);
    envelope.request_id = Some(request.request_id.clone());
    envelope.session_id = Some(session_id.to_owned());
    match envelope.to_body() {
        Ok(body) => Outcome::reply(body),
        Err(_) => refusal(id, &ProtocolError::invalid_request(ERROR_ENCODE), true),
    }
}

/// Run the `list_apps` handler over the app-lister seam.
fn list_apps_value(apps: &impl AppLister, arguments: &Map<String, Value>) -> Value {
    match arguments.get("running_only") {
        None => run_list_apps(apps, false),
        Some(Value::Bool(running_only)) => run_list_apps(apps, *running_only),
        Some(_) => json!({
            "ok": false,
            "apps": [],
            "error": ERROR_LIST_APPS_ARGS,
        }),
    }
}

/// Call the app lister and build the `list_apps` value.
fn run_list_apps(apps: &impl AppLister, running_only: bool) -> Value {
    match apps.list_apps(running_only) {
        Ok(entries) => json!({
            "ok": true,
            "apps": entries,
        }),
        Err(error) => json!({
            "ok": false,
            "apps": [],
            "error": error.to_string(),
        }),
    }
}

/// Encode one refusal reply.
fn error_body(
    id: &cu_core::uds::json::RpcId,
    error: &ProtocolError,
) -> Result<Vec<u8>, ProtocolError> {
    let value = json!({
        "id": id,
        "ok": false,
        "error_code": error.code,
        "error": error.message,
    });
    encode(&value)
}

/// Read the request id, preserving its JSON type, or default to null.
fn rpc_id(object: &Map<String, Value>) -> cu_core::uds::json::RpcId {
    match object.get(WireKeys::ID) {
        Some(Value::Number(number)) => cu_core::uds::json::RpcId::Number(number.clone()),
        Some(Value::String(text)) => cu_core::uds::json::RpcId::String(text.clone()),
        _ => cu_core::uds::json::RpcId::Null,
    }
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `hello` handshake, the `invoke` admission and the handler handoff.
//!
//! The gate order is pinned (`PARITY.md` `uds09`, `uds15`): protocol, version,
//! token, optional UUID fields for `hello`; request id, session, method,
//! duplicate guard, positive deadline and arguments for `invoke`. The first
//! three gates share the oracle's single refusal
//! (`fixtures/kimicu-0.7.10/uds/hello-token-compare.json`).

use std::collections::HashSet;
use std::fmt;

use cu_core::tools::system_state::SubscriptionOwner;
use cu_core::uds::frame::MAX_BODY;
use cu_core::uds::handshake::secure_eq;
use cu_core::uds::json::WireKeys;
use cu_core::uds::response::{PrepareOutcome, ResultEnvelope, prepare};
use cu_macos::codesign::PeerTier;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::handlers::{EngineState, HandlerPlatform};
use crate::server::ServerInfo;

/// The protocol name of the version-1 wire.
pub const PROTOCOL: &str = "ANTON-CU-UDS-1";

/// The protocol version of the version-1 wire.
pub const VERSION: u32 = 1;

/// The client name stored when `hello` omits the field or sends whitespace.
pub const CLIENT_NAME_UNKNOWN: &str = "unknown";

/// The active tool names in the artifact's enum order.
///
/// RD-19/D-22: the release list has 20 names and omits `debug_tap`; a build
/// with the `debug-tap` feature exposes all 21.
pub const METHODS: &[&str] = cu_core::tools::registry::active_methods();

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

/// The message that a missing or unsupported `admin_version` receives.
const ERROR_ADMIN_VERSION: &str = "admin_version must be 1";

/// The message that a non-string `args.session_id` receives.
const ERROR_ADMIN_ARGS_SESSION_ID: &str = "args.session_id must be a string";

/// The message that a tool-tier peer receives for any admin request.
const ERROR_ADMIN_TIER: &str = "admin requests require an admin-tier peer";

/// The message that a reply which cannot be encoded receives.
const ERROR_ENCODE: &str = "response could not be encoded";

/// The prefix of the refusal for a known tool without a handler.
const ERROR_UNIMPLEMENTED: &str = "tool not implemented in Anton-CU RE1: ";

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
    client_name: String,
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
            .field("client_name", &self.client_name)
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
            // The session owns its server info after the shared reference ends.
            info: info.clone(),
            authenticated: false,
            session_id: String::new(),
            observation_context: String::new(),
            client_name: CLIENT_NAME_UNKNOWN.to_owned(),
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

    /// Return the subscription owner of the session.
    #[must_use]
    pub fn subscription_owner(&self) -> SubscriptionOwner {
        SubscriptionOwner {
            observation_context: self.observation_context.clone(),
            connection_id: self.session_id.clone(),
        }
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

/// Dispatch one frame body from one connection with connection state.
#[must_use]
pub fn handle_with_state<P: HandlerPlatform>(
    session: &mut Session,
    body: &[u8],
    apps: &P,
    state: &mut EngineState,
) -> Outcome {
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
            invoke(session, object, &id, apps, state)
        }
        "admin" => {
            if !session.authenticated {
                return refusal(
                    &id,
                    &ProtocolError::unauthorized(ERROR_HELLO_REQUIRED),
                    true,
                );
            }
            admin_message(session, object, &id, state)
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

/// Require the frozen `admin_version: 1` envelope field (`DESIGN.md` §6.4).
fn check_admin_version(object: &Map<String, Value>) -> Result<(), ProtocolError> {
    let version = object.get("admin_version").and_then(Value::as_u64);
    if version == Some(cu_service::admin::ADMIN_VERSION) {
        Ok(())
    } else {
        Err(ProtocolError::invalid_request(ERROR_ADMIN_VERSION))
    }
}

/// Read `args.session_id` only; the top-level field authenticates the connection.
fn admin_args_session_id(object: &Map<String, Value>) -> Result<Option<&str>, ProtocolError> {
    let Some(args) = object.get("args").and_then(Value::as_object) else {
        return Ok(None);
    };
    match args.get("session_id") {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text)),
        Some(_) => Err(ProtocolError::invalid_request(ERROR_ADMIN_ARGS_SESSION_ID)),
    }
}

/// Handle the minimal `type:"admin"` / `preview.get` lane (RE3 RT34).
fn admin_message(
    session: &Session,
    object: &Map<String, Value>,
    id: &cu_core::uds::json::RpcId,
    state: &EngineState,
) -> Outcome {
    if let Err(error) = check_admin_version(object) {
        return refusal(id, &error, false);
    }
    if let Err(error) = check_session_id(session, object) {
        return refusal(id, &error, false);
    }
    if state.peer_tier != PeerTier::Admin {
        return refusal(id, &ProtocolError::unauthorized(ERROR_ADMIN_TIER), false);
    }
    let op = object.get("op").and_then(Value::as_str).unwrap_or_default();
    let value = if op == cu_service::admin::PREVIEW_GET {
        let session_id = match admin_args_session_id(object) {
            Ok(session_id) => session_id,
            Err(error) => return refusal(id, &error, false),
        };
        state
            .preview
            .preview_get_value(session_id, &|| state.peer_tier == PeerTier::Admin)
    } else {
        json!({
            "ok": false,
            "error": "unsupported admin op",
            "error_code": "invalid_request",
        })
    };
    let envelope = ResultEnvelope::from_value(id.clone(), value);
    match prepare(&envelope, MAX_BODY) {
        PrepareOutcome::Body { body, .. } => Outcome::reply(body),
        PrepareOutcome::Close => Outcome::close(),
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
    session.client_name =
        normalized_client_field(object.get("client_name").and_then(Value::as_str));
    Ok(())
}

/// Trim a client field and substitute `"unknown"` when it is absent or empty.
fn normalized_client_field(value: Option<&str>) -> String {
    match value.map(str::trim) {
        Some(text) if !text.is_empty() => text.to_owned(),
        _ => CLIENT_NAME_UNKNOWN.to_owned(),
    }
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
    methods: &'a [&'static str],
    capabilities: &'a Capabilities,
    #[serde(skip_serializing_if = "Option::is_none")]
    service_identity: Option<&'a str>,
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
        methods: METHODS,
        capabilities: &capabilities,
        service_identity: session.info.service_identity.as_deref(),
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
fn invoke<P: HandlerPlatform>(
    session: &mut Session,
    object: &Map<String, Value>,
    id: &cu_core::uds::json::RpcId,
    apps: &P,
    state: &mut EngineState,
) -> Outcome {
    if let Some(reply) = pseudo_tool_reply(object) {
        // RT17 keeps the pseudo-tool name compare ahead of the arguments,
        // deadline and method-membership gates, but request id, session and
        // duplicate admission still apply before the reply is sent.
        return match admit_pseudo_tool(session, object) {
            Ok(request_id) => {
                session.release(&request_id);
                Outcome::reply(reply)
            }
            Err(error) => refusal(id, &error, false),
        };
    }
    match admit(session, object) {
        Err(error) => refusal(id, &error, false),
        Ok(request) => dispatch(session, id, &request, apps, state),
    }
}

/// Return the exact raw reply for a `control_panel.*` method, when present.
fn pseudo_tool_reply(object: &Map<String, Value>) -> Option<Vec<u8>> {
    let method = object.get("method")?.as_str()?;
    crate::handlers::pseudo_tool_reply(method.as_bytes()).map(|reply| reply.to_vec())
}

/// Validate the request id and session gates for a pseudo-tool invoke.
fn admit_pseudo_tool(
    session: &mut Session,
    object: &Map<String, Value>,
) -> Result<String, ProtocolError> {
    let request_id = read_request_id(object)?;
    check_session_id(session, object)?;
    if !session.reserve(&request_id) {
        return Err(ProtocolError::duplicate_request(ERROR_DUPLICATE));
    }
    Ok(request_id)
}

/// Read and require a non-empty string `request_id`.
fn read_request_id(object: &Map<String, Value>) -> Result<String, ProtocolError> {
    object
        .get("request_id")
        .and_then(Value::as_str)
        .filter(|request_id| !request_id.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| ProtocolError::invalid_request(ERROR_REQUEST_ID))
}

/// Require a `session_id` that matches the authenticated session.
fn check_session_id(session: &Session, object: &Map<String, Value>) -> Result<(), ProtocolError> {
    let session_id = object
        .get("session_id")
        .and_then(Value::as_str)
        .ok_or_else(|| ProtocolError::invalid_request(ERROR_SESSION))?;
    if session_id != session.session_id {
        return Err(ProtocolError::invalid_request(ERROR_SESSION));
    }
    Ok(())
}

/// Run the `invoke` admission gates in the pinned order.
fn admit(
    session: &mut Session,
    object: &Map<String, Value>,
) -> Result<InvokeRequest, ProtocolError> {
    let request_id = read_request_id(object)?;
    check_session_id(session, object)?;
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
fn dispatch<P: HandlerPlatform>(
    session: &mut Session,
    id: &cu_core::uds::json::RpcId,
    request: &InvokeRequest,
    apps: &P,
    state: &mut EngineState,
) -> Outcome {
    let owner = if matches!(
        request.method.as_str(),
        "subscribe_system_state" | "get_system_state" | "unsubscribe_system_state"
    ) {
        session.subscription_owner()
    } else {
        SubscriptionOwner::default()
    };
    let value = match crate::handlers::dispatch_for_owner(
        &request.method,
        &request.arguments,
        apps,
        state,
        &owner,
    ) {
        Some(value) => value,
        None => {
            session.release(&request.request_id);
            let error =
                ProtocolError::invalid_request(format!("{ERROR_UNIMPLEMENTED}{}", request.method));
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
    match prepare(&envelope, MAX_BODY) {
        PrepareOutcome::Body { body, .. } => Outcome::reply(body),
        PrepareOutcome::Close => Outcome::close(),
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

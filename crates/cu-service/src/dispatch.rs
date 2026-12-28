// SPDX-License-Identifier: MIT

//! The `hello` handshake, the `invoke` admission and the handler handoff.
//!
//! The gate order is pinned (`PARITY.md` `uds09`, `uds15`): protocol, version,
//! token, optional UUID fields for `hello`; request id, session, method,
//! duplicate guard, positive deadline and arguments for `invoke`. The first
//! three gates share the oracle's single refusal
//! (`fixtures/kimicu-0.7.10/uds/hello-token-compare.json`).

use std::time::Duration;

use cu_core::clock::Clock;
use cu_core::record::attribution::RecordedActionClient;
use cu_core::record::journal::ActionOutcome;
use cu_core::tools::system_state::SubscriptionOwner;
use cu_core::uds::approval::{self, ApprovalPolicy, ApprovalSecret};
use cu_core::uds::cancel::{CancelOutcome, cancel as cancel_request};
use cu_core::uds::deadline::{Deadline, DeadlineOutcome};
use cu_core::uds::dispatch::{
    ERROR_DUPLICATE, ERROR_HANDSHAKE, EnvelopeError, ParsedEnvelope, optional_uuid, parse_envelope,
};
use cu_core::uds::frame::MAX_BODY;
use cu_core::uds::handshake::secure_eq;
use cu_core::uds::invoke::{InvokeRequest, Session as CoreSession};
use cu_core::uds::json::RpcId;
use cu_core::uds::menu::{
    CONTEXT_MENU_OWNER_KEY, CREATE, ERROR_OWNER_UNAVAILABLE, MenuToken, SharedMenuOwners,
    finish_cell as finish_cell_request,
};
use cu_core::uds::response::{PrepareOutcome, ResultEnvelope, prepare};
use cu_macos::codesign::PeerTier;
use serde::Serialize;
use serde_json::{Map, Value, json};

pub use cu_core::uds::dispatch::ProtocolError;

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

/// The message that a missing or unsupported `admin_version` receives.
const ERROR_ADMIN_VERSION: &str = "admin_version must be 1";

/// The message that a tool-tier peer receives for any admin request.
const ERROR_ADMIN_TIER: &str = "admin requests require an admin-tier peer";

/// The message that a reply which cannot be encoded receives.
const ERROR_ENCODE: &str = "response could not be encoded";

/// The message that an owner or finished-cell connection receives for any
/// non-hello message.
const ERROR_OWNER_AND_FINISHED: &str = "owner and finished-cell connections cannot invoke tools";

/// The prefix of the refusal for a known tool without a handler; the wire text
/// retains the historical `Anton-CU RE1` wording.
const ERROR_UNIMPLEMENTED: &str = "tool not implemented in Anton-CU RE1: ";

/// The refusal message when desktop access is off for a desktop-driving tool.
const ERROR_DESKTOP_ACCESS_OFF: &str =
    "desktop access is off; turn it on in Computer apps and try again";

/// The optional per-call context object key on `invoke`.
const CALL_CONTEXT_KEY: &str = "context";

/// The refusal message when `context` is present and is not an object.
const ERROR_CONTEXT_OBJECT: &str = "context must be an object";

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
///
/// `requires_approval_token` follows the runtime policy; the three
/// always-false keys stay fixed.
#[must_use]
pub const fn capabilities(requires_approval_token: bool) -> Capabilities {
    Capabilities {
        state_diff: true,
        attachments: true,
        moves_real_pointer: false,
        observation_contexts: true,
        snapshot_binding: true,
        foreground_fallback_supported: true,
        supports_cancellation: true,
        requires_approval_token,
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
    observation_context: String,
    client_name: String,
    core: CoreSession,
    actions: RecordedActionClient,
    approval_policy: ApprovalPolicy,
    approval_secret: Option<ApprovalSecret>,
}

impl std::fmt::Debug for Session {
    /// Redact the token and the approval secret: a diagnostic must never print
    /// a credential.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("token", &"<redacted>")
            .field("info", &self.info)
            .field("authenticated", &self.is_authenticated())
            .field("session_id", &self.session_id())
            .field("observation_context", &self.observation_context)
            .field("client_name", &self.client_name)
            .field("recording_task_id", &self.actions.task_id())
            .field("pending", self.core.pending())
            .field("approval_secret", &"<redacted>")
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
            observation_context: String::new(),
            client_name: CLIENT_NAME_UNKNOWN.to_owned(),
            core: CoreSession::new(),
            actions: RecordedActionClient::new(None),
            approval_policy: ApprovalPolicy::default(),
            approval_secret: None,
        }
    }

    /// Attach the distinct approval secret to the session.
    #[must_use]
    pub fn with_approval_secret(mut self, secret: ApprovalSecret) -> Self {
        self.approval_secret = Some(secret);
        self
    }

    /// Set the runtime approval policy.
    #[cfg(test)]
    #[must_use]
    pub fn with_approval_policy(mut self, policy: ApprovalPolicy) -> Self {
        self.approval_policy = policy;
        self
    }

    /// Return whether non-exempt tools need the approval token.
    #[must_use]
    pub fn requires_approval_token(&self) -> bool {
        self.approval_policy.requires_approval_token()
    }

    /// Return whether the handshake admitted the session.
    #[must_use]
    pub fn is_authenticated(&self) -> bool {
        self.core.is_authenticated()
    }

    /// Return the session id that the handshake minted.
    #[must_use]
    pub fn session_id(&self) -> &str {
        self.core.session_id()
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
            connection_id: self.core.session_id().to_owned(),
        }
    }

    /// Reserve a request id, or return false when it is already in flight.
    pub fn reserve(&mut self, request_id: &str) -> bool {
        self.core.reserve(request_id)
    }

    /// Release a request id from the in-flight set.
    pub fn release(&mut self, request_id: &str) {
        self.core.release(request_id);
    }

    /// Return the pending-request registry mutably.
    pub(crate) fn pending_mut(&mut self) -> &mut cu_core::uds::pending::Pending {
        self.core.pending_mut()
    }

    /// Release the connection's owned menu token on logical close.
    pub(crate) fn release_menu_owner(&mut self, owners: &mut cu_core::uds::menu::MenuOwners) {
        owners.release_owned(&mut self.core);
    }
}

/// A clock that always reads the zero epoch.
struct EpochClock;

impl Clock for EpochClock {
    fn now(&self) -> Duration {
        Duration::ZERO
    }
}

static EPOCH_CLOCK: EpochClock = EpochClock;

/// Borrow the platform clock, or the zero epoch when the platform exposes none.
pub(crate) fn platform_clock<P: HandlerPlatform>(apps: &P) -> &dyn Clock {
    apps.clock().unwrap_or(&EPOCH_CLOCK)
}

/// The action that the connection loop takes after one message.
#[derive(Debug, Default)]
pub struct Outcome {
    /// The reply frame body, when the server sends one.
    pub reply: Option<Vec<u8>>,
    /// Whether the connection closes after the message.
    pub close: bool,
    /// The interruption lines to write to stderr before the reply.
    pub diagnostics: Vec<String>,
}

impl Outcome {
    /// Reply and keep the connection open.
    #[must_use]
    pub fn reply(body: Vec<u8>) -> Self {
        Self {
            reply: Some(body),
            close: false,
            diagnostics: Vec::new(),
        }
    }

    /// Reply and close the connection.
    #[must_use]
    pub fn reply_and_close(body: Vec<u8>) -> Self {
        Self {
            reply: Some(body),
            close: true,
            diagnostics: Vec::new(),
        }
    }

    /// Close the connection without a reply.
    #[must_use]
    pub fn close() -> Self {
        Self {
            reply: None,
            close: true,
            diagnostics: Vec::new(),
        }
    }

    /// Attach interruption diagnostics lines to this outcome.
    #[must_use]
    pub fn with_diagnostics(mut self, diagnostics: Vec<String>) -> Self {
        self.diagnostics = diagnostics;
        self
    }
}

/// Dispatch one frame body from one connection with connection state.
#[must_use]
pub fn handle_with_state<P: HandlerPlatform>(
    session: &mut Session,
    body: &[u8],
    apps: &P,
    state: &mut EngineState,
) -> Outcome {
    match parse_envelope(body, session.is_authenticated()) {
        Ok(envelope) => route(session, envelope, apps, state),
        Err(error) => envelope_failure(&error),
    }
}

/// Route one parsed envelope to its message handler.
fn route<P: HandlerPlatform>(
    session: &mut Session,
    envelope: ParsedEnvelope,
    apps: &P,
    state: &mut EngineState,
) -> Outcome {
    let ParsedEnvelope { kind, id, object } = envelope;
    if kind != "hello" && session.core.owner_blocked_from_invoke() {
        let error = ProtocolError::invalid_request(ERROR_OWNER_AND_FINISHED);
        return refusal(&id, &error, false);
    }
    match kind.as_str() {
        "hello" => hello(session, &object, &id, &state.menu_owners),
        "invoke" => invoke(session, &object, &id, apps, state),
        "cancel" => cancel_message(session, &object, &id, apps),
        "finish_cell" => finish_cell_message(session, &object, &id, &state.menu_owners),
        "admin" => admin_message(session, &object, &id, apps, state),
        _ => {
            // Unknown message types keep the historical `Anton-CU RE1` refusal text.
            let error = ProtocolError::invalid_request(format!(
                "message type not implemented in Anton-CU RE1: {kind}"
            ));
            refusal(&id, &error, false)
        }
    }
}

/// Encode one envelope refusal, or close with no reply.
fn envelope_failure(error: &EnvelopeError) -> Outcome {
    match error {
        EnvelopeError::CloseNoReply => Outcome::close(),
        EnvelopeError::Unauthorized { id, message } => {
            refusal(id, &ProtocolError::unauthorized(*message), true)
        }
        EnvelopeError::InvalidRequest { id, message } => {
            refusal(id, &ProtocolError::invalid_request(*message), true)
        }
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

/// Handle one `type:"admin"` message behind the envelope and tier gates.
fn admin_message<P: HandlerPlatform>(
    session: &Session,
    object: &Map<String, Value>,
    id: &cu_core::uds::json::RpcId,
    apps: &P,
    state: &EngineState,
) -> Outcome {
    if let Err(error) = check_admin_version(object) {
        return refusal(id, &error, false);
    }
    if let Err(error) = cu_core::uds::invoke::check_session_id(session.session_id(), object) {
        return refusal(id, &error, false);
    }
    if state.peer_tier != PeerTier::Admin {
        return refusal(id, &ProtocolError::unauthorized(ERROR_ADMIN_TIER), false);
    }
    let op_name = object.get("op").and_then(Value::as_str).unwrap_or_default();
    let safari_admin = apps.safari_admin();
    let permission_runtime = apps.permission_runtime();
    let update = cu_service::update::UpdateManager::production(
        session.info.runtime_version,
        state.state_root.clone(),
        |key| apps.env_value(key),
        std::env::temp_dir(),
        apps.recording_clock(),
    );
    let context = cu_service::admin::AdminContext {
        runtime_version: session.info.runtime_version,
        permissions: apps.permissions(),
        permission_runtime,
        preview: &state.preview,
        watchdog_status: state
            .watchdog
            .as_ref()
            .map(cu_service::watchdog::SharedWatchdogStatus::get),
        safari: safari_admin
            .as_ref()
            .map(|admin| admin.as_ref() as &dyn cu_service::admin::SafariAdmin),
        state_root: state.state_root.as_deref(),
        recording: state.recording.clone(),
        update: Some(&update),
    };
    let value = match cu_service::admin::route_op(op_name, object, &context) {
        Ok(value) => value,
        Err(error) => return refusal(id, &error, false),
    };
    let envelope = ResultEnvelope::from_value(id.clone(), value);
    match prepare(&envelope, MAX_BODY) {
        PrepareOutcome::Body { body, .. } => Outcome::reply(body),
        PrepareOutcome::Close => Outcome::close(),
    }
}

/// Handle one `cancel` message after authentication.
fn cancel_message<P: HandlerPlatform>(
    session: &mut Session,
    object: &Map<String, Value>,
    id: &RpcId,
    apps: &P,
) -> Outcome {
    let clock = platform_clock(apps);
    match cancel_request(&mut session.core, id, object, clock) {
        CancelOutcome::Cancelled {
            reply,
            interruption,
        } => Outcome::reply(reply).with_diagnostics(vec![interruption]),
        CancelOutcome::NotFound(error) => refusal(id, &error, false),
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
    owners: &SharedMenuOwners,
) -> Outcome {
    if session.is_authenticated() {
        let error = ProtocolError::invalid_request("hello is accepted only once");
        return refusal(id, &error, true);
    }
    match authenticate(session, object, owners) {
        Ok(()) => match hello_reply(session, id) {
            Ok(body) => Outcome::reply(body),
            Err(error) => refusal(id, &error, true),
        },
        Err(error) => refusal(id, &error, true),
    }
}

/// The menu-owner binding that a `hello` established.
enum HelloMenuOwner {
    /// The request carried no owner field.
    None,
    /// The request minted a fresh token.
    Owned(String),
    /// The request adopted an existing token.
    Borrowed(String),
}

/// Run the hello gates in the pinned order.
fn authenticate(
    session: &mut Session,
    object: &Map<String, Value>,
    owners: &SharedMenuOwners,
) -> Result<(), ProtocolError> {
    check_protocol(object)?;
    check_version(object)?;
    check_token(session, object)?;
    let observation_context =
        optional_uuid(object, "observation_context")?.unwrap_or_else(cu_core::uds::new_uuid);
    let recording_task_id = optional_uuid(object, "recording_task_id")?;
    let menu_owner = resolve_hello_menu_owner(
        owners,
        object,
        &observation_context,
        recording_task_id.as_deref(),
    )?;
    session.core.authenticate(cu_core::uds::new_uuid());
    session.actions.set_task_id(recording_task_id.clone());
    session.core.set_recording_task_id(recording_task_id);
    session.observation_context = observation_context;
    session.client_name =
        normalized_client_field(object.get("client_name").and_then(Value::as_str));
    match menu_owner {
        HelloMenuOwner::None => {}
        HelloMenuOwner::Owned(token) => session.core.set_owned_menu_owner(token),
        HelloMenuOwner::Borrowed(token) => session.core.set_borrowed_menu_owner(token),
    }
    Ok(())
}

/// Mint or adopt the hello `context_menu_owner`, or refuse the handshake.
fn resolve_hello_menu_owner(
    owners: &SharedMenuOwners,
    object: &Map<String, Value>,
    observation_context: &str,
    recording_task_id: Option<&str>,
) -> Result<HelloMenuOwner, ProtocolError> {
    let Some(value) = object.get(CONTEXT_MENU_OWNER_KEY) else {
        return Ok(HelloMenuOwner::None);
    };
    let Some(text) = value.as_str() else {
        return Err(menu_owner_unavailable());
    };
    if text == CREATE {
        let token = owners.register(observation_context, recording_task_id);
        return Ok(HelloMenuOwner::Owned(token.as_str().to_owned()));
    }
    let Some(token) = MenuToken::parse(text) else {
        return Err(menu_owner_unavailable());
    };
    if owners.resolve(&token, observation_context, recording_task_id) {
        Ok(HelloMenuOwner::Borrowed(token.as_str().to_owned()))
    } else {
        Err(menu_owner_unavailable())
    }
}

/// Build the exact invalid menu-owner refusal.
fn menu_owner_unavailable() -> ProtocolError {
    ProtocolError::invalid_menu_owner(ERROR_OWNER_UNAVAILABLE)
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
    context_menu_owner: Option<&'a str>,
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
    let capabilities = capabilities(session.requires_approval_token());
    let reply = HelloReply {
        id,
        ok: true,
        protocol: PROTOCOL,
        version: VERSION,
        runtime_version: session.info.runtime_version,
        session_id: session.core.session_id(),
        observation_context: session.observation_context(),
        methods: METHODS,
        capabilities: &capabilities,
        context_menu_owner: session.core.owned_menu_owner(),
        service_identity: session.info.service_identity.as_deref(),
    };
    encode(&reply)
}

/// The two-key `finish_cell` reply.
#[derive(Debug, Serialize)]
struct FinishCellReply<'a> {
    id: &'a cu_core::uds::json::RpcId,
    ok: bool,
}

/// Handle one `finish_cell` message after authentication.
fn finish_cell_message(
    session: &mut Session,
    object: &Map<String, Value>,
    id: &cu_core::uds::json::RpcId,
    owners: &SharedMenuOwners,
) -> Outcome {
    let owners_guard = owners.lock();
    match finish_cell_request(&owners_guard, &mut session.core, object) {
        Ok(ok) => match encode(&FinishCellReply { id, ok }) {
            Ok(body) => Outcome::reply(body),
            Err(error) => refusal(id, &error, false),
        },
        Err(error) => refusal(id, &error, false),
    }
}

/// Encode one reply value, or return the typed encode refusal.
fn encode(value: &impl Serialize) -> Result<Vec<u8>, ProtocolError> {
    serde_json::to_vec(value).map_err(|_| ProtocolError::invalid_request(ERROR_ENCODE))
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
    let requires_approval_token = session.requires_approval_token();
    let approval_secret = session
        .approval_secret
        .as_ref()
        .map(ApprovalSecret::as_bytes);
    let secret_bytes: &[u8] = approval_secret.map_or(&[], |bytes| bytes.as_slice());
    let admitted =
        cu_core::uds::invoke::admit_with(&mut session.core, object, |method, provided| {
            approval::check(
                method,
                requires_approval_token,
                provided.map(str::as_bytes),
                secret_bytes,
            )
        });
    let request = match admitted {
        Err(error) => return refusal(id, &error, false),
        Ok(request) => request,
    };
    let per_call_task_id = match per_call_task_id(object) {
        Ok(task_id) => task_id,
        Err(error) => {
            session.release(&request.request_id);
            return refusal(id, &error, false);
        }
    };
    dispatch(
        session,
        id,
        &request,
        per_call_task_id.as_deref(),
        apps,
        state,
    )
}

/// Read the optional per-call `context.recording_task_id` UUID.
fn per_call_task_id(object: &Map<String, Value>) -> Result<Option<String>, ProtocolError> {
    match object.get(CALL_CONTEXT_KEY) {
        None => Ok(None),
        Some(Value::Object(context)) => optional_uuid(context, "recording_task_id"),
        Some(_) => Err(ProtocolError::invalid_request(ERROR_CONTEXT_OBJECT)),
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
    let request_id = cu_core::uds::invoke::read_request_id(object)?;
    cu_core::uds::invoke::check_session_id(session.session_id(), object)?;
    if !session.reserve(&request_id) {
        return Err(ProtocolError::duplicate_request(ERROR_DUPLICATE));
    }
    Ok(request_id)
}

/// Dispatch one admitted request to its handler.
fn dispatch<P: HandlerPlatform>(
    session: &mut Session,
    id: &cu_core::uds::json::RpcId,
    request: &InvokeRequest,
    per_call_task_id: Option<&str>,
    apps: &P,
    state: &mut EngineState,
) -> Outcome {
    if let Some(error) = desktop_access_refusal(state, request) {
        session.release(&request.request_id);
        return refusal(id, &error, false);
    }
    let session_id = session.session_id().to_owned();
    if let Some(receipt) = session.actions.cached_receipt(&request.request_id) {
        let value = receipt.value.clone();
        session.release(&request.request_id);
        return result_outcome(id, request, &session_id, value);
    }
    let clock = platform_clock(apps);
    let deadline = Deadline::start(clock.now(), request.deadline_ms);
    let owner = if matches!(
        request.method.as_str(),
        "subscribe_system_state" | "get_system_state" | "unsubscribe_system_state"
    ) {
        session.subscription_owner()
    } else {
        SubscriptionOwner::default()
    };
    let task_id = per_call_task_id
        .map(str::to_owned)
        .or_else(|| session.actions.task_id().map(str::to_owned));
    let action_ticket = begin_journal_action(state, session, request, task_id.as_deref());
    let value = match crate::handlers::dispatch_for_owner(
        &request.method,
        &request.arguments,
        apps,
        state,
        &owner,
    ) {
        Some(value) => value,
        None => {
            finish_journal_action(state, action_ticket.as_ref(), ActionOutcome::Error);
            session.release(&request.request_id);
            let error =
                ProtocolError::invalid_request(format!("{ERROR_UNIMPLEMENTED}{}", request.method));
            return refusal(id, &error, false);
        }
    };
    if let DeadlineOutcome::Expired {
        reply,
        interruption,
    } = cu_core::uds::deadline::complete(
        session.pending_mut(),
        id,
        request,
        &session_id,
        &deadline,
        clock,
    ) {
        finish_journal_action(state, action_ticket.as_ref(), ActionOutcome::Cancelled);
        return Outcome::reply(reply).with_diagnostics(vec![interruption]);
    }
    finish_journal_action(state, action_ticket.as_ref(), action_outcome(&value));
    if let Some(task_id) = task_id.as_deref() {
        session
            .actions
            .cache_receipt(&request.request_id, Some(task_id), value.clone());
    }
    session.release(&request.request_id);
    result_outcome(id, request, &session_id, value)
}

fn begin_journal_action(
    state: &EngineState,
    session: &Session,
    request: &InvokeRequest,
    task_id: Option<&str>,
) -> Option<cu_core::record::journal::Ticket> {
    let coordinator = state.recording.as_ref()?;
    let ticket = coordinator
        .record_action_begin(
            &request.request_id,
            &session.actions,
            &request.method,
            task_id,
        )
        .ok()?;
    if let Some(started) = ticket.as_ref() {
        let _ = coordinator.record_action_started(started);
    }
    ticket
}

fn finish_journal_action(
    state: &EngineState,
    ticket: Option<&cu_core::record::journal::Ticket>,
    outcome: ActionOutcome,
) {
    let Some(ticket) = ticket else {
        return;
    };
    let Some(coordinator) = state.recording.as_ref() else {
        return;
    };
    let _ = coordinator.record_action_finish(ticket, outcome);
}

fn action_outcome(value: &Value) -> ActionOutcome {
    match value.get("ok").and_then(Value::as_bool) {
        Some(false) => ActionOutcome::Error,
        _ => ActionOutcome::Ok,
    }
}

/// Return the desktop-access refusal for a gated tool, or `None` when allowed.
///
/// The gate reads the state file on each request. An absent file yields the
/// enabled default, while a read or parse failure fails closed.
fn desktop_access_refusal(state: &EngineState, request: &InvokeRequest) -> Option<ProtocolError> {
    let root = state.state_root.as_deref()?;
    if !cu_core::access::tool_requires_desktop_access(&request.method) {
        return None;
    }
    let path = root.join(cu_core::access::DESKTOP_ACCESS_FILE);
    let allowed = matches!(
        cu_core::access::read_json_or_default::<cu_core::access::DesktopAccessFile>(
            &path,
            cu_core::access::DESKTOP_ACCESS_VERSION,
        ),
        Ok(file) if file.enabled
    );
    if allowed {
        None
    } else {
        Some(ProtocolError::desktop_access_denied(
            ERROR_DESKTOP_ACCESS_OFF,
        ))
    }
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
        "error_code": error.code(),
        "error": error.message(),
    });
    encode(&value)
}

#[cfg(test)]
mod tests;

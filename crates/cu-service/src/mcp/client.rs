// SPDX-License-Identifier: MIT

//! The one-session UDS client of the MCP front-end.
//!
//! The client connects on the first tool call, performs the `ANTON-CU-UDS-1`
//! version-1 handshake with the runtime token, and keeps one session for the
//! process lifetime. It supplies the 180 s `deadline_ms` default when the agent
//! omits one; an explicit non-positive value is forwarded unchanged so the
//! service rejects it.

use std::fmt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::str;

use cu_core::paths::InstallPaths;
use cu_core::uds::conn::Connection;
use serde_json::{Map, Value, json};

use super::result::{self, ToolReply};

/// The protocol name of the version-1 wire.
pub const PROTOCOL: &str = "ANTON-CU-UDS-1";

/// The protocol version of the version-1 wire.
pub const VERSION: u32 = 1;

/// The client name sent in the handshake.
pub const CLIENT_NAME: &str = "anton-cu-mcp";

/// The request id of the one handshake of the process.
pub const HELLO_REQUEST_ID: &str = "mcp-hello";

/// The 180 s deadline default supplied when the agent omits `deadline_ms`.
pub const DEFAULT_DEADLINE_MS: i64 = 180_000;

/// A typed UDS client failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientError {
    code: String,
    message: String,
}

impl ClientError {
    /// Build a failure with `code` and `message`.
    #[must_use]
    pub fn service(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }

    /// Build an `unavailable` failure.
    #[must_use]
    pub fn unavailable(message: impl Into<String>) -> Self {
        Self::service("unavailable", message)
    }

    /// Return the failure code.
    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }

    /// Return the failure message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for ClientError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ClientError {}

/// One tool call requested by the stdio loop.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    /// The frozen tool name.
    pub method: String,
    /// The tool arguments object.
    pub arguments: Map<String, Value>,
    /// The agent-supplied deadline in milliseconds, when present.
    pub deadline_ms: Option<i64>,
}

/// The tool-call boundary of the stdio loop.
#[cfg_attr(test, mockall::automock)]
pub trait ToolClient {
    /// Run one tool call and return the tool reply with its value and attachments.
    ///
    /// # Errors
    ///
    /// Return [`ClientError`] for a transport refusal or an unreachable
    /// service. A tool failure is an `Ok` reply whose value carries `ok:false`.
    fn call_tool(&mut self, call: ToolCall) -> Result<ToolReply, ClientError>;

    /// Run one admin op and return the op reply with its value and attachments.
    ///
    /// # Errors
    ///
    /// Return [`ClientError`] for a transport refusal or an unreachable
    /// service. An op failure is an `Ok` reply whose value carries `ok:false`.
    fn call_admin(&mut self, op: &str, args: Map<String, Value>) -> Result<ToolReply, ClientError>;
}

/// One length-prefixed UDS message channel.
#[cfg_attr(test, mockall::automock)]
pub trait FrameChannel {
    /// Send one JSON frame body.
    ///
    /// # Errors
    ///
    /// Return [`ClientError`] when the socket write fails.
    fn send_body(&mut self, body: Vec<u8>) -> Result<(), ClientError>;

    /// Receive one JSON frame body.
    ///
    /// # Errors
    ///
    /// Return [`ClientError`] when the socket read fails or closes.
    fn receive_body(&mut self) -> Result<Vec<u8>, ClientError>;
}

/// The real Unix-domain socket channel, connected lazily.
pub struct SocketChannel {
    socket: PathBuf,
    connection: Option<Connection<UnixStream>>,
}

impl SocketChannel {
    /// Build a channel for the socket at `socket`.
    #[must_use]
    pub fn new(socket: PathBuf) -> Self {
        Self {
            socket,
            connection: None,
        }
    }

    /// Return the open connection, connecting on the first use.
    fn connection(&mut self) -> Result<&mut Connection<UnixStream>, ClientError> {
        if self.connection.is_none() {
            let stream = UnixStream::connect(&self.socket).map_err(|error| {
                ClientError::unavailable(format!(
                    "cannot connect to the runtime socket: {:?}",
                    error.kind()
                ))
            })?;
            self.connection = Some(Connection::new(stream));
        }
        self.connection.as_mut().ok_or(ClientError::unavailable(
            "the runtime socket is unavailable",
        ))
    }
}

impl FrameChannel for SocketChannel {
    fn send_body(&mut self, body: Vec<u8>) -> Result<(), ClientError> {
        let connection = self.connection()?;
        connection.send(&body).map_err(|error| {
            ClientError::unavailable(format!("cannot send to the runtime service: {error}"))
        })
    }

    fn receive_body(&mut self) -> Result<Vec<u8>, ClientError> {
        let connection = self.connection()?;
        connection.read_frame().map_err(|error| {
            ClientError::unavailable(format!("cannot read from the runtime service: {error}"))
        })
    }
}

/// The one-session UDS client of the MCP front-end.
pub struct UdsClient<C = SocketChannel> {
    channel: C,
    token: [u8; 36],
    approval_token: Option<String>,
    session_id: Option<String>,
    next_request: u64,
}

impl UdsClient<SocketChannel> {
    /// Build a client for the service under `paths`.
    ///
    /// The runtime token is read eagerly; the socket connection and handshake
    /// happen on the first tool call.
    ///
    /// # Errors
    ///
    /// Return [`ClientError::unavailable`] when the runtime token cannot be
    /// read.
    pub fn connect(paths: &InstallPaths) -> Result<Self, ClientError> {
        let token = paths.read_token().map_err(|error| {
            ClientError::unavailable(format!("cannot read the runtime token: {error}"))
        })?;
        let approval_token = paths
            .read_approval()
            .ok()
            .and_then(|secret| str::from_utf8(secret.as_bytes()).ok().map(str::to_owned));
        Ok(Self::from_parts(
            SocketChannel::new(paths.runtime_socket()),
            *token.as_bytes(),
            approval_token,
        ))
    }
}

impl<C: FrameChannel> UdsClient<C> {
    /// Build a client over an injected channel; tests use a channel mock.
    fn from_parts(channel: C, token: [u8; 36], approval_token: Option<String>) -> Self {
        Self {
            channel,
            token,
            approval_token,
            session_id: None,
            next_request: 0,
        }
    }

    /// Return the session id, performing the handshake on first use.
    fn ensure_session(&mut self) -> Result<String, ClientError> {
        if let Some(session_id) = &self.session_id {
            return Ok(session_id.clone());
        }
        let token_text = str::from_utf8(&self.token)
            .map_err(|_| ClientError::service("unauthorized", "runtime token is not valid text"))?;
        let hello = json!({
            "type": "hello",
            "id": HELLO_REQUEST_ID,
            "protocol": PROTOCOL,
            "versions": [VERSION],
            "token": token_text,
            "client_name": CLIENT_NAME,
        });
        let body = encode_json(&hello, "hello request")?;
        self.channel.send_body(body)?;
        let reply_bytes = self.channel.receive_body()?;
        let reply = parse_json(&reply_bytes, "hello reply")?;
        if reply.get("ok").and_then(Value::as_bool) != Some(true) {
            let code = reply
                .get("error_code")
                .and_then(Value::as_str)
                .unwrap_or("unauthorized");
            let message = reply
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("runtime handshake refused");
            return Err(ClientError::service(code, message));
        }
        let Some(session_id) = reply
            .get("session_id")
            .and_then(Value::as_str)
            .filter(|session_id| !session_id.is_empty())
        else {
            return Err(ClientError::unavailable(
                "the hello reply has no session_id",
            ));
        };
        let session_id = session_id.to_owned();
        self.session_id = Some(session_id.clone());
        Ok(session_id)
    }

    /// Send one admitted `invoke` over the session and map the reply.
    fn invoke_raw(
        &mut self,
        method: &str,
        arguments: Map<String, Value>,
        deadline_ms: Option<i64>,
    ) -> Result<ToolReply, ClientError> {
        let session_id = self.ensure_session()?;
        self.next_request = self.next_request.saturating_add(1);
        let request_id = format!("mcp-{}", self.next_request);
        let deadline = resolve_deadline(deadline_ms);
        let mut object = Map::new();
        object.insert("type".to_owned(), json!("invoke"));
        object.insert("id".to_owned(), json!(&request_id));
        object.insert("request_id".to_owned(), json!(&request_id));
        object.insert("session_id".to_owned(), json!(&session_id));
        object.insert("method".to_owned(), json!(method));
        object.insert("arguments".to_owned(), Value::Object(arguments));
        object.insert("deadline_ms".to_owned(), json!(deadline));
        if let Some(approval_token) = &self.approval_token {
            object.insert(
                "approval_token".to_owned(),
                Value::String(approval_token.clone()),
            );
        }
        let body = encode_json(&Value::Object(object), "invoke request")?;
        self.channel.send_body(body)?;
        let reply_bytes = self.channel.receive_body()?;
        let reply = parse_json(&reply_bytes, "invoke reply")?;
        result::map_envelope(reply)
    }

    /// Send one `admin` op over the session and map the reply.
    fn admin_raw(&mut self, op: &str, args: Map<String, Value>) -> Result<ToolReply, ClientError> {
        let session_id = self.ensure_session()?;
        self.next_request = self.next_request.saturating_add(1);
        let request_id = format!("mcp-{}", self.next_request);
        let mut object = Map::new();
        object.insert("type".to_owned(), json!("admin"));
        object.insert("id".to_owned(), json!(&request_id));
        object.insert(
            "admin_version".to_owned(),
            json!(crate::admin::ADMIN_VERSION),
        );
        object.insert("op".to_owned(), json!(op));
        object.insert("session_id".to_owned(), json!(&session_id));
        object.insert("args".to_owned(), Value::Object(args));
        let body = encode_json(&Value::Object(object), "admin request")?;
        self.channel.send_body(body)?;
        let reply_bytes = self.channel.receive_body()?;
        let reply = parse_json(&reply_bytes, "admin reply")?;
        result::map_envelope(reply)
    }
}

impl<C: FrameChannel> ToolClient for UdsClient<C> {
    fn call_tool(&mut self, call: ToolCall) -> Result<ToolReply, ClientError> {
        self.invoke_raw(&call.method, call.arguments, call.deadline_ms)
    }

    fn call_admin(&mut self, op: &str, args: Map<String, Value>) -> Result<ToolReply, ClientError> {
        self.admin_raw(op, args)
    }
}

/// Resolve the outbound `deadline_ms`, defaulting only when the agent omits it.
#[must_use]
pub fn resolve_deadline(provided: Option<i64>) -> i64 {
    provided.unwrap_or(DEFAULT_DEADLINE_MS)
}

/// Encode one JSON value with a typed failure message.
fn encode_json(value: &Value, what: &str) -> Result<Vec<u8>, ClientError> {
    serde_json::to_vec(value)
        .map_err(|_| ClientError::unavailable(format!("cannot encode the {what}")))
}

/// Parse one JSON reply with a typed failure message.
fn parse_json(bytes: &[u8], what: &str) -> Result<Value, ClientError> {
    serde_json::from_slice(bytes)
        .map_err(|_| ClientError::unavailable(format!("the {what} is not valid JSON")))
}

#[cfg(test)]
mod tests;

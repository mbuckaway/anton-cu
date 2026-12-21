// SPDX-License-Identifier: LicenseRef-Proprietary

//! The record/replay MCP front-end: the four frozen recording tools and
//! `elicitation/create` consent before any start is forwarded.
//!
//! The front-end speaks line-delimited JSON-RPC 2.0 over stdio. Before it
//! forwards `event_stream_start` or `event_stream_start_task` over UDS, it
//! writes an `elicitation/create` request and holds the start until the client
//! answers. A denial, cancellation or unanswered request forwards nothing.
//! The four tools forward to the `recording.*` admin ops over the one UDS
//! session; the front-end never links the recording engine.

use std::io::{BufRead, Write};

use serde_json::{Map, Value, json};

use super::client::ToolClient;
use super::result::{self, RpcError, error_response, success_response};
use super::server::{
    DIAGNOSTIC_PREFIX, EXIT_FAILURE, EXIT_OK, JSONRPC_VERSION, MCP_PROTOCOL_VERSION, SERVER_NAME,
    jsonrpc_line,
};

/// The recording tool that starts a session recording.
pub const TOOL_EVENT_STREAM_START: &str = "event_stream_start";

/// The recording tool that reports the live recording state.
pub const TOOL_EVENT_STREAM_STATUS: &str = "event_stream_status";

/// The recording tool that stops the live recording session.
pub const TOOL_EVENT_STREAM_STOP: &str = "event_stream_stop";

/// The recording tool that starts a task-scoped recording.
pub const TOOL_EVENT_STREAM_START_TASK: &str = "event_stream_start_task";

/// The four frozen recording tool names, in wire order.
pub const TOOL_NAMES: [&str; 4] = [
    TOOL_EVENT_STREAM_START,
    TOOL_EVENT_STREAM_STATUS,
    TOOL_EVENT_STREAM_STOP,
    TOOL_EVENT_STREAM_START_TASK,
];

/// The admin op that starts a recording session.
const OP_RECORDING_START: &str = "recording.start";

/// The admin op that reports the recording state.
const OP_RECORDING_STATUS: &str = "recording.status";

/// The admin op that stops the live recording session.
const OP_RECORDING_STOP: &str = "recording.stop";

/// One frozen recording tool and its admin-op mapping.
struct ToolMapping {
    /// The frozen tool name.
    name: &'static str,
    /// The admin op that the tool forwards to.
    op: &'static str,
    /// Whether the tool requires `elicitation/create` consent first.
    consent: bool,
}

/// The single mapping table of the four frozen recording tools, in wire order.
const TOOL_MAPPINGS: [ToolMapping; 4] = [
    ToolMapping {
        name: TOOL_EVENT_STREAM_START,
        op: OP_RECORDING_START,
        consent: true,
    },
    ToolMapping {
        name: TOOL_EVENT_STREAM_STATUS,
        op: OP_RECORDING_STATUS,
        consent: false,
    },
    ToolMapping {
        name: TOOL_EVENT_STREAM_STOP,
        op: OP_RECORDING_STOP,
        consent: false,
    },
    ToolMapping {
        name: TOOL_EVENT_STREAM_START_TASK,
        op: OP_RECORDING_START,
        consent: true,
    },
];

/// The JSON-RPC method used to request recording consent.
pub const ELICITATION_CREATE: &str = "elicitation/create";

/// The tool error code returned when recording consent was not granted.
pub const ERROR_CODE_CONSENT_DENIED: &str = "consent_denied";

/// The tool error text returned when recording consent was not granted.
pub const ERROR_CONSENT_DENIED: &str = "recording consent denied";

/// Return the four frozen recording tool names.
#[must_use]
pub fn recording_tool_names() -> &'static [&'static str] {
    &TOOL_NAMES
}

/// Return the mapping table entry for one recording tool name.
fn mapping(tool: &str) -> Option<&'static ToolMapping> {
    TOOL_MAPPINGS.iter().find(|entry| entry.name == tool)
}

/// Report whether `name` is a start tool that requires consent first.
#[must_use]
pub fn requires_consent(name: &str) -> bool {
    mapping(name).is_some_and(|entry| entry.consent)
}

/// Return the tool failure object for a start without granted consent.
#[must_use]
pub fn consent_denied_value() -> Value {
    json!({
        "ok": false,
        "error": ERROR_CONSENT_DENIED,
        "error_code": ERROR_CODE_CONSENT_DENIED,
    })
}

/// Run the blocking record/replay stdio loop until EOF.
///
/// Return [`EXIT_OK`] at EOF and [`EXIT_FAILURE`] when the input or protocol
/// output fails. Diagnostics go to `err` only; `out` carries protocol output.
pub fn run<R: BufRead, W: Write, E: Write>(
    input: R,
    out: &mut W,
    err: &mut E,
    client: &mut dyn ToolClient,
) -> u8 {
    let mut front_end = FrontEnd {
        input,
        out,
        err,
        client,
        consent_seq: 0,
        recording_session: None,
    };
    front_end.serve()
}

/// The fatal stdio failure that ends the loop with [`EXIT_FAILURE`].
struct Fatal;

/// One dispatch failure: a JSON-RPC error or a fatal stream failure.
enum DispatchError {
    /// Encode this error as a JSON-RPC error response.
    Rpc(RpcError),
    /// End the loop with [`EXIT_FAILURE`].
    Fatal,
}

impl From<RpcError> for DispatchError {
    fn from(error: RpcError) -> Self {
        Self::Rpc(error)
    }
}

/// One stdio front-end session with its consent counter and live session id.
struct FrontEnd<'a, R, W, E> {
    input: R,
    out: &'a mut W,
    err: &'a mut E,
    client: &'a mut dyn ToolClient,
    consent_seq: u32,
    recording_session: Option<String>,
}

impl<R: BufRead, W: Write, E: Write> FrontEnd<'_, R, W, E> {
    /// Read request lines until EOF.
    fn serve(&mut self) -> u8 {
        let mut line = String::new();
        loop {
            line.clear();
            match self.input.read_line(&mut line) {
                Ok(0) => return EXIT_OK,
                Ok(_) => {}
                Err(error) => {
                    self.diagnostic(&format!("input failed: {:?}", error.kind()));
                    return EXIT_FAILURE;
                }
            }
            let trimmed = line.trim_end_matches(['\n', '\r']);
            match self.handle_line(trimmed) {
                Ok(Some(response)) => {
                    if self.write_response(&response).is_err() {
                        return EXIT_FAILURE;
                    }
                }
                Ok(None) => {}
                Err(Fatal) => return EXIT_FAILURE,
            }
        }
    }

    /// Parse and handle one request line.
    fn handle_line(&mut self, line: &str) -> Result<Option<Value>, Fatal> {
        let parsed = match serde_json::from_str::<Value>(line) {
            Ok(value) => value,
            Err(_) => {
                self.diagnostic("parse error");
                return Ok(Some(error_response(
                    &Value::Null,
                    &RpcError::new(result::RPC_PARSE_ERROR, "Parse error"),
                )));
            }
        };
        let Some(object) = parsed.as_object() else {
            self.diagnostic("invalid request");
            return Ok(Some(error_response(
                &Value::Null,
                &RpcError::new(result::RPC_INVALID_REQUEST, "Invalid Request"),
            )));
        };
        let id = object.get("id").cloned();
        let method = match object.get("method").and_then(Value::as_str) {
            Some(method)
                if !method.is_empty()
                    && object.get("jsonrpc").and_then(Value::as_str) == Some(JSONRPC_VERSION) =>
            {
                method.to_owned()
            }
            _ => {
                self.diagnostic("invalid request");
                return Ok(Some(error_response(
                    &id.unwrap_or(Value::Null),
                    &RpcError::new(result::RPC_INVALID_REQUEST, "Invalid Request"),
                )));
            }
        };
        let Some(id) = id else {
            return Ok(None);
        };
        let params = object.get("params").cloned().unwrap_or(Value::Null);
        match self.dispatch(&method, params) {
            Ok(value) => Ok(Some(success_response(&id, value))),
            Err(DispatchError::Rpc(error)) => {
                self.diagnostic(&format!("error {}: {}", error.code(), error.message()));
                Ok(Some(error_response(&id, &error)))
            }
            Err(DispatchError::Fatal) => Err(Fatal),
        }
    }

    /// Dispatch one valid JSON-RPC method.
    fn dispatch(&mut self, method: &str, params: Value) -> Result<Value, DispatchError> {
        match method {
            "initialize" => Ok(initialize_result()),
            "notifications/initialized" => Ok(json!({})),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(tools_result()),
            "tools/call" => self.call_tool(params),
            _ => Err(RpcError::new(
                result::RPC_METHOD_NOT_FOUND,
                format!("Method not found: {method}"),
            )
            .into()),
        }
    }

    /// Validate `tools/call` params, ask consent for a start, then forward.
    fn call_tool(&mut self, params: Value) -> Result<Value, DispatchError> {
        let Some(object) = params.as_object() else {
            return Err(RpcError::new(
                result::RPC_INVALID_PARAMS,
                "tools/call params must be an object",
            )
            .into());
        };
        let name = match object.get("name").and_then(Value::as_str) {
            Some(name) => name.to_owned(),
            None => {
                return Err(RpcError::new(
                    result::RPC_INVALID_PARAMS,
                    "tools/call requires a string name",
                )
                .into());
            }
        };
        let Some(entry) = mapping(&name) else {
            return Err(
                RpcError::new(result::RPC_INVALID_PARAMS, format!("unknown tool: {name}")).into(),
            );
        };
        if !matches!(
            object.get("arguments"),
            None | Some(Value::Null) | Some(Value::Object(_))
        ) {
            return Ok(result::malformed_arguments());
        }
        validate_deadline(object)?;
        if entry.consent && !self.consent(entry.name)? {
            return Ok(consent_denied_value());
        }
        let args = self.admin_args(entry);
        let value = self
            .client
            .call_admin(entry.op, args)
            .map_err(|error| RpcError::from_client(&error))?;
        if entry.op == OP_RECORDING_START {
            self.remember_session(&value);
        }
        Ok(value)
    }

    /// Build the admin args for one recording tool.
    fn admin_args(&self, entry: &ToolMapping) -> Map<String, Value> {
        let mut args = Map::new();
        if entry.consent {
            args.insert("consent".to_owned(), Value::Bool(true));
        }
        if entry.name == TOOL_EVENT_STREAM_START_TASK {
            args.insert("task_only".to_owned(), Value::Bool(true));
        }
        let stop_session = if entry.op == OP_RECORDING_STOP {
            self.recording_session.as_deref()
        } else {
            None
        };
        if let Some(session_id) = stop_session {
            args.insert(
                "session_id".to_owned(),
                Value::String(session_id.to_owned()),
            );
        }
        args
    }

    /// Remember the session id from a start reply.
    fn remember_session(&mut self, value: &Value) {
        if let Some(session_id) = value.get("session_id").and_then(Value::as_str) {
            self.recording_session = Some(session_id.to_owned());
        }
    }

    /// Ask for recording consent and return whether the client accepted.
    fn consent(&mut self, tool: &str) -> Result<bool, DispatchError> {
        self.consent_seq = self.consent_seq.saturating_add(1);
        let consent_id = format!("consent-{}", self.consent_seq);
        let request = elicitation_request(&consent_id, tool);
        if self.write_response(&request).is_err() {
            return Err(DispatchError::Fatal);
        }
        match self.await_consent(&consent_id) {
            Ok(accepted) => Ok(accepted),
            Err(Fatal) => Err(DispatchError::Fatal),
        }
    }

    /// Read the consent response matching `consent_id`.
    fn await_consent(&mut self, consent_id: &str) -> Result<bool, Fatal> {
        let mut line = String::new();
        match self.input.read_line(&mut line) {
            Ok(0) => return Ok(false),
            Ok(_) => {}
            Err(error) => {
                self.diagnostic(&format!("input failed: {:?}", error.kind()));
                return Err(Fatal);
            }
        }
        let trimmed = line.trim_end_matches(['\n', '\r']);
        let Ok(reply) = serde_json::from_str::<Value>(trimmed) else {
            self.diagnostic("invalid consent response");
            return Ok(false);
        };
        if reply.get("id").and_then(Value::as_str) != Some(consent_id) {
            self.diagnostic("consent response id mismatch");
            return Ok(false);
        }
        let action = reply
            .get("result")
            .and_then(|result| result.get("action"))
            .and_then(Value::as_str);
        Ok(action == Some("accept"))
    }

    /// Write one protocol line and flush it.
    fn write_response(&mut self, response: &Value) -> Result<(), ()> {
        let line = match jsonrpc_line(response) {
            Ok(line) => line,
            Err(_) => {
                self.diagnostic("response could not be encoded");
                return Err(());
            }
        };
        let result = self
            .out
            .write_all(line.as_bytes())
            .and_then(|()| self.out.flush());
        match result {
            Ok(()) => Ok(()),
            Err(error) => {
                self.diagnostic(&format!("output failed: {:?}", error.kind()));
                Err(())
            }
        }
    }

    /// Write one diagnostic line to stderr.
    fn diagnostic(&mut self, message: &str) {
        let _ = writeln!(self.err, "{DIAGNOSTIC_PREFIX}{message}");
    }
}

/// Validate the optional integer `deadline_ms` of a `tools/call`.
///
/// The admin envelope carries no deadline, so the recording front-end accepts
/// the field and does not forward it.
fn validate_deadline(object: &Map<String, Value>) -> Result<(), RpcError> {
    match object.get("deadline_ms") {
        None | Some(Value::Null) => Ok(()),
        Some(Value::Number(number)) => match number.as_i64() {
            Some(_) => Ok(()),
            None => Err(RpcError::new(
                result::RPC_INVALID_PARAMS,
                "deadline_ms must be an integer",
            )),
        },
        Some(_) => Err(RpcError::new(
            result::RPC_INVALID_PARAMS,
            "deadline_ms must be an integer",
        )),
    }
}

/// Build the `initialize` result.
fn initialize_result() -> Value {
    json!({
        "protocolVersion": MCP_PROTOCOL_VERSION,
        "capabilities": {"tools": {}, "elicitation": {}},
        "serverInfo": {
            "name": SERVER_NAME,
            "version": env!("CARGO_PKG_VERSION"),
        },
    })
}

/// Build the four-tool `tools/list` result.
fn tools_result() -> Value {
    let tools: Vec<Value> = recording_tool_names()
        .iter()
        .map(|name| json!({"name": name, "inputSchema": {"type": "object"}}))
        .collect();
    json!({"tools": tools})
}

/// Build one `elicitation/create` request for `tool`.
fn elicitation_request(consent_id: &str, tool: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": consent_id,
        "method": ELICITATION_CREATE,
        "params": {
            "message": format!("Allow {tool} to record the session?"),
            "requestedSchema": {
                "type": "object",
                "properties": {
                    "action": {
                        "type": "string",
                        "enum": ["accept", "decline", "cancel"],
                    },
                },
                "required": ["action"],
            },
        },
    })
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: MIT

//! The line-delimited JSON-RPC 2.0 stdio loop.
//!
//! One request line in, one response line out. Malformed input becomes a
//! JSON-RPC error; EOF returns the success exit code. Standard output carries
//! protocol responses only, and diagnostics go to standard error.

use std::io::{BufRead, Write};

use serde_json::{Map, Value, json};

use super::client::{ToolCall, ToolClient};
use super::recording::{self, CallError, RecordingState};
use super::result::{self, RpcError, ToolReply, error_response, success_response};
use super::tools;

/// The MCP protocol version advertised by `initialize`.
pub const MCP_PROTOCOL_VERSION: &str = "2024-11-05";

/// The server name advertised by `initialize`.
pub const SERVER_NAME: &str = "anton-cu";

/// The JSON-RPC version string.
pub const JSONRPC_VERSION: &str = "2.0";

/// The process exit code at stdin EOF or after a handled request line.
pub const EXIT_OK: u8 = 0;

/// The process exit code when the input or output stream fails.
pub const EXIT_FAILURE: u8 = 1;

/// The stderr prefix of every diagnostic line.
pub const DIAGNOSTIC_PREFIX: &str = "anton-cu mcp: ";

/// Run the blocking stdio loop until EOF.
///
/// Return [`EXIT_OK`] at EOF and [`EXIT_FAILURE`] when the input cannot be
/// read or the protocol output cannot be written. Diagnostics are written to
/// `err` only.
pub fn run<R: BufRead, W: Write, E: Write>(
    mut input: R,
    out: &mut W,
    err: &mut E,
    client: &mut dyn ToolClient,
) -> u8 {
    let mut state = RecordingState::default();
    let mut line = String::new();
    loop {
        line.clear();
        match input.read_line(&mut line) {
            Ok(0) => return EXIT_OK,
            Ok(_) => {}
            Err(error) => {
                diagnostic(err, &format!("input failed: {:?}", error.kind()));
                return EXIT_FAILURE;
            }
        }
        let trimmed = line.trim_end_matches(['\n', '\r']);
        let response = match handle_line(
            trimmed, &mut input, &mut *out, &mut *err, client, &mut state,
        ) {
            Ok(response) => response,
            Err(Fatal) => return EXIT_FAILURE,
        };
        let Some(response) = response else {
            continue;
        };
        if write_response(out, err, &response).is_err() {
            return EXIT_FAILURE;
        }
    }
}

/// The fatal stdio failure that ends the loop with [`EXIT_FAILURE`].
struct Fatal;

/// Encode one response value as a compact JSON line with a trailing newline.
///
/// # Errors
///
/// Return the `serde_json` error when the value cannot be encoded.
pub(crate) fn jsonrpc_line(value: &Value) -> Result<String, serde_json::Error> {
    let mut text = serde_json::to_string(value)?;
    text.push('\n');
    Ok(text)
}

/// Write one response line and flush it.
fn write_response<W: Write, E: Write>(
    out: &mut W,
    err: &mut E,
    response: &Value,
) -> Result<(), ()> {
    let line = match jsonrpc_line(response) {
        Ok(line) => line,
        Err(_) => {
            diagnostic(err, "response could not be encoded");
            return Err(());
        }
    };
    match out.write_all(line.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => Ok(()),
        Err(error) => {
            diagnostic(err, &format!("output failed: {:?}", error.kind()));
            Err(())
        }
    }
}

/// Write one diagnostic line to stderr.
fn diagnostic(err: &mut impl Write, message: &str) {
    let _ = writeln!(err, "{DIAGNOSTIC_PREFIX}{message}");
}

/// Parse and handle one request line, returning its response when one is due.
fn handle_line<R: BufRead, W: Write, E: Write>(
    line: &str,
    input: &mut R,
    out: &mut W,
    err: &mut E,
    client: &mut dyn ToolClient,
    state: &mut RecordingState,
) -> Result<Option<Value>, Fatal> {
    let parsed = match serde_json::from_str::<Value>(line) {
        Ok(value) => value,
        Err(_) => {
            diagnostic(err, "parse error");
            return Ok(Some(error_response(
                &Value::Null,
                &RpcError::new(result::RPC_PARSE_ERROR, "Parse error"),
            )));
        }
    };
    let Some(object) = parsed.as_object() else {
        diagnostic(err, "invalid request");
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
            method
        }
        _ => {
            diagnostic(err, "invalid request");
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
    match dispatch(method, params, input, out, err, client, state) {
        Ok(value) => Ok(Some(success_response(&id, value))),
        Err(CallError::Rpc(error)) => {
            diagnostic(err, &format!("error {}: {}", error.code(), error.message()));
            Ok(Some(error_response(&id, &error)))
        }
        Err(CallError::Fatal) => Err(Fatal),
    }
}

/// Dispatch one valid JSON-RPC method.
fn dispatch<R: BufRead, W: Write, E: Write>(
    method: &str,
    params: Value,
    input: &mut R,
    out: &mut W,
    err: &mut E,
    client: &mut dyn ToolClient,
    state: &mut RecordingState,
) -> Result<Value, CallError> {
    match method {
        "initialize" => Ok(initialize_result()),
        "notifications/initialized" => Ok(json!({})),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools_list()})),
        "tools/call" => call_tool(params, input, out, err, client, state),
        _ => Err(RpcError::new(
            result::RPC_METHOD_NOT_FOUND,
            format!("Method not found: {method}"),
        )
        .into()),
    }
}

/// Return every active tool and the four recording tools.
fn tools_list() -> Vec<Value> {
    let mut entries = tools::catalogue();
    entries.extend(recording::tool_entries());
    entries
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

/// Validate `tools/call` params and route the call to the client.
fn call_tool<R: BufRead, W: Write, E: Write>(
    params: Value,
    input: &mut R,
    out: &mut W,
    err: &mut E,
    client: &mut dyn ToolClient,
    state: &mut RecordingState,
) -> Result<Value, CallError> {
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
    if recording::is_recording_tool(&name) {
        return recording::call_recording_tool(state, input, out, err, client, &name, object);
    }
    if !tools::is_tool(&name) {
        return Err(
            RpcError::new(result::RPC_INVALID_PARAMS, format!("unknown tool: {name}")).into(),
        );
    }
    let arguments = match object.get("arguments") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(arguments)) => arguments.clone(),
        Some(_) => return Ok(result::call_tool_result(result::malformed_arguments())),
    };
    let deadline_ms = parse_deadline(object)?;
    let call = ToolCall {
        method: name,
        arguments,
        deadline_ms,
    };
    client
        .call_tool(call)
        .map(ToolReply::into_mcp_result)
        .map_err(|error| RpcError::from_client(&error).into())
}

/// Parse the optional integer `deadline_ms` of a `tools/call`.
fn parse_deadline(object: &Map<String, Value>) -> Result<Option<i64>, RpcError> {
    match object.get("deadline_ms") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) => number.as_i64().map(Some).ok_or_else(|| {
            RpcError::new(result::RPC_INVALID_PARAMS, "deadline_ms must be an integer")
        }),
        Some(_) => Err(RpcError::new(
            result::RPC_INVALID_PARAMS,
            "deadline_ms must be an integer",
        )),
    }
}

#[cfg(test)]
mod tests;

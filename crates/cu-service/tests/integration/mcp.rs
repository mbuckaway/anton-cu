// SPDX-License-Identifier: LicenseRef-Proprietary

//! `mcp07`: the MCP front-end crosses the real UDS socket.
//!
//! A real Unix-domain listener serves two front-end sessions. The first
//! front-end is dropped without a close to model a crash; the second runs the
//! full stdio loop over the same socket. The fake service computes `list_apps`
//! through the real `cu-core` tool with `TestPlatform`, checks the handshake
//! (`ANTON-CU-UDS-1`, version 1, the runtime token), supplies one session per
//! connection and enforces the service's strict positive `deadline_ms`.
//!
//! The front-end supplies the 180 s default only when the agent omits a
//! deadline; an explicit zero is forwarded for the service's `invalid_request`.

use std::io;
use std::os::unix::net::{UnixListener, UnixStream};
use std::thread;

use cu_core::paths::InstallPaths;
use cu_core::test_platform::TestPlatform;
use cu_core::tools::list_apps;
use cu_core::uds::conn::Connection;
use cu_core::uds::token::Token;
use cu_service::mcp::client::{ToolCall, ToolClient, UdsClient};
use cu_service::mcp::server::run;
use serde_json::{Value, json};

const TOKEN: &str = "01234567-89ab-cdef-0123-456789abcdef";
const DEFAULT_DEADLINE_MS: i64 = 180_000;

fn expected_list_apps_value() -> Value {
    let args = list_apps::Args::default();
    list_apps::run(&TestPlatform::new(), &args).into_value()
}

fn list_apps_value(request: &Value) -> Result<Value, String> {
    let arguments = request
        .get("arguments")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let args = list_apps::Args::from_arguments(&arguments)
        .map_err(|error| format!("arguments: {error}"))?;
    Ok(list_apps::run(&TestPlatform::new(), &args).into_value())
}

fn hello_ok(request: &Value) -> bool {
    let protocol_ok = request.get("protocol").and_then(Value::as_str) == Some("ANTON-CU-UDS-1");
    let version_ok = request
        .get("versions")
        .and_then(Value::as_array)
        .is_some_and(|items| items.iter().any(|item| item.as_i64() == Some(1)));
    let token_ok = request.get("token").and_then(Value::as_str) == Some(TOKEN);
    protocol_ok && version_ok && token_ok
}

fn serve_request(request: &Value, index: usize, session_id: &str) -> Result<Value, String> {
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    match request.get("type").and_then(Value::as_str) {
        Some("hello") => {
            if !hello_ok(request) {
                return Err(format!("invalid hello on connection {index}: {request}"));
            }
            Ok(json!({
                "id": id,
                "ok": true,
                "protocol": "ANTON-CU-UDS-1",
                "version": 1,
                "session_id": session_id,
            }))
        }
        Some("invoke") => {
            let supplied_session = request.get("session_id").and_then(Value::as_str);
            if supplied_session != Some(session_id) {
                return Err(format!("session mismatch on connection {index}: {request}"));
            }
            let deadline_ms = request
                .get("deadline_ms")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            if deadline_ms <= 0 {
                return Ok(json!({
                    "id": id,
                    "ok": false,
                    "error_code": "invalid_request",
                    "error": "deadline_ms must be a positive integer",
                }));
            }
            let method = request.get("method").and_then(Value::as_str).unwrap_or("");
            if method != "list_apps" {
                return Err(format!("unexpected method on connection {index}: {method}"));
            }
            let value = list_apps_value(request)?;
            let ok = value.get("ok").and_then(Value::as_bool).unwrap_or(true);
            Ok(json!({
                "id": id,
                "ok": ok,
                "request_id": request.get("request_id").cloned().unwrap_or(Value::Null),
                "session_id": session_id,
                "value": value,
                "attachments": [],
            }))
        }
        _ => Err(format!(
            "unexpected request on connection {index}: {request}"
        )),
    }
}

fn serve_connection(
    stream: UnixStream,
    index: usize,
    session_id: &str,
    records: &mut Vec<(usize, Value)>,
) -> Result<(), String> {
    let mut connection = Connection::new(stream);
    while let Ok(body) = connection.read_frame() {
        let request: Value =
            serde_json::from_slice(&body).map_err(|error| format!("request JSON: {error}"))?;
        records.push((index, request.clone()));
        let response = serve_request(&request, index, session_id)?;
        let bytes =
            serde_json::to_vec(&response).map_err(|error| format!("response JSON: {error}"))?;
        connection
            .send(&bytes)
            .map_err(|error| format!("send: {error}"))?;
    }
    Ok(())
}

fn serve_two(listener: UnixListener) -> Result<Vec<(usize, Value)>, String> {
    let mut records = Vec::new();
    for index in 0..2 {
        let session_id = format!("session-{}", index + 1);
        let (stream, _) = listener
            .accept()
            .map_err(|error| format!("accept: {error}"))?;
        serve_connection(stream, index, &session_id, &mut records)?;
    }
    Ok(records)
}

fn parse_lines(out: &str) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    out.lines()
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}

fn record_at(records: &[(usize, Value)], index: usize) -> (usize, Value) {
    records
        .get(index)
        .cloned()
        .unwrap_or((usize::MAX, Value::Null))
}

#[test]
fn mcp07_mcp_over_uds() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a real UDS listener and two sessions' worth of token state.
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    paths.write_token(&Token::parse(TOKEN.as_bytes())?)?;
    let listener = UnixListener::bind(paths.runtime_socket())?;
    let server = thread::spawn(move || serve_two(listener));

    // Act: the first front-end calls once and drops without a close (a crash).
    let mut crashed = UdsClient::connect(&paths)?;
    let crashed_value = crashed.call_tool(ToolCall {
        method: "list_apps".to_owned(),
        arguments: serde_json::Map::new(),
        deadline_ms: None,
    });
    drop(crashed);

    // Act: a second front-end loop continues over the same socket.
    let input = format!(
        "{}\n{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": "default",
            "method": "tools/call",
            "params": {"name": "list_apps", "arguments": {}},
        }),
        json!({
            "jsonrpc": "2.0",
            "id": "zero",
            "method": "tools/call",
            "params": {"name": "list_apps", "arguments": {}, "deadline_ms": 0},
        })
    );
    let mut client = UdsClient::connect(&paths)?;
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = run(
        io::Cursor::new(input.as_bytes()),
        &mut out,
        &mut err,
        &mut client,
    );
    drop(client);
    let records = server
        .join()
        .map_err(|_| io::Error::other("server thread panicked"))?
        .map_err(io::Error::other)?;
    let out_text = String::from_utf8(out)?;
    let err_text = String::from_utf8(err)?;
    let lines = parse_lines(&out_text)?;

    // Assert: the crashed session's call returned the real tool value over UDS.
    assert_eq!(crashed_value, Ok(expected_list_apps_value()));
    // Assert: the surviving front-end got the default-deadline result and the
    // strict-service refusal for the explicit zero deadline.
    assert_eq!(code, 0);
    assert_eq!(lines.len(), 2);
    let default_reply = lines.first().cloned().unwrap_or(Value::Null);
    assert_eq!(default_reply["id"], json!("default"));
    assert_eq!(default_reply["result"], expected_list_apps_value());
    assert_eq!(default_reply.get("error"), None);
    let zero_reply = lines.get(1).cloned().unwrap_or(Value::Null);
    assert_eq!(zero_reply["id"], json!("zero"));
    assert_eq!(zero_reply.get("result"), None);
    assert_eq!(zero_reply["error"]["code"], json!(-32000));
    assert_eq!(
        zero_reply["error"]["message"],
        json!("deadline_ms must be a positive integer")
    );
    assert_eq!(
        zero_reply["error"]["data"],
        json!({"error_code": "invalid_request"})
    );
    assert_eq!(
        err_text,
        "anton-cu mcp: error -32000: deadline_ms must be a positive integer\n"
    );
    assert!(!out_text.contains("anton-cu mcp:"));

    // Assert: the call crossed the real socket in two separate sessions.
    assert_eq!(records.len(), 5);
    let (first_index, first_hello) = record_at(&records, 0);
    assert_eq!(first_index, 0);
    assert_eq!(first_hello["type"], json!("hello"));
    assert_eq!(first_hello["protocol"], json!("ANTON-CU-UDS-1"));
    assert_eq!(first_hello["versions"], json!([1]));
    assert_eq!(first_hello["token"], json!(TOKEN));
    let (first_invoke_index, first_invoke) = record_at(&records, 1);
    assert_eq!(first_invoke_index, 0);
    assert_eq!(first_invoke["type"], json!("invoke"));
    assert_eq!(first_invoke["method"], json!("list_apps"));
    assert_eq!(first_invoke["session_id"], json!("session-1"));
    assert_eq!(first_invoke["deadline_ms"], json!(DEFAULT_DEADLINE_MS));
    let (second_index, second_hello) = record_at(&records, 2);
    assert_eq!(second_index, 1);
    assert_eq!(second_hello["type"], json!("hello"));
    assert_eq!(second_hello["protocol"], json!("ANTON-CU-UDS-1"));
    assert_eq!(second_hello["versions"], json!([1]));
    assert_eq!(second_hello["token"], json!(TOKEN));
    let (second_invoke_index, second_invoke) = record_at(&records, 3);
    assert_eq!(second_invoke_index, 1);
    assert_eq!(second_invoke["type"], json!("invoke"));
    assert_eq!(second_invoke["method"], json!("list_apps"));
    assert_eq!(second_invoke["session_id"], json!("session-2"));
    assert_eq!(second_invoke["deadline_ms"], json!(DEFAULT_DEADLINE_MS));
    let (zero_invoke_index, zero_invoke) = record_at(&records, 4);
    assert_eq!(zero_invoke_index, 1);
    assert_eq!(zero_invoke["type"], json!("invoke"));
    assert_eq!(zero_invoke["session_id"], json!("session-2"));
    assert_eq!(zero_invoke["deadline_ms"], json!(0));
    Ok(())
}

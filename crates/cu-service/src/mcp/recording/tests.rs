// SPDX-License-Identifier: MIT

//! Unit tests for the record/replay MCP front-end: the four frozen recording
//! tool names, `elicitation/create` consent-before-start and the JSON-RPC loop.

use std::io::{self, Read};

use mockall::predicate::eq;
use serde_json::{Map, Value, json};

use super::{
    ELICITATION_CREATE, ERROR_CODE_CONSENT_DENIED, ERROR_CONSENT_DENIED, TOOL_MAPPINGS, TOOL_NAMES,
    consent_denied_value, recording_tool_names, requires_consent, run,
};
use crate::mcp::client::{ClientError, MockToolClient};
use crate::mcp::result::{ERROR_CODE_INVALID_ARGUMENTS, ERROR_MALFORMED_ARGUMENTS, ToolReply};
use crate::mcp::server::{
    DIAGNOSTIC_PREFIX, EXIT_FAILURE, EXIT_OK, MCP_PROTOCOL_VERSION, SERVER_NAME,
};

fn arguments(pairs: &[(&str, Value)]) -> Map<String, Value> {
    let mut map = Map::new();
    for (key, value) in pairs {
        map.insert((*key).to_owned(), value.clone());
    }
    map
}

fn run_lines(input: &str, client: &mut MockToolClient) -> (u8, String, String) {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = run(
        io::Cursor::new(input.as_bytes()),
        &mut out,
        &mut err,
        client,
    );
    (
        code,
        String::from_utf8(out).unwrap_or_default(),
        String::from_utf8(err).unwrap_or_default(),
    )
}

fn parse_lines(out: &str) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    out.lines()
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}

fn first_line(out: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let lines = parse_lines(out)?;
    lines
        .first()
        .cloned()
        .ok_or_else(|| io::Error::other("no output line").into())
}

/// Build the MCP `CallToolResult` envelope with one text block holding `payload`.
fn call_tool_envelope(payload: &Value) -> Value {
    let is_error = payload.get("ok").and_then(Value::as_bool) == Some(false);
    json!({
        "content": [
            {"type": "text", "text": serde_json::to_string(payload).expect("payload json")},
        ],
        "isError": is_error,
    })
}

/// Assert the `CallToolResult` envelope shape and return the parsed payload.
fn assert_call_tool_result(result: &Value) -> Value {
    let object = result.as_object().expect("envelope object");
    assert_eq!(object.len(), 2);
    assert_eq!(result.get("attachments"), None);
    let content = result["content"].as_array().expect("content array");
    assert_eq!(content.len(), 1);
    assert_eq!(content[0]["type"], json!("text"));
    let text = content[0]["text"].as_str().expect("text content");
    let payload: Value = serde_json::from_str(text).expect("payload json");
    let is_error = payload.get("ok").and_then(Value::as_bool) == Some(false);
    assert_eq!(result["isError"], json!(is_error));
    payload
}

fn expect_admin(
    client: &mut MockToolClient,
    op: &str,
    arguments: &Map<String, Value>,
    result: Result<Value, ClientError>,
) {
    let reply = result.map(ToolReply::value_only);
    client
        .expect_call_admin()
        .with(eq(op.to_owned()), eq(arguments.clone()))
        .times(1)
        .returning(move |_, _| reply.clone());
}

fn start_request(method: &str, arguments: Map<String, Value>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": "start",
        "method": "tools/call",
        "params": {"name": method, "arguments": arguments},
    })
}

fn consent_reply(id: &str, action: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"action": action}})
}

fn expected_elicitation_request(id: &str, tool: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "elicitation/create",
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

fn expected_consent_denied() -> Value {
    json!({
        "ok": false,
        "error": "recording consent denied",
        "error_code": "consent_denied",
    })
}

fn two_line_input(request: &Value, reply: &Value) -> String {
    format!("{request}\n{reply}\n")
}

fn assert_error_response(response: &Value, id: Value, code: i64, message: &str) {
    assert_eq!(response["jsonrpc"], json!("2.0"));
    assert_eq!(response["id"], id);
    assert_eq!(response["error"]["code"], json!(code));
    assert_eq!(response["error"]["message"], json!(message));
    assert_eq!(response.get("result"), None);
}

#[test]
fn test_recording_tool_names_returns_the_four_frozen_names() {
    // Arrange
    let expected = [
        "event_stream_start",
        "event_stream_status",
        "event_stream_stop",
        "event_stream_start_task",
    ];

    // Act
    let names = recording_tool_names();

    // Assert
    assert_eq!(names, expected.as_slice());
    assert_eq!(TOOL_NAMES, expected);
    assert_eq!(ELICITATION_CREATE, "elicitation/create");
}

#[test]
fn test_recording_mapping_table_names_match_the_frozen_tool_names() {
    // Arrange
    let expected = TOOL_NAMES;

    // Act
    let names = TOOL_MAPPINGS.map(|entry| entry.name);

    // Assert
    assert_eq!(names, expected);
}

#[test]
fn test_recording_requires_consent_start_returns_true() {
    // Arrange
    let name = "event_stream_start";

    // Act
    let result = requires_consent(name);

    // Assert
    assert!(result);
}

#[test]
fn test_recording_requires_consent_start_task_returns_true() {
    // Arrange
    let name = "event_stream_start_task";

    // Act
    let result = requires_consent(name);

    // Assert
    assert!(result);
}

#[test]
fn test_recording_requires_consent_status_returns_false() {
    // Arrange
    let name = "event_stream_status";

    // Act
    let result = requires_consent(name);

    // Assert
    assert!(!result);
}

#[test]
fn test_recording_requires_consent_stop_returns_false() {
    // Arrange
    let name = "event_stream_stop";

    // Act
    let result = requires_consent(name);

    // Assert
    assert!(!result);
}

#[test]
fn test_recording_requires_consent_unknown_tool_returns_false() {
    // Arrange
    let name = "bogus";

    // Act
    let result = requires_consent(name);

    // Assert
    assert!(!result);
}

#[test]
fn test_recording_consent_denied_value_is_the_tool_failure_object() {
    // Arrange
    let expected = expected_consent_denied();

    // Act
    let value = consent_denied_value();

    // Assert
    assert_eq!(value, expected);
    assert_eq!(ERROR_CODE_CONSENT_DENIED, "consent_denied");
    assert_eq!(ERROR_CONSENT_DENIED, "recording consent denied");
}

#[test]
fn test_recording_run_eof_returns_ok_without_output() {
    // Arrange
    let mut client = MockToolClient::new();

    // Act
    let (code, out, err) = run_lines("", &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(out, "");
    assert_eq!(err, "");
}

#[test]
fn test_recording_run_input_failure_returns_failure_and_diagnostic()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("write-only.in");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)?;
    let input = io::BufReader::new(file);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let mut client = MockToolClient::new();

    // Act
    let code = run(input, &mut out, &mut err, &mut client);

    // Assert
    assert_eq!(code, EXIT_FAILURE);
    assert_eq!(out, Vec::<u8>::new());
    let err_text = String::from_utf8(err)?;
    assert!(err_text.starts_with(&format!("{DIAGNOSTIC_PREFIX}input failed: ")));
    Ok(())
}

#[test]
fn test_recording_run_output_failure_returns_failure_and_logs_to_stderr()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("read-only.out");
    std::fs::write(&path, b"")?;
    let mut out = std::fs::File::open(&path)?;
    let mut err = Vec::new();
    let mut client = MockToolClient::new();
    let input = json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}).to_string();

    // Act
    let code = run(
        io::Cursor::new(input.as_bytes()),
        &mut out,
        &mut err,
        &mut client,
    );

    // Assert
    assert_eq!(code, EXIT_FAILURE);
    let err_text = String::from_utf8(err)?;
    assert!(err_text.starts_with(&format!("{DIAGNOSTIC_PREFIX}output failed: ")));
    Ok(())
}

#[test]
fn test_recording_run_malformed_json_returns_parse_error() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let mut client = MockToolClient::new();

    // Act
    let (code, out, err) = run_lines("not json\n", &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_error_response(&response, Value::Null, -32700, "Parse error");
    assert_eq!(err, format!("{DIAGNOSTIC_PREFIX}parse error\n"));
    Ok(())
}

#[test]
fn test_recording_run_non_object_returns_invalid_request() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let mut client = MockToolClient::new();

    // Act
    let (code, out, err) = run_lines("[]\n", &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_error_response(&response, Value::Null, -32600, "Invalid Request");
    assert_eq!(err, format!("{DIAGNOSTIC_PREFIX}invalid request\n"));
    Ok(())
}

#[test]
fn test_recording_run_missing_method_returns_invalid_request_with_id()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!("{}\n", json!({"jsonrpc": "2.0", "id": 7}));

    // Act
    let (code, out, _err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_error_response(&response, json!(7), -32600, "Invalid Request");
    Ok(())
}

#[test]
fn test_recording_run_wrong_jsonrpc_version_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!("{}\n", json!({"jsonrpc": "1.0", "id": 8, "method": "ping"}));

    // Act
    let (code, out, _err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_error_response(&response, json!(8), -32600, "Invalid Request");
    Ok(())
}

#[test]
fn test_recording_run_empty_method_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!("{}\n", json!({"jsonrpc": "2.0", "id": 9, "method": ""}));

    // Act
    let (code, out, _err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_error_response(&response, json!(9), -32600, "Invalid Request");
    Ok(())
}

#[test]
fn test_recording_run_notification_writes_no_line() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(out, "");
    assert_eq!(err, "");
    Ok(())
}

#[test]
fn test_recording_run_unknown_method_returns_method_not_found()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({"jsonrpc": "2.0", "id": 2, "method": "bogus"})
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_error_response(&response, json!(2), -32601, "Method not found: bogus");
    assert_eq!(
        err,
        format!("{DIAGNOSTIC_PREFIX}error -32601: Method not found: bogus\n")
    );
    Ok(())
}

#[test]
fn test_recording_run_ping_returns_empty_result() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!("{}\n", json!({"jsonrpc": "2.0", "id": 3, "method": "ping"}));

    // Act
    let (code, out, _err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_eq!(response["id"], json!(3));
    assert_eq!(response["result"], json!({}));
    Ok(())
}

#[test]
fn test_recording_run_notifications_initialized_with_id_returns_empty_result()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({"jsonrpc": "2.0", "id": "n1", "method": "notifications/initialized"})
    );

    // Act
    let (code, out, _err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_eq!(response["id"], json!("n1"));
    assert_eq!(response["result"], json!({}));
    Ok(())
}

#[test]
fn test_recording_run_initialize_advertises_elicitation_capability()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}})
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    let response = first_line(&out)?;
    assert_eq!(response["id"], json!(1));
    assert_eq!(
        response["result"],
        json!({
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {"tools": {}, "elicitation": {}},
            "serverInfo": {
                "name": SERVER_NAME,
                "version": env!("CARGO_PKG_VERSION"),
            },
        })
    );
    Ok(())
}

#[test]
fn test_recording_run_tools_list_returns_the_four_recording_tools()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({"jsonrpc": "2.0", "id": "list", "method": "tools/list"})
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    let response = first_line(&out)?;
    assert_eq!(response["id"], json!("list"));
    assert_eq!(
        response["result"],
        json!({
            "tools": [
                {"name": "event_stream_start", "inputSchema": {"type": "object"}},
                {"name": "event_stream_status", "inputSchema": {"type": "object"}},
                {"name": "event_stream_stop", "inputSchema": {"type": "object"}},
                {"name": "event_stream_start_task", "inputSchema": {"type": "object"}},
            ],
        })
    );
    Ok(())
}

#[test]
fn test_recording_run_status_forwards_without_consent() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let empty = Map::new();
    let value = json!({"ok": true, "recording": false});
    expect_admin(&mut client, "recording.status", &empty, Ok(value.clone()));
    let input = format!("{}\n", start_request("event_stream_status", Map::new()));

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    let lines = parse_lines(&out)?;
    assert_eq!(
        lines,
        vec![json!({
            "jsonrpc": "2.0",
            "id": "start",
            "result": call_tool_envelope(&value),
        })]
    );
    let response = lines.first().cloned().unwrap_or(Value::Null);
    assert_eq!(response["result"]["isError"], json!(false));
    let payload = assert_call_tool_result(&response["result"]);
    assert_eq!(payload, value);
    Ok(())
}

#[test]
fn test_recording_run_stop_forwards_without_consent() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let empty = Map::new();
    let value = json!({"ok": true, "stopped": true});
    expect_admin(&mut client, "recording.stop", &empty, Ok(value.clone()));
    let input = format!("{}\n", start_request("event_stream_stop", Map::new()));

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    let lines = parse_lines(&out)?;
    assert_eq!(
        lines,
        vec![json!({
            "jsonrpc": "2.0",
            "id": "start",
            "result": call_tool_envelope(&value),
        })]
    );
    let response = lines.first().cloned().unwrap_or(Value::Null);
    assert_eq!(response["result"]["isError"], json!(false));
    let payload = assert_call_tool_result(&response["result"]);
    assert_eq!(payload, value);
    Ok(())
}

#[test]
fn test_recording_run_start_asks_consent_then_forwards_on_accept()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let tool_args = arguments(&[("name", json!("demo"))]);
    let admin_args = arguments(&[("consent", json!(true))]);
    let value = json!({"ok": true, "started": true});
    expect_admin(
        &mut client,
        "recording.start",
        &admin_args,
        Ok(value.clone()),
    );
    let input = two_line_input(
        &start_request("event_stream_start", tool_args),
        &consent_reply("consent-1", "accept"),
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    assert_eq!(
        parse_lines(&out)?,
        vec![
            expected_elicitation_request("consent-1", "event_stream_start"),
            json!({
                "jsonrpc": "2.0",
                "id": "start",
                "result": call_tool_envelope(&value),
            }),
        ]
    );
    Ok(())
}

#[test]
fn test_recording_run_two_starts_use_incrementing_consent_ids()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let start_value = json!({"ok": true, "started": true});
    expect_admin(
        &mut client,
        "recording.start",
        &arguments(&[("consent", json!(true))]),
        Ok(start_value.clone()),
    );
    let task_value = json!({"ok": true, "task_only": true});
    expect_admin(
        &mut client,
        "recording.start",
        &arguments(&[("consent", json!(true)), ("task_only", json!(true))]),
        Ok(task_value.clone()),
    );
    let input = format!(
        "{}\n{}\n{}\n{}\n",
        start_request("event_stream_start", Map::new()),
        consent_reply("consent-1", "accept"),
        start_request("event_stream_start_task", Map::new()),
        consent_reply("consent-2", "accept"),
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    assert_eq!(
        parse_lines(&out)?,
        vec![
            expected_elicitation_request("consent-1", "event_stream_start"),
            json!({
                "jsonrpc": "2.0",
                "id": "start",
                "result": call_tool_envelope(&start_value),
            }),
            expected_elicitation_request("consent-2", "event_stream_start_task"),
            json!({
                "jsonrpc": "2.0",
                "id": "start",
                "result": call_tool_envelope(&task_value),
            }),
        ]
    );
    Ok(())
}

#[test]
fn test_recording_run_start_then_stop_forwards_the_remembered_session_id()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let start_value = json!({"ok": true, "session_id": "rec-1", "started_at_ms": 10});
    let stop_value = json!({"ok": true, "session_id": "rec-1", "ended_at_ms": 20});
    expect_admin(
        &mut client,
        "recording.start",
        &arguments(&[("consent", json!(true))]),
        Ok(start_value.clone()),
    );
    expect_admin(
        &mut client,
        "recording.stop",
        &arguments(&[("session_id", json!("rec-1"))]),
        Ok(stop_value.clone()),
    );
    let stop_request = json!({
        "jsonrpc": "2.0",
        "id": "stop",
        "method": "tools/call",
        "params": {"name": "event_stream_stop", "arguments": {}},
    });
    let input = format!(
        "{}\n{}\n{}\n",
        start_request("event_stream_start", Map::new()),
        consent_reply("consent-1", "accept"),
        stop_request,
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    assert_eq!(
        parse_lines(&out)?,
        vec![
            expected_elicitation_request("consent-1", "event_stream_start"),
            json!({
                "jsonrpc": "2.0",
                "id": "start",
                "result": call_tool_envelope(&start_value),
            }),
            json!({
                "jsonrpc": "2.0",
                "id": "stop",
                "result": call_tool_envelope(&stop_value),
            }),
        ]
    );
    Ok(())
}

#[test]
fn test_recording_run_later_start_without_session_id_keeps_the_remembered_id()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let start_value = json!({"ok": true, "session_id": "rec-1", "started_at_ms": 10});
    let task_value = json!({"ok": true});
    let stop_value = json!({"ok": true, "session_id": "rec-1", "ended_at_ms": 20});
    expect_admin(
        &mut client,
        "recording.start",
        &arguments(&[("consent", json!(true))]),
        Ok(start_value.clone()),
    );
    expect_admin(
        &mut client,
        "recording.start",
        &arguments(&[("consent", json!(true)), ("task_only", json!(true))]),
        Ok(task_value.clone()),
    );
    expect_admin(
        &mut client,
        "recording.stop",
        &arguments(&[("session_id", json!("rec-1"))]),
        Ok(stop_value.clone()),
    );
    let stop_request = json!({
        "jsonrpc": "2.0",
        "id": "stop",
        "method": "tools/call",
        "params": {"name": "event_stream_stop", "arguments": {}},
    });
    let input = format!(
        "{}\n{}\n{}\n{}\n{}\n",
        start_request("event_stream_start", Map::new()),
        consent_reply("consent-1", "accept"),
        start_request("event_stream_start_task", Map::new()),
        consent_reply("consent-2", "accept"),
        stop_request,
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    assert_eq!(
        parse_lines(&out)?,
        vec![
            expected_elicitation_request("consent-1", "event_stream_start"),
            json!({
                "jsonrpc": "2.0",
                "id": "start",
                "result": call_tool_envelope(&start_value),
            }),
            expected_elicitation_request("consent-2", "event_stream_start_task"),
            json!({
                "jsonrpc": "2.0",
                "id": "start",
                "result": call_tool_envelope(&task_value),
            }),
            json!({
                "jsonrpc": "2.0",
                "id": "stop",
                "result": call_tool_envelope(&stop_value),
            }),
        ]
    );
    Ok(())
}

#[test]
fn test_recording_run_start_declined_returns_denied_and_never_forwards()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = two_line_input(
        &start_request("event_stream_start", Map::new()),
        &consent_reply("consent-1", "decline"),
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    let lines = parse_lines(&out)?;
    assert_eq!(
        lines,
        vec![
            expected_elicitation_request("consent-1", "event_stream_start"),
            json!({
                "jsonrpc": "2.0",
                "id": "start",
                "result": call_tool_envelope(&expected_consent_denied()),
            }),
        ]
    );
    let denied = lines.get(1).cloned().unwrap_or(Value::Null);
    assert_eq!(denied["result"]["isError"], json!(true));
    assert_eq!(
        assert_call_tool_result(&denied["result"]),
        expected_consent_denied()
    );
    Ok(())
}

#[test]
fn test_recording_run_start_task_cancelled_returns_denied_and_never_forwards()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = two_line_input(
        &start_request("event_stream_start_task", Map::new()),
        &consent_reply("consent-1", "cancel"),
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    let lines = parse_lines(&out)?;
    assert_eq!(
        lines,
        vec![
            expected_elicitation_request("consent-1", "event_stream_start_task"),
            json!({
                "jsonrpc": "2.0",
                "id": "start",
                "result": call_tool_envelope(&expected_consent_denied()),
            }),
        ]
    );
    let denied = lines.get(1).cloned().unwrap_or(Value::Null);
    assert_eq!(denied["result"]["isError"], json!(true));
    assert_eq!(
        assert_call_tool_result(&denied["result"]),
        expected_consent_denied()
    );
    Ok(())
}

#[test]
fn test_recording_run_consent_error_response_returns_denied_and_never_forwards()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = two_line_input(
        &start_request("event_stream_start", Map::new()),
        &json!({
            "jsonrpc": "2.0",
            "id": "consent-1",
            "error": {"code": -32603, "message": "consent unavailable"},
        }),
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    let lines = parse_lines(&out)?;
    assert_eq!(
        lines,
        vec![
            expected_elicitation_request("consent-1", "event_stream_start"),
            json!({
                "jsonrpc": "2.0",
                "id": "start",
                "result": call_tool_envelope(&expected_consent_denied()),
            }),
        ]
    );
    let denied = lines.get(1).cloned().unwrap_or(Value::Null);
    assert_eq!(denied["result"]["isError"], json!(true));
    assert_eq!(
        assert_call_tool_result(&denied["result"]),
        expected_consent_denied()
    );
    Ok(())
}

#[test]
fn test_recording_run_consent_mismatched_id_returns_denied_with_diagnostic()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = two_line_input(
        &start_request("event_stream_start", Map::new()),
        &consent_reply("other", "accept"),
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(
        err,
        format!("{DIAGNOSTIC_PREFIX}consent response id mismatch\n")
    );
    let lines = parse_lines(&out)?;
    assert_eq!(
        lines,
        vec![
            expected_elicitation_request("consent-1", "event_stream_start"),
            json!({
                "jsonrpc": "2.0",
                "id": "start",
                "result": call_tool_envelope(&expected_consent_denied()),
            }),
        ]
    );
    let denied = lines.get(1).cloned().unwrap_or(Value::Null);
    assert_eq!(denied["result"]["isError"], json!(true));
    assert_eq!(
        assert_call_tool_result(&denied["result"]),
        expected_consent_denied()
    );
    Ok(())
}

#[test]
fn test_recording_run_consent_malformed_reply_returns_denied_with_diagnostic()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();

    // Act
    let (code, out, err) = run_lines(
        &format!(
            "{}\nnot json\n",
            start_request("event_stream_start", Map::new())
        ),
        &mut client,
    );

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(
        err,
        format!("{DIAGNOSTIC_PREFIX}invalid consent response\n")
    );
    let lines = parse_lines(&out)?;
    assert_eq!(
        lines,
        vec![
            expected_elicitation_request("consent-1", "event_stream_start"),
            json!({
                "jsonrpc": "2.0",
                "id": "start",
                "result": call_tool_envelope(&expected_consent_denied()),
            }),
        ]
    );
    let denied = lines.get(1).cloned().unwrap_or(Value::Null);
    assert_eq!(denied["result"]["isError"], json!(true));
    assert_eq!(
        assert_call_tool_result(&denied["result"]),
        expected_consent_denied()
    );
    Ok(())
}

#[test]
fn test_recording_run_consent_unanswered_eof_returns_denied_and_never_forwards()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!("{}\n", start_request("event_stream_start", Map::new()));

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    let lines = parse_lines(&out)?;
    assert_eq!(
        lines,
        vec![
            expected_elicitation_request("consent-1", "event_stream_start"),
            json!({
                "jsonrpc": "2.0",
                "id": "start",
                "result": call_tool_envelope(&expected_consent_denied()),
            }),
        ]
    );
    let denied = lines.get(1).cloned().unwrap_or(Value::Null);
    assert_eq!(denied["result"]["isError"], json!(true));
    assert_eq!(
        assert_call_tool_result(&denied["result"]),
        expected_consent_denied()
    );
    Ok(())
}

#[test]
fn test_recording_run_start_consent_write_failure_returns_failure()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("read-only.out");
    std::fs::write(&path, b"")?;
    let mut out = std::fs::File::open(&path)?;
    let mut err = Vec::new();
    let mut client = MockToolClient::new();
    let input = format!("{}\n", start_request("event_stream_start", Map::new()));

    // Act
    let code = run(
        io::Cursor::new(input.as_bytes()),
        &mut out,
        &mut err,
        &mut client,
    );

    // Assert
    assert_eq!(code, EXIT_FAILURE);
    let err_text = String::from_utf8(err)?;
    assert!(err_text.starts_with(&format!("{DIAGNOSTIC_PREFIX}output failed: ")));
    Ok(())
}

#[test]
fn test_recording_run_consent_input_failure_returns_failure_and_diagnostic()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the request line is readable, then the consent read fails.
    let root = tempfile::TempDir::new()?;
    let directory = std::fs::File::open(root.path())?;
    let request = format!("{}\n", start_request("event_stream_start", Map::new()));
    let reader = io::Cursor::new(request.into_bytes()).chain(directory);
    let input = io::BufReader::new(reader);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let mut client = MockToolClient::new();

    // Act
    let code = run(input, &mut out, &mut err, &mut client);

    // Assert
    assert_eq!(code, EXIT_FAILURE);
    let err_text = String::from_utf8(err)?;
    assert!(err_text.starts_with(&format!("{DIAGNOSTIC_PREFIX}input failed: ")));
    let out_text = String::from_utf8(out)?;
    assert_eq!(
        parse_lines(&out_text)?,
        vec![expected_elicitation_request(
            "consent-1",
            "event_stream_start"
        )]
    );
    Ok(())
}

#[test]
fn test_recording_run_tools_call_non_object_params_returns_invalid_params()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": []})
    );

    // Act
    let (code, out, _err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_error_response(
        &response,
        json!(1),
        -32602,
        "tools/call params must be an object",
    );
    Ok(())
}

#[test]
fn test_recording_run_tools_call_missing_name_returns_invalid_params()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {}})
    );

    // Act
    let (code, out, _err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_error_response(
        &response,
        json!(1),
        -32602,
        "tools/call requires a string name",
    );
    Ok(())
}

#[test]
fn test_recording_run_tools_call_unknown_tool_returns_invalid_params()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": "bogus", "arguments": {}},
        })
    );

    // Act
    let (code, out, _err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_error_response(&response, json!(1), -32602, "unknown tool: bogus");
    Ok(())
}

#[test]
fn test_recording_run_tools_call_malformed_arguments_returns_tool_error_without_consent()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": "malformed",
            "method": "tools/call",
            "params": {"name": "event_stream_start", "arguments": "not-an-object"},
        })
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    let response = first_line(&out)?;
    assert_eq!(response["id"], json!("malformed"));
    assert_eq!(response.get("error"), None);
    assert_eq!(response["result"]["isError"], json!(true));
    let payload = assert_call_tool_result(&response["result"]);
    assert_eq!(
        payload,
        json!({
            "ok": false,
            "error": ERROR_MALFORMED_ARGUMENTS,
            "error_code": ERROR_CODE_INVALID_ARGUMENTS,
        })
    );
    Ok(())
}

#[test]
fn test_recording_run_tools_call_null_arguments_passes_an_empty_map()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let value = json!({"ok": true, "recording": false});
    expect_admin(
        &mut client,
        "recording.status",
        &Map::new(),
        Ok(value.clone()),
    );
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "event_stream_status",
                "arguments": Value::Null,
                "deadline_ms": Value::Null,
            },
        })
    );

    // Act
    let (code, out, _err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    let payload = assert_call_tool_result(&response["result"]);
    assert_eq!(payload, value);
    Ok(())
}

#[test]
fn test_recording_run_tools_call_explicit_deadline_is_not_forwarded()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let value = json!({"ok": true, "recording": false});
    expect_admin(
        &mut client,
        "recording.status",
        &Map::new(),
        Ok(value.clone()),
    );
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "event_stream_status",
                "arguments": {},
                "deadline_ms": 2_500,
            },
        })
    );

    // Act
    let (code, out, _err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    let payload = assert_call_tool_result(&response["result"]);
    assert_eq!(payload, value);
    Ok(())
}

#[test]
fn test_recording_run_tools_call_non_integer_deadline_returns_invalid_params()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "event_stream_status",
                "arguments": {},
                "deadline_ms": "soon",
            },
        })
    );

    // Act
    let (code, out, _err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_error_response(
        &response,
        json!(1),
        -32602,
        "deadline_ms must be an integer",
    );
    Ok(())
}

#[test]
fn test_recording_run_tools_call_fractional_deadline_returns_invalid_params()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "event_stream_status",
                "arguments": {},
                "deadline_ms": 1.5,
            },
        })
    );

    // Act
    let (code, out, _err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_error_response(
        &response,
        json!(1),
        -32602,
        "deadline_ms must be an integer",
    );
    Ok(())
}

#[test]
fn test_recording_run_tools_call_transport_error_returns_json_rpc_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    expect_admin(
        &mut client,
        "recording.status",
        &Map::new(),
        Err(ClientError::service(
            "invalid_request",
            "unsupported method",
        )),
    );
    let input = format!("{}\n", start_request("event_stream_status", Map::new()));

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_error_response(&response, json!("start"), -32000, "unsupported method");
    assert_eq!(
        response["error"]["data"],
        json!({"error_code": "invalid_request"})
    );
    assert_eq!(
        err,
        format!("{DIAGNOSTIC_PREFIX}error -32000: unsupported method\n")
    );
    Ok(())
}

#[test]
fn test_recording_admin_helpers_map_every_tool_and_unknown() {
    // Arrange
    let start = "event_stream_start";
    let status = "event_stream_status";
    let stop = "event_stream_stop";
    let start_task = "event_stream_start_task";

    // Act
    let ops = [
        super::admin_op(start),
        super::admin_op(status),
        super::admin_op(stop),
        super::admin_op(start_task),
        super::admin_op("bogus"),
    ];

    // Assert
    assert_eq!(
        ops,
        [
            Some("recording.start"),
            Some("recording.status"),
            Some("recording.stop"),
            Some("recording.start"),
            None,
        ]
    );
}

#[test]
fn test_recording_admin_arguments_cover_consent_task_only_and_session() {
    // Arrange
    let stop = "event_stream_stop";
    let start = "event_stream_start";
    let start_task = "event_stream_start_task";
    let status = "event_stream_status";

    // Act
    let start_args = super::admin_arguments(start, Some("session-1"));
    let task_args = super::admin_arguments(start_task, None);
    let stop_with_session = super::admin_arguments(stop, Some("session-1"));
    let stop_without_session = super::admin_arguments(stop, None);
    let status_args = super::admin_arguments(status, Some("ignored"));
    let unknown = super::admin_arguments("bogus", None);

    // Assert
    assert_eq!(start_args, Some(arguments(&[("consent", json!(true))])));
    assert_eq!(
        task_args,
        Some(arguments(&[
            ("consent", json!(true)),
            ("task_only", json!(true)),
        ]))
    );
    assert_eq!(
        stop_with_session,
        Some(arguments(&[("session_id", json!("session-1"))]))
    );
    assert_eq!(stop_without_session, Some(Map::new()));
    assert_eq!(status_args, Some(Map::new()));
    assert_eq!(unknown, None);
}

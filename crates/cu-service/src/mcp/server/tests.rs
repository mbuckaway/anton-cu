// SPDX-License-Identifier: MIT

//! Unit tests for the line-delimited JSON-RPC 2.0 loop and the tool-call
//! dispatch.

use std::io::{self, Read};

use mockall::predicate::eq;
use serde_json::{Map, Value, json};

use super::{
    DIAGNOSTIC_PREFIX, EXIT_FAILURE, EXIT_OK, MCP_PROTOCOL_VERSION, SERVER_NAME, jsonrpc_line, run,
};
use crate::mcp::client::{ClientError, MockToolClient, ToolCall};
use crate::mcp::recording::{self, recording_tool_names};
use crate::mcp::result::{ERROR_CODE_INVALID_ARGUMENTS, ERROR_MALFORMED_ARGUMENTS, ToolReply};
use crate::mcp::tools;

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
    match lines.first() {
        Some(value) => Ok(value.clone()),
        None => Err(io::Error::other("no output line").into()),
    }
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

fn expect_call(
    client: &mut MockToolClient,
    expected: ToolCall,
    result: Result<Value, ClientError>,
) {
    let reply = result.map(ToolReply::value_only);
    client
        .expect_call_tool()
        .with(eq(expected))
        .times(1)
        .returning(move |_| reply.clone());
}

fn tool_call(method: &str, arguments: Map<String, Value>, deadline_ms: Option<i64>) -> ToolCall {
    ToolCall {
        method: method.to_owned(),
        arguments,
        deadline_ms,
    }
}

fn initialize_input() -> String {
    format!(
        "{}\n",
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}})
    )
}

fn assert_error_response(response: &Value, id: Value, code: i64, message: &str) {
    assert_eq!(response["jsonrpc"], json!("2.0"));
    assert_eq!(response["id"], id);
    assert_eq!(response["error"]["code"], json!(code));
    assert_eq!(response["error"]["message"], json!(message));
    assert_eq!(response.get("result"), None);
}

#[test]
fn test_server_run_eof_returns_zero_without_output() {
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
fn test_server_run_initialize_returns_protocol_version_and_server_info()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = initialize_input();

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    assert_eq!(out.matches('\n').count(), 1);
    assert!(out.ends_with('\n'));
    let response = first_line(&out)?;
    assert_eq!(response["jsonrpc"], json!("2.0"));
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
fn test_server_run_malformed_json_returns_parse_error_and_stderr_diagnostic()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();

    // Act
    let (code, out, err) = run_lines("not json\n", &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_error_response(&response, Value::Null, -32700, "Parse error");
    assert_eq!(err, format!("{DIAGNOSTIC_PREFIX}parse error\n"));
    assert!(!out.contains(DIAGNOSTIC_PREFIX));
    Ok(())
}

#[test]
fn test_server_run_non_object_returns_invalid_request() -> Result<(), Box<dyn std::error::Error>> {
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
fn test_server_run_missing_method_returns_invalid_request_with_echoed_id()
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
fn test_server_run_wrong_jsonrpc_version_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({"jsonrpc": "1.0", "id": "a", "method": "ping"})
    );

    // Act
    let (code, out, _err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_error_response(&response, json!("a"), -32600, "Invalid Request");
    Ok(())
}

#[test]
fn test_server_run_empty_method_returns_invalid_request() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!("{}\n", json!({"jsonrpc": "2.0", "id": 1, "method": ""}));

    // Act
    let (code, out, _err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_error_response(&response, json!(1), -32600, "Invalid Request");
    Ok(())
}

#[test]
fn test_server_run_non_string_method_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!("{}\n", json!({"jsonrpc": "2.0", "id": 1, "method": 5}));

    // Act
    let (code, out, _err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_error_response(&response, json!(1), -32600, "Invalid Request");
    Ok(())
}

#[test]
fn test_server_run_unknown_method_returns_method_not_found()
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
fn test_server_run_notification_writes_no_line_and_returns_zero()
-> Result<(), Box<dyn std::error::Error>> {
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
fn test_server_run_notifications_initialized_with_id_returns_empty_result()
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
fn test_server_run_ping_returns_empty_result() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({"jsonrpc": "2.0", "id": "p1", "method": "ping"})
    );

    // Act
    let (code, out, _err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_eq!(response["id"], json!("p1"));
    assert_eq!(response["result"], json!({}));
    Ok(())
}

#[test]
fn test_server_run_blank_line_returns_parse_error_and_continues()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "\n{}\n",
        json!({"jsonrpc": "2.0", "id": 3, "method": "ping"})
    );

    // Act
    let (code, out, _err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let lines = parse_lines(&out)?;
    assert_eq!(lines.len(), 2);
    let first = lines.first().cloned().unwrap_or(Value::Null);
    assert_eq!(first["error"]["code"], json!(-32700));
    let second = lines.get(1).cloned().unwrap_or(Value::Null);
    assert_eq!(second["id"], json!(3));
    assert_eq!(second["result"], json!({}));
    Ok(())
}

#[test]
fn test_server_run_multiple_requests_write_one_line_each_in_order()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n{}",
        json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "ping"})
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    assert_eq!(out.matches('\n').count(), 2);
    assert!(out.ends_with('\n'));
    let lines = parse_lines(&out)?;
    let ids: Vec<Value> = lines
        .iter()
        .filter_map(|line| line.get("id").cloned())
        .collect();
    assert_eq!(ids, vec![json!(1), json!(2)]);
    Ok(())
}

#[test]
fn test_server_run_tools_list_returns_every_active_tool() -> Result<(), Box<dyn std::error::Error>>
{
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
    let tools = response["result"]["tools"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let listed: Vec<String> = tools
        .iter()
        .filter_map(|tool| tool["name"].as_str().map(str::to_owned))
        .collect();
    let mut expected: Vec<String> = tools::names()
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    expected.extend(recording_tool_names().iter().map(|name| (*name).to_owned()));
    assert_eq!(listed, expected);
    assert_eq!(tools.len(), expected.len());
    Ok(())
}

#[test]
fn test_server_run_tools_call_invokes_the_client_with_name_arguments_and_deadline()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let args = arguments(&[("running_only", json!(true))]);
    let value = json!({"ok": true, "apps": []});
    expect_call(
        &mut client,
        tool_call("list_apps", args.clone(), None),
        Ok(value.clone()),
    );
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {"name": "list_apps", "arguments": args},
        })
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    let response = first_line(&out)?;
    assert_eq!(response["id"], json!(5));
    assert_eq!(response["result"]["isError"], json!(false));
    let payload = assert_call_tool_result(&response["result"]);
    assert_eq!(payload, value);
    Ok(())
}

#[test]
fn test_server_run_tools_call_forwards_an_explicit_deadline()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let value = json!({"ok": true, "apps": []});
    expect_call(
        &mut client,
        tool_call("list_apps", Map::new(), Some(2_500)),
        Ok(value.clone()),
    );
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {"name": "list_apps", "deadline_ms": 2_500},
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
fn test_server_run_tools_call_missing_arguments_passes_an_empty_map()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let value = json!({"ok": true, "apps": []});
    expect_call(
        &mut client,
        tool_call("list_apps", Map::new(), None),
        Ok(value.clone()),
    );
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {"name": "list_apps"},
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
fn test_server_run_tools_call_null_arguments_passes_an_empty_map()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let value = json!({"ok": true, "apps": []});
    expect_call(
        &mut client,
        tool_call("list_apps", Map::new(), None),
        Ok(value.clone()),
    );
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "tools/call",
            "params": {"name": "list_apps", "arguments": Value::Null},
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
fn test_server_run_tools_call_null_deadline_is_omitted() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let value = json!({"ok": true, "apps": []});
    expect_call(
        &mut client,
        tool_call("list_apps", Map::new(), None),
        Ok(value.clone()),
    );
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "tools/call",
            "params": {"name": "list_apps", "deadline_ms": Value::Null},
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
fn test_server_run_tools_call_tool_failure_is_a_result_not_a_transport_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let failure = json!({
        "ok": false,
        "error": "bad args: running_only must be a boolean",
        "error_code": "invalid_arguments",
    });
    expect_call(
        &mut client,
        tool_call("list_apps", Map::new(), None),
        Ok(failure.clone()),
    );
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": "tool-failure",
            "method": "tools/call",
            "params": {"name": "list_apps", "arguments": {}},
        })
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    let response = first_line(&out)?;
    assert_eq!(response["id"], json!("tool-failure"));
    assert_eq!(response.get("error"), None);
    assert_eq!(response["result"]["isError"], json!(true));
    let payload = assert_call_tool_result(&response["result"]);
    assert_eq!(payload, failure);
    Ok(())
}

#[test]
fn test_server_run_tools_call_transport_error_returns_a_json_rpc_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    expect_call(
        &mut client,
        tool_call("list_apps", Map::new(), None),
        Err(ClientError::service(
            "invalid_request",
            "unsupported method",
        )),
    );
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": "transport",
            "method": "tools/call",
            "params": {"name": "list_apps", "arguments": {}},
        })
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    let response = first_line(&out)?;
    assert_error_response(&response, json!("transport"), -32000, "unsupported method");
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
fn test_server_run_tools_call_malformed_arguments_returns_a_tool_error_without_calling_client()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": "malformed",
            "method": "tools/call",
            "params": {"name": "list_apps", "arguments": "not-an-object"},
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
fn test_server_run_tools_call_missing_name_returns_invalid_params()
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
fn test_server_run_tools_call_non_string_name_returns_invalid_params()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": 7}})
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
fn test_server_run_tools_call_unknown_tool_returns_invalid_params()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "bogus"}})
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
fn test_server_run_tools_call_non_object_params_returns_invalid_params()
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
fn test_server_run_tools_call_non_integer_deadline_returns_invalid_params()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": "list_apps", "deadline_ms": "soon"},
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
fn test_server_run_tools_call_fractional_deadline_returns_invalid_params()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": "list_apps", "deadline_ms": 1.5},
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
fn test_server_run_output_failure_returns_failure_and_logs_to_stderr()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("read-only.out");
    std::fs::write(&path, b"")?;
    let mut out = std::fs::File::open(&path)?;
    let mut err = Vec::new();
    let mut client = MockToolClient::new();
    let input = initialize_input();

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
fn test_server_run_input_failure_returns_failure_and_logs_to_stderr()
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
fn test_server_jsonrpc_line_is_compact_and_newline_terminated()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let value = json!({"jsonrpc": "2.0", "id": 1, "result": {"ok": true}});

    // Act
    let line = jsonrpc_line(&value)?;

    // Assert
    assert_eq!(line.matches('\n').count(), 1);
    assert!(line.ends_with('\n'));
    let parsed: Value = serde_json::from_str(line.trim_end_matches('\n'))?;
    assert_eq!(parsed, value);
    Ok(())
}

fn recording_arguments(pairs: &[(&str, Value)]) -> Map<String, Value> {
    let mut map = Map::new();
    for (key, value) in pairs {
        map.insert((*key).to_owned(), value.clone());
    }
    map
}

fn expected_elicitation(id: &str, tool: &str) -> Value {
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

fn recording_tool_request(id: &str, name: &str, arguments: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": {"name": name, "arguments": arguments},
    })
}

fn consent_reply(id: &str, action: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"action": action}})
}

fn expect_admin(
    client: &mut MockToolClient,
    op: &str,
    args: &Map<String, Value>,
    result: Result<Value, ClientError>,
) {
    let reply = result.map(ToolReply::value_only);
    client
        .expect_call_admin()
        .with(eq(op.to_owned()), eq(args.clone()))
        .times(1)
        .returning(move |_, _| reply.clone());
}

#[test]
fn test_server_run_recording_status_forwards_admin_without_consent()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let value = json!({"ok": true, "state": "idle"});
    expect_admin(
        &mut client,
        "recording.status",
        &Map::new(),
        Ok(value.clone()),
    );
    let input = format!(
        "{}\n",
        recording_tool_request("status", "event_stream_status", json!({}))
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    assert_eq!(
        parse_lines(&out)?,
        vec![json!({
            "jsonrpc": "2.0",
            "id": "status",
            "result": call_tool_envelope(&value),
        })]
    );
    Ok(())
}

#[test]
fn test_server_run_recording_start_asks_consent_and_stop_remembers_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let start_value = json!({"ok": true, "session_id": "rec-1", "started_at_ms": 10});
    let stop_value = json!({"ok": true, "session_id": "rec-1", "ended_at_ms": 20});
    expect_admin(
        &mut client,
        "recording.start",
        &recording_arguments(&[("consent", json!(true))]),
        Ok(start_value.clone()),
    );
    expect_admin(
        &mut client,
        "recording.stop",
        &recording_arguments(&[("session_id", json!("rec-1"))]),
        Ok(stop_value.clone()),
    );
    let input = format!(
        "{}\n{}\n{}\n",
        recording_tool_request("start", "event_stream_start", json!({})),
        consent_reply("consent-1", "accept"),
        recording_tool_request("stop", "event_stream_stop", json!({})),
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    assert_eq!(
        parse_lines(&out)?,
        vec![
            expected_elicitation("consent-1", "event_stream_start"),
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
fn test_server_run_recording_start_declined_returns_denied_without_forwarding()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n{}\n",
        recording_tool_request("start", "event_stream_start", json!({})),
        consent_reply("consent-1", "decline"),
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
            expected_elicitation("consent-1", "event_stream_start"),
            json!({
                "jsonrpc": "2.0",
                "id": "start",
                "result": call_tool_envelope(&recording::consent_denied_value()),
            }),
        ]
    );
    let denied = lines.get(1).cloned().unwrap_or(Value::Null);
    assert_eq!(denied["result"]["isError"], json!(true));
    assert_eq!(
        assert_call_tool_result(&denied["result"]),
        recording::consent_denied_value()
    );
    Ok(())
}

#[test]
fn test_server_run_recording_tool_malformed_arguments_returns_tool_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        recording_tool_request("bad", "event_stream_start", json!("not-an-object"))
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    let response = first_line(&out)?;
    assert_eq!(response["id"], json!("bad"));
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
fn test_server_run_recording_consent_malformed_reply_returns_denied_with_diagnostic()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\nnot json\n",
        recording_tool_request("start", "event_stream_start", json!({}))
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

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
            expected_elicitation("consent-1", "event_stream_start"),
            json!({
                "jsonrpc": "2.0",
                "id": "start",
                "result": call_tool_envelope(&recording::consent_denied_value()),
            }),
        ]
    );
    let denied = lines.get(1).cloned().unwrap_or(Value::Null);
    assert_eq!(denied["result"]["isError"], json!(true));
    assert_eq!(
        assert_call_tool_result(&denied["result"]),
        recording::consent_denied_value()
    );
    Ok(())
}

#[test]
fn test_server_run_recording_consent_mismatched_id_returns_denied_with_diagnostic()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n{}\n",
        recording_tool_request("start", "event_stream_start", json!({})),
        consent_reply("other", "accept"),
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
            expected_elicitation("consent-1", "event_stream_start"),
            json!({
                "jsonrpc": "2.0",
                "id": "start",
                "result": call_tool_envelope(&recording::consent_denied_value()),
            }),
        ]
    );
    let denied = lines.get(1).cloned().unwrap_or(Value::Null);
    assert_eq!(denied["result"]["isError"], json!(true));
    assert_eq!(
        assert_call_tool_result(&denied["result"]),
        recording::consent_denied_value()
    );
    Ok(())
}

#[test]
fn test_server_run_recording_consent_eof_returns_denied() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        recording_tool_request("start", "event_stream_start", json!({}))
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
            expected_elicitation("consent-1", "event_stream_start"),
            json!({
                "jsonrpc": "2.0",
                "id": "start",
                "result": call_tool_envelope(&recording::consent_denied_value()),
            }),
        ]
    );
    let denied = lines.get(1).cloned().unwrap_or(Value::Null);
    assert_eq!(denied["result"]["isError"], json!(true));
    assert_eq!(
        assert_call_tool_result(&denied["result"]),
        recording::consent_denied_value()
    );
    Ok(())
}

#[test]
fn test_server_run_recording_consent_input_failure_returns_failure()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the request line is readable, then the consent read fails.
    let root = tempfile::TempDir::new()?;
    let directory = std::fs::File::open(root.path())?;
    let request = format!(
        "{}\n",
        recording_tool_request("start", "event_stream_start", json!({}))
    );
    let reader = io::Cursor::new(request.into_bytes()).chain(directory);
    let input = io::BufReader::new(reader);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let mut client = MockToolClient::new();

    // Act
    let code = super::run(input, &mut out, &mut err, &mut client);

    // Assert
    assert_eq!(code, EXIT_FAILURE);
    let err_text = String::from_utf8(err)?;
    assert!(err_text.starts_with(&format!("{DIAGNOSTIC_PREFIX}input failed: ")));
    Ok(())
}

#[test]
fn test_server_run_recording_consent_output_failure_returns_failure()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("read-only.out");
    std::fs::write(&path, b"")?;
    let mut out = std::fs::File::open(&path)?;
    let mut err = Vec::new();
    let mut client = MockToolClient::new();
    let input = format!(
        "{}\n",
        recording_tool_request("start", "event_stream_start", json!({}))
    );

    // Act
    let code = super::run(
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
fn test_server_run_tools_call_surfaces_attachments_in_result()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let attachment =
        cu_core::attachment::top_level("aGVsbG8=", Some("shot-1")).expect("top-level attachment");
    let value = json!({"ok": true, "apps": []});
    let reply = ToolReply {
        value: value.clone(),
        attachments: vec![attachment.clone()],
    };
    let mut client = MockToolClient::new();
    client
        .expect_call_tool()
        .with(eq(tool_call("list_apps", Map::new(), None)))
        .times(1)
        .returning(move |_| Ok(reply.clone()));
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": "attachments",
            "method": "tools/call",
            "params": {"name": "list_apps", "arguments": {}},
        })
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    let response = first_line(&out)?;
    let result = &response["result"];
    assert_eq!(result.get("attachments"), None);
    let payload = assert_call_tool_result(result);
    assert_eq!(
        payload,
        json!({"ok": true, "apps": [], "attachments": [attachment]})
    );
    Ok(())
}

#[test]
fn test_server_run_tools_call_without_attachments_omits_attachments_key()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let value = json!({"ok": true, "apps": []});
    let mut client = MockToolClient::new();
    expect_call(
        &mut client,
        tool_call("list_apps", Map::new(), None),
        Ok(value.clone()),
    );
    let input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": "no-attachments",
            "method": "tools/call",
            "params": {"name": "list_apps", "arguments": {}},
        })
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    let response = first_line(&out)?;
    let result = &response["result"];
    assert_eq!(result.get("attachments"), None);
    let payload = assert_call_tool_result(result);
    assert_eq!(payload, value);
    assert_eq!(payload.get("attachments"), None);
    Ok(())
}

#[test]
fn test_server_run_recording_status_surfaces_admin_attachments()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let attachment =
        cu_core::attachment::top_level("aGVsbG8=", Some("shot-2")).expect("top-level attachment");
    let value = json!({"ok": true, "state": "idle"});
    let reply = ToolReply {
        value: value.clone(),
        attachments: vec![attachment.clone()],
    };
    let mut client = MockToolClient::new();
    client
        .expect_call_admin()
        .with(eq("recording.status".to_owned()), eq(Map::new()))
        .times(1)
        .returning(move |_, _| Ok(reply.clone()));
    let input = format!(
        "{}\n",
        recording_tool_request("status-attachments", "event_stream_status", json!({}))
    );

    // Act
    let (code, out, err) = run_lines(&input, &mut client);

    // Assert
    assert_eq!(code, EXIT_OK);
    assert_eq!(err, "");
    let response = first_line(&out)?;
    let result = &response["result"];
    assert_eq!(result.get("attachments"), None);
    let payload = assert_call_tool_result(result);
    assert_eq!(
        payload,
        json!({"ok": true, "state": "idle", "attachments": [attachment]})
    );
    Ok(())
}

#[test]
fn test_server_surface_uses_only_anton_names() {
    // Arrange
    let tools = serde_json::to_string(&tools::catalogue()).expect("tool catalogue serializes");
    let recording =
        serde_json::to_string(&recording::tool_entries()).expect("recording entries serialize");
    let surface = format!("{SERVER_NAME} {DIAGNOSTIC_PREFIX} {tools} {recording}");
    let lower = surface.to_lowercase();

    // Assert
    assert_eq!(SERVER_NAME, "anton-cu");
    assert!(
        !lower.contains("kimi") && !lower.contains("moonshot"),
        "MCP server surface must not expose Kimi oracle names"
    );
}

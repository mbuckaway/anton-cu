// SPDX-License-Identifier: MIT

//! Unit tests for the one-session UDS client, the deadline default and the
//! socket channel.

use std::io::{self, Write};
use std::os::unix::net::UnixListener;
use std::thread;

use cu_core::paths::InstallPaths;
use cu_core::uds::approval::ApprovalSecret;
use cu_core::uds::frame::{FrameCodec, MAX_BODY};
use cu_core::uds::token::Token;
use mockall::Sequence;
use mockall::predicate::eq;
use serde_json::{Map, Value, json};

use super::{
    CLIENT_NAME, ClientError, DEFAULT_DEADLINE_MS, FrameChannel, HELLO_REQUEST_ID,
    MockFrameChannel, PROTOCOL, SocketChannel, ToolCall, ToolClient, UdsClient, VERSION,
    resolve_deadline,
};

const TOKEN_TEXT: &str = "01234567-89ab-cdef-0123-456789abcdef";
const APPROVAL_TEXT: &str = "fedcba98-7654-3210-fedc-ba9876543210";
const SESSION_ID: &str = "11111111-1111-4111-8111-111111111111";

fn token_bytes() -> [u8; 36] {
    TOKEN_TEXT.as_bytes().try_into().unwrap_or([0_u8; 36])
}

fn json_bytes(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).unwrap_or_default()
}

fn arguments(pairs: &[(&str, Value)]) -> Map<String, Value> {
    let mut map = Map::new();
    for (key, value) in pairs {
        map.insert((*key).to_owned(), value.clone());
    }
    map
}

fn hello_request_value() -> Value {
    json!({
        "type": "hello",
        "id": HELLO_REQUEST_ID,
        "protocol": PROTOCOL,
        "versions": [VERSION],
        "token": TOKEN_TEXT,
        "client_name": CLIENT_NAME,
    })
}

fn hello_reply_value() -> Value {
    json!({
        "id": HELLO_REQUEST_ID,
        "ok": true,
        "session_id": SESSION_ID,
    })
}

fn invoke_request_value(
    request_id: &str,
    method: &str,
    arguments: &Map<String, Value>,
    deadline_ms: i64,
    approval_token: Option<&str>,
) -> Value {
    let mut object = Map::new();
    object.insert("type".to_owned(), json!("invoke"));
    object.insert("id".to_owned(), json!(request_id));
    object.insert("request_id".to_owned(), json!(request_id));
    object.insert("session_id".to_owned(), json!(SESSION_ID));
    object.insert("method".to_owned(), json!(method));
    object.insert("arguments".to_owned(), Value::Object(arguments.clone()));
    object.insert("deadline_ms".to_owned(), json!(deadline_ms));
    if let Some(approval_token) = approval_token {
        object.insert("approval_token".to_owned(), json!(approval_token));
    }
    Value::Object(object)
}

fn envelope(value: Value) -> Value {
    json!({
        "id": "mcp-1",
        "ok": true,
        "value": value,
        "attachments": [],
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

fn expect_handshake(mock: &mut MockFrameChannel, sequence: &mut Sequence) {
    mock.expect_send_body()
        .with(eq(json_bytes(&hello_request_value())))
        .times(1)
        .in_sequence(sequence)
        .returning(|_| Ok(()));
    mock.expect_receive_body()
        .times(1)
        .in_sequence(sequence)
        .return_const(Ok(json_bytes(&hello_reply_value())));
}

fn expect_invoke(
    mock: &mut MockFrameChannel,
    sequence: &mut Sequence,
    request_id: &str,
    call: &ToolCall,
    approval_token: Option<&str>,
    reply: Value,
) {
    let deadline_ms = resolve_deadline(call.deadline_ms);
    mock.expect_send_body()
        .with(eq(json_bytes(&invoke_request_value(
            request_id,
            &call.method,
            &call.arguments,
            deadline_ms,
            approval_token,
        ))))
        .times(1)
        .in_sequence(sequence)
        .returning(|_| Ok(()));
    mock.expect_receive_body()
        .times(1)
        .in_sequence(sequence)
        .return_const(Ok(json_bytes(&reply)));
}

fn admin_request_value(request_id: &str, op: &str, args: &Map<String, Value>) -> Value {
    json!({
        "type": "admin",
        "admin_version": 1,
        "id": request_id,
        "op": op,
        "session_id": SESSION_ID,
        "args": Value::Object(args.clone()),
    })
}

fn expect_admin(
    mock: &mut MockFrameChannel,
    sequence: &mut Sequence,
    request_id: &str,
    op: &str,
    args: &Map<String, Value>,
    reply: Value,
) {
    mock.expect_send_body()
        .with(eq(json_bytes(&admin_request_value(request_id, op, args))))
        .times(1)
        .in_sequence(sequence)
        .returning(|_| Ok(()));
    mock.expect_receive_body()
        .times(1)
        .in_sequence(sequence)
        .return_const(Ok(json_bytes(&reply)));
}

#[test]
fn test_client_resolve_deadline_none_returns_180_seconds() {
    // Arrange
    let omitted = None;

    // Act
    let deadline = resolve_deadline(omitted);

    // Assert
    assert_eq!(DEFAULT_DEADLINE_MS, 180_000);
    assert_eq!(deadline, 180_000);
}

#[test]
fn test_client_resolve_deadline_zero_stays_zero() {
    // Arrange
    let provided = Some(0);

    // Act
    let deadline = resolve_deadline(provided);

    // Assert
    assert_eq!(deadline, 0);
}

#[test]
fn test_client_resolve_deadline_negative_stays_negative() {
    // Arrange
    let provided = Some(-5);

    // Act
    let deadline = resolve_deadline(provided);

    // Assert
    assert_eq!(deadline, -5);
}

#[test]
fn test_client_call_tool_opens_one_session_and_uses_the_180_second_default()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let args = arguments(&[("running_only", json!(true))]);
    let value = json!({"ok": true, "apps": []});
    let call = ToolCall {
        method: "list_apps".to_owned(),
        arguments: args,
        deadline_ms: None,
    };
    expect_invoke(
        &mut mock,
        &mut sequence,
        "mcp-1",
        &call,
        None,
        envelope(value.clone()),
    );
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_tool(call);

    // Assert
    assert_eq!(result.map(|reply| reply.value), Ok(value));
    assert_eq!(client.session_id.as_deref(), Some(SESSION_ID));
    assert_eq!(client.next_request, 1);
    Ok(())
}

#[test]
fn test_client_call_tool_reuses_the_session_and_increments_the_request_id()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let empty = Map::new();
    let first_call = ToolCall {
        method: "list_apps".to_owned(),
        arguments: empty.clone(),
        deadline_ms: None,
    };
    let second_call = ToolCall {
        method: "list_windows".to_owned(),
        arguments: empty,
        deadline_ms: None,
    };
    expect_invoke(
        &mut mock,
        &mut sequence,
        "mcp-1",
        &first_call,
        None,
        envelope(json!({"ok": true, "apps": []})),
    );
    expect_invoke(
        &mut mock,
        &mut sequence,
        "mcp-2",
        &second_call,
        None,
        envelope(json!({"ok": true, "windows": [], "error": null})),
    );
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let first = client.call_tool(first_call);
    let second = client.call_tool(second_call);

    // Assert
    assert_eq!(
        first.map(|reply| reply.value),
        Ok(json!({"ok": true, "apps": []}))
    );
    assert_eq!(
        second.map(|reply| reply.value),
        Ok(json!({"ok": true, "windows": [], "error": null}))
    );
    assert_eq!(client.next_request, 2);
    Ok(())
}

#[test]
fn test_client_call_tool_forwards_an_explicit_positive_deadline()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let empty = Map::new();
    let call = ToolCall {
        method: "list_apps".to_owned(),
        arguments: empty,
        deadline_ms: Some(2_500),
    };
    expect_invoke(
        &mut mock,
        &mut sequence,
        "mcp-1",
        &call,
        None,
        envelope(json!({"ok": true, "apps": []})),
    );
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_tool(call);

    // Assert
    assert_eq!(
        result.map(|reply| reply.value),
        Ok(json!({"ok": true, "apps": []}))
    );
    Ok(())
}

#[test]
fn test_client_call_tool_forwards_zero_deadline_for_the_service_to_reject()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let empty = Map::new();
    let call = ToolCall {
        method: "list_apps".to_owned(),
        arguments: empty,
        deadline_ms: Some(0),
    };
    expect_invoke(
        &mut mock,
        &mut sequence,
        "mcp-1",
        &call,
        None,
        envelope(json!({"ok": true, "apps": []})),
    );
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_tool(call);

    // Assert
    assert_eq!(
        result.map(|reply| reply.value),
        Ok(json!({"ok": true, "apps": []}))
    );
    Ok(())
}

#[test]
fn test_client_call_tool_forwards_negative_deadline_unchanged()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let empty = Map::new();
    let call = ToolCall {
        method: "list_apps".to_owned(),
        arguments: empty,
        deadline_ms: Some(-1),
    };
    expect_invoke(
        &mut mock,
        &mut sequence,
        "mcp-1",
        &call,
        None,
        envelope(json!({"ok": true, "apps": []})),
    );
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_tool(call);

    // Assert
    assert_eq!(
        result.map(|reply| reply.value),
        Ok(json!({"ok": true, "apps": []}))
    );
    Ok(())
}

#[test]
fn test_client_call_tool_includes_the_approval_token_when_configured()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let empty = Map::new();
    let call = ToolCall {
        method: "click".to_owned(),
        arguments: empty,
        deadline_ms: None,
    };
    expect_invoke(
        &mut mock,
        &mut sequence,
        "mcp-1",
        &call,
        Some(APPROVAL_TEXT),
        envelope(json!({"ok": true})),
    );
    let mut client = UdsClient::from_parts(mock, token_bytes(), Some(APPROVAL_TEXT.to_owned()));

    // Act
    let result = client.call_tool(call);

    // Assert
    assert_eq!(result.map(|reply| reply.value), Ok(json!({"ok": true})));
    Ok(())
}

#[test]
fn test_client_call_tool_returns_a_tool_failure_value_as_ok()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let empty = Map::new();
    let failure = json!({
        "ok": false,
        "error": "bad args: running_only must be a boolean",
        "error_code": "invalid_arguments",
    });
    let mut reply = envelope(failure.clone());
    reply["ok"] = json!(false);
    let call = ToolCall {
        method: "list_apps".to_owned(),
        arguments: empty,
        deadline_ms: None,
    };
    expect_invoke(&mut mock, &mut sequence, "mcp-1", &call, None, reply);
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_tool(call);

    // Assert
    assert_eq!(result.map(|reply| reply.value), Ok(failure));
    Ok(())
}

#[test]
fn test_client_call_tool_transport_refusal_returns_a_service_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let empty = Map::new();
    let refusal = json!({
        "id": "mcp-1",
        "ok": false,
        "error_code": "invalid_request",
        "error": "unsupported method",
    });
    let call = ToolCall {
        method: "list_apps".to_owned(),
        arguments: empty,
        deadline_ms: None,
    };
    expect_invoke(&mut mock, &mut sequence, "mcp-1", &call, None, refusal);
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_tool(call);

    // Assert
    assert_eq!(
        result,
        Err(ClientError::service(
            "invalid_request",
            "unsupported method"
        ))
    );
    Ok(())
}

#[test]
fn test_client_handshake_refusal_returns_a_service_error() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let mut mock = MockFrameChannel::new();
    expect_send_body(&mut mock, json_bytes(&hello_request_value()));
    let reply = json!({
        "id": HELLO_REQUEST_ID,
        "ok": false,
        "error_code": "unauthorized",
        "error": "invalid runtime protocol, version, or token",
    });
    mock.expect_receive_body()
        .times(1)
        .return_const(Ok(json_bytes(&reply)));
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_tool(ToolCall {
        method: "list_apps".to_owned(),
        arguments: Map::new(),
        deadline_ms: None,
    });

    // Assert
    assert_eq!(
        result,
        Err(ClientError::service(
            "unauthorized",
            "invalid runtime protocol, version, or token"
        ))
    );
    Ok(())
}

#[test]
fn test_client_handshake_refusal_without_fields_uses_defaults()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    expect_send_body(&mut mock, json_bytes(&hello_request_value()));
    mock.expect_receive_body()
        .times(1)
        .return_const(Ok(json_bytes(&json!({"ok": false}))));
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_tool(ToolCall {
        method: "list_apps".to_owned(),
        arguments: Map::new(),
        deadline_ms: None,
    });

    // Assert
    assert_eq!(
        result,
        Err(ClientError::service(
            "unauthorized",
            "runtime handshake refused"
        ))
    );
    Ok(())
}

#[test]
fn test_client_handshake_missing_session_id_returns_unavailable()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    expect_send_body(&mut mock, json_bytes(&hello_request_value()));
    mock.expect_receive_body()
        .times(1)
        .return_const(Ok(json_bytes(&json!({"ok": true}))));
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_tool(ToolCall {
        method: "list_apps".to_owned(),
        arguments: Map::new(),
        deadline_ms: None,
    });

    // Assert
    assert_eq!(
        result,
        Err(ClientError::unavailable(
            "the hello reply has no session_id"
        ))
    );
    Ok(())
}

#[test]
fn test_client_handshake_empty_session_id_returns_unavailable()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    expect_send_body(&mut mock, json_bytes(&hello_request_value()));
    mock.expect_receive_body()
        .times(1)
        .return_const(Ok(json_bytes(&json!({"ok": true, "session_id": ""}))));
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_tool(ToolCall {
        method: "list_apps".to_owned(),
        arguments: Map::new(),
        deadline_ms: None,
    });

    // Assert
    assert_eq!(
        result,
        Err(ClientError::unavailable(
            "the hello reply has no session_id"
        ))
    );
    Ok(())
}

#[test]
fn test_client_handshake_invalid_json_returns_unavailable() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let mut mock = MockFrameChannel::new();
    expect_send_body(&mut mock, json_bytes(&hello_request_value()));
    mock.expect_receive_body()
        .times(1)
        .return_const(Ok(b"not json".to_vec()));
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_tool(ToolCall {
        method: "list_apps".to_owned(),
        arguments: Map::new(),
        deadline_ms: None,
    });

    // Assert
    assert_eq!(
        result,
        Err(ClientError::unavailable(
            "the hello reply is not valid JSON"
        ))
    );
    Ok(())
}

#[test]
fn test_client_handshake_invalid_token_text_returns_unauthorized()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mock = MockFrameChannel::new();
    let mut client = UdsClient::from_parts(mock, [0xFF_u8; 36], None);

    // Act
    let result = client.call_tool(ToolCall {
        method: "list_apps".to_owned(),
        arguments: Map::new(),
        deadline_ms: None,
    });

    // Assert
    assert_eq!(
        result,
        Err(ClientError::service(
            "unauthorized",
            "runtime token is not valid text"
        ))
    );
    Ok(())
}

#[test]
fn test_client_handshake_send_error_propagates() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    mock.expect_send_body()
        .with(eq(json_bytes(&hello_request_value())))
        .times(1)
        .returning(|_| Err(ClientError::unavailable("cannot send")));
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_tool(ToolCall {
        method: "list_apps".to_owned(),
        arguments: Map::new(),
        deadline_ms: None,
    });

    // Assert
    assert_eq!(result, Err(ClientError::unavailable("cannot send")));
    Ok(())
}

#[test]
fn test_client_handshake_receive_error_propagates() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    expect_send_body(&mut mock, json_bytes(&hello_request_value()));
    mock.expect_receive_body()
        .times(1)
        .return_const(Err(ClientError::unavailable("cannot receive")));
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_tool(ToolCall {
        method: "list_apps".to_owned(),
        arguments: Map::new(),
        deadline_ms: None,
    });

    // Assert
    assert_eq!(result, Err(ClientError::unavailable("cannot receive")));
    Ok(())
}

#[test]
fn test_client_invoke_send_error_propagates() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    mock.expect_send_body()
        .with(eq(json_bytes(&invoke_request_value(
            "mcp-1",
            "list_apps",
            &Map::new(),
            DEFAULT_DEADLINE_MS,
            None,
        ))))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Err(ClientError::unavailable("invoke send failed")));
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_tool(ToolCall {
        method: "list_apps".to_owned(),
        arguments: Map::new(),
        deadline_ms: None,
    });

    // Assert
    assert_eq!(result, Err(ClientError::unavailable("invoke send failed")));
    Ok(())
}

#[test]
fn test_client_invoke_receive_error_propagates() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    mock.expect_send_body()
        .with(eq(json_bytes(&invoke_request_value(
            "mcp-1",
            "list_apps",
            &Map::new(),
            DEFAULT_DEADLINE_MS,
            None,
        ))))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(()));
    mock.expect_receive_body()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Err(ClientError::unavailable("invoke receive failed")));
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_tool(ToolCall {
        method: "list_apps".to_owned(),
        arguments: Map::new(),
        deadline_ms: None,
    });

    // Assert
    assert_eq!(
        result,
        Err(ClientError::unavailable("invoke receive failed"))
    );
    Ok(())
}

#[test]
fn test_client_invoke_invalid_json_reply_returns_unavailable()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    mock.expect_send_body()
        .with(eq(json_bytes(&invoke_request_value(
            "mcp-1",
            "list_apps",
            &Map::new(),
            DEFAULT_DEADLINE_MS,
            None,
        ))))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(()));
    mock.expect_receive_body()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Ok(b"not json".to_vec()));
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_tool(ToolCall {
        method: "list_apps".to_owned(),
        arguments: Map::new(),
        deadline_ms: None,
    });

    // Assert
    assert_eq!(
        result,
        Err(ClientError::unavailable(
            "the invoke reply is not valid JSON"
        ))
    );
    Ok(())
}

#[test]
fn test_client_call_admin_opens_one_session_and_sends_the_admin_envelope()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let args = arguments(&[("consent", json!(true))]);
    let value = json!({"ok": true, "session_id": "rec-1", "started_at_ms": 42});
    expect_admin(
        &mut mock,
        &mut sequence,
        "mcp-1",
        "recording.start",
        &args,
        envelope(value.clone()),
    );
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_admin("recording.start", args);

    // Assert
    assert_eq!(result.map(|reply| reply.value), Ok(value));
    assert_eq!(client.session_id.as_deref(), Some(SESSION_ID));
    assert_eq!(client.next_request, 1);
    Ok(())
}

#[test]
fn test_client_call_admin_omits_the_approval_token_even_when_configured()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let args = arguments(&[("consent", json!(true))]);
    let value = json!({"ok": true});
    expect_admin(
        &mut mock,
        &mut sequence,
        "mcp-1",
        "recording.start",
        &args,
        envelope(value.clone()),
    );
    let mut client = UdsClient::from_parts(mock, token_bytes(), Some(APPROVAL_TEXT.to_owned()));

    // Act
    let result = client.call_admin("recording.start", args);

    // Assert
    assert_eq!(result.map(|reply| reply.value), Ok(value));
    Ok(())
}

#[test]
fn test_client_call_admin_reuses_the_session_and_increments_the_request_id()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let start_args = arguments(&[("consent", json!(true))]);
    let stop_args = arguments(&[("session_id", json!("rec-1"))]);
    let start_value = json!({"ok": true, "session_id": "rec-1"});
    let stop_value = json!({"ok": true, "session_id": "rec-1", "ended_at_ms": 7});
    expect_admin(
        &mut mock,
        &mut sequence,
        "mcp-1",
        "recording.start",
        &start_args,
        envelope(start_value.clone()),
    );
    expect_admin(
        &mut mock,
        &mut sequence,
        "mcp-2",
        "recording.stop",
        &stop_args,
        envelope(stop_value.clone()),
    );
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let first = client.call_admin("recording.start", start_args);
    let second = client.call_admin("recording.stop", stop_args);

    // Assert
    assert_eq!(first.map(|reply| reply.value), Ok(start_value));
    assert_eq!(second.map(|reply| reply.value), Ok(stop_value));
    assert_eq!(client.next_request, 2);
    Ok(())
}

#[test]
fn test_client_call_admin_handshake_refusal_returns_a_service_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    expect_send_body(&mut mock, json_bytes(&hello_request_value()));
    let reply = json!({
        "id": HELLO_REQUEST_ID,
        "ok": false,
        "error_code": "unauthorized",
        "error": "runtime handshake refused",
    });
    mock.expect_receive_body()
        .times(1)
        .return_const(Ok(json_bytes(&reply)));
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_admin("recording.status", Map::new());

    // Assert
    assert_eq!(
        result,
        Err(ClientError::service(
            "unauthorized",
            "runtime handshake refused"
        ))
    );
    Ok(())
}

#[test]
fn test_client_call_admin_transport_refusal_returns_a_service_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let empty = Map::new();
    let refusal = json!({
        "id": "mcp-1",
        "ok": false,
        "error_code": "unauthorized",
        "error": "admin requests require an admin-tier peer",
    });
    expect_admin(
        &mut mock,
        &mut sequence,
        "mcp-1",
        "recording.status",
        &empty,
        refusal,
    );
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_admin("recording.status", empty);

    // Assert
    assert_eq!(
        result,
        Err(ClientError::service(
            "unauthorized",
            "admin requests require an admin-tier peer"
        ))
    );
    Ok(())
}

#[test]
fn test_client_call_admin_reply_without_value_returns_invalid_response()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let empty = Map::new();
    expect_admin(
        &mut mock,
        &mut sequence,
        "mcp-1",
        "recording.status",
        &empty,
        json!({"id": "mcp-1", "ok": true}),
    );
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_admin("recording.status", empty);

    // Assert
    assert_eq!(
        result,
        Err(ClientError::service(
            "invalid_response",
            "runtime reply contained no value"
        ))
    );
    Ok(())
}

#[test]
fn test_client_call_admin_send_error_propagates() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let empty = Map::new();
    mock.expect_send_body()
        .with(eq(json_bytes(&admin_request_value(
            "mcp-1",
            "recording.status",
            &empty,
        ))))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Err(ClientError::unavailable("admin send failed")));
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_admin("recording.status", empty);

    // Assert
    assert_eq!(result, Err(ClientError::unavailable("admin send failed")));
    Ok(())
}

#[test]
fn test_client_call_admin_receive_error_propagates() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let empty = Map::new();
    mock.expect_send_body()
        .with(eq(json_bytes(&admin_request_value(
            "mcp-1",
            "recording.status",
            &empty,
        ))))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(()));
    mock.expect_receive_body()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Err(ClientError::unavailable("admin receive failed")));
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_admin("recording.status", empty);

    // Assert
    assert_eq!(
        result,
        Err(ClientError::unavailable("admin receive failed"))
    );
    Ok(())
}

#[test]
fn test_client_call_admin_invalid_json_reply_returns_unavailable()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let empty = Map::new();
    mock.expect_send_body()
        .with(eq(json_bytes(&admin_request_value(
            "mcp-1",
            "recording.status",
            &empty,
        ))))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(()));
    mock.expect_receive_body()
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Ok(b"not json".to_vec()));
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_admin("recording.status", empty);

    // Assert
    assert_eq!(
        result,
        Err(ClientError::unavailable(
            "the admin reply is not valid JSON"
        ))
    );
    Ok(())
}

fn expect_send_body(mock: &mut MockFrameChannel, body: Vec<u8>) {
    mock.expect_send_body()
        .with(eq(body))
        .times(1)
        .returning(|_| Ok(()));
}

#[test]
fn test_client_error_display_and_accessors() {
    // Arrange
    let service = ClientError::service("invalid_request", "bad request");
    let unavailable = ClientError::unavailable("down");

    // Act
    let service_text = service.to_string();
    let unavailable_code = unavailable.code();
    let unavailable_message = unavailable.message();

    // Assert
    assert_eq!(service_text, "invalid_request: bad request");
    assert_eq!(unavailable_code, "unavailable");
    assert_eq!(unavailable_message, "down");
}

#[test]
fn test_client_connect_missing_token_returns_unavailable() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());

    // Act
    let result = UdsClient::connect(&paths);

    // Assert
    assert_eq!(
        result.err(),
        Some(ClientError::unavailable(
            "cannot read the runtime token: a state file operation failed: NotFound"
        ))
    );
    Ok(())
}

#[test]
fn test_client_connect_reads_the_token_and_socket_path() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    paths.write_token(&Token::parse(TOKEN_TEXT.as_bytes())?)?;

    // Act
    let client = UdsClient::connect(&paths)?;

    // Assert
    assert_eq!(client.token, token_bytes());
    assert_eq!(client.approval_token, None);
    assert_eq!(client.session_id, None);
    assert_eq!(client.next_request, 0);
    assert_eq!(client.channel.socket, paths.runtime_socket());
    Ok(())
}

#[test]
fn test_client_connect_reads_the_approval_secret_when_present()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    paths.write_token(&Token::parse(TOKEN_TEXT.as_bytes())?)?;
    paths.write_approval(&ApprovalSecret::parse(APPROVAL_TEXT.as_bytes())?)?;

    // Act
    let client = UdsClient::connect(&paths)?;

    // Assert
    assert_eq!(client.approval_token, Some(APPROVAL_TEXT.to_owned()));
    Ok(())
}

#[test]
fn test_socket_channel_missing_socket_returns_unavailable() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("runtime.sock");
    let mut channel = SocketChannel::new(path);

    // Act
    let result = channel.send_body(vec![1_u8]);

    // Assert
    assert_eq!(
        result,
        Err(ClientError::unavailable(
            "cannot connect to the runtime socket: NotFound"
        ))
    );
    Ok(())
}

#[test]
fn test_socket_channel_send_and_receive_round_trip() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("runtime.sock");
    let listener = UnixListener::bind(&path)?;
    let server = thread::spawn(move || -> Result<Vec<u8>, String> {
        let (mut stream, _) = listener
            .accept()
            .map_err(|error| format!("accept: {error}"))?;
        let body = FrameCodec::read_frame(&mut stream).map_err(|error| format!("read: {error}"))?;
        let frame = FrameCodec::encode(b"reply").map_err(|error| format!("encode: {error}"))?;
        stream
            .write_all(&frame)
            .map_err(|error| format!("write: {error}"))?;
        stream.flush().map_err(|error| format!("flush: {error}"))?;
        Ok(body)
    });
    let mut channel = SocketChannel::new(path);

    // Act
    channel.send_body(b"hello".to_vec())?;
    let reply = channel.receive_body()?;
    let received = server
        .join()
        .map_err(|_| io::Error::other("server thread panicked"))?
        .map_err(io::Error::other)?;

    // Assert
    assert_eq!(received, b"hello");
    assert_eq!(reply, b"reply");
    Ok(())
}

#[test]
fn test_socket_channel_receive_after_peer_close_returns_unavailable()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("runtime.sock");
    let listener = UnixListener::bind(&path)?;
    let server = thread::spawn(move || -> Result<(), String> {
        let (mut stream, _) = listener
            .accept()
            .map_err(|error| format!("accept: {error}"))?;
        let _ = FrameCodec::read_frame(&mut stream).map_err(|error| format!("read: {error}"))?;
        Ok(())
    });
    let mut channel = SocketChannel::new(path);
    channel.send_body(b"one".to_vec())?;

    // Act
    let result = channel.receive_body();
    server
        .join()
        .map_err(|_| io::Error::other("server thread panicked"))?
        .map_err(io::Error::other)?;

    // Assert
    assert_eq!(
        result,
        Err(ClientError::unavailable(
            "cannot read from the runtime service: the connection closed"
        ))
    );
    Ok(())
}

#[test]
fn test_socket_channel_oversize_body_returns_unavailable() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("runtime.sock");
    let _listener = UnixListener::bind(&path)?;
    let mut channel = SocketChannel::new(path);
    let body = vec![0_u8; MAX_BODY + 1];

    // Act
    let result = channel.send_body(body);

    // Assert
    assert_eq!(
        result,
        Err(ClientError::unavailable(format!(
            "cannot send to the runtime service: the connection could not encode the frame: the declared body length {} exceeds the {}-byte cap",
            MAX_BODY + 1,
            MAX_BODY
        )))
    );
    Ok(())
}

#[test]
fn test_client_call_tool_preserves_envelope_attachments() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let attachment =
        cu_core::attachment::top_level("aGVsbG8=", Some("shot-1")).expect("top-level attachment");
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let call = ToolCall {
        method: "get_app_state".to_owned(),
        arguments: Map::new(),
        deadline_ms: None,
    };
    let mut reply = envelope(json!({"ok": true, "pid": 42}));
    reply["attachments"] = json!([attachment]);
    expect_invoke(&mut mock, &mut sequence, "mcp-1", &call, None, reply);
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_tool(call);

    // Assert
    let mapped = result
        .map(crate::mcp::result::ToolReply::into_mcp_result)
        .map_err(|error| error.to_string())?;
    assert_eq!(mapped.get("attachments"), None);
    assert_eq!(mapped["isError"], json!(false));
    let payload = assert_call_tool_result(&mapped);
    assert_eq!(
        payload,
        json!({"ok": true, "pid": 42, "attachments": [attachment]})
    );
    Ok(())
}

#[test]
fn test_client_call_admin_preserves_envelope_attachments() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let attachment =
        cu_core::attachment::top_level("aGVsbG8=", Some("shot-2")).expect("top-level attachment");
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let args = Map::new();
    let mut reply = envelope(json!({"ok": true, "state": "idle"}));
    reply["attachments"] = json!([attachment]);
    expect_admin(
        &mut mock,
        &mut sequence,
        "mcp-1",
        "recording.status",
        &args,
        reply,
    );
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let result = client.call_admin("recording.status", args);

    // Assert
    let mapped = result
        .map(crate::mcp::result::ToolReply::into_mcp_result)
        .map_err(|error| error.to_string())?;
    assert_eq!(mapped.get("attachments"), None);
    assert_eq!(mapped["isError"], json!(false));
    let payload = assert_call_tool_result(&mapped);
    assert_eq!(
        payload,
        json!({"ok": true, "state": "idle", "attachments": [attachment]})
    );
    Ok(())
}

#[test]
fn test_client_call_tool_failure_into_mcp_result_sets_is_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let failure = json!({
        "ok": false,
        "error": "bad args: running_only must be a boolean",
        "error_code": "invalid_arguments",
    });
    let mut mock = MockFrameChannel::new();
    let mut sequence = Sequence::new();
    expect_handshake(&mut mock, &mut sequence);
    let call = ToolCall {
        method: "list_apps".to_owned(),
        arguments: Map::new(),
        deadline_ms: None,
    };
    expect_invoke(
        &mut mock,
        &mut sequence,
        "mcp-1",
        &call,
        None,
        envelope(failure.clone()),
    );
    let mut client = UdsClient::from_parts(mock, token_bytes(), None);

    // Act
    let mapped = client
        .call_tool(call)
        .map(crate::mcp::result::ToolReply::into_mcp_result)
        .map_err(|error| error.to_string())?;

    // Assert
    assert_eq!(mapped.get("attachments"), None);
    assert_eq!(mapped["isError"], json!(true));
    let payload = assert_call_tool_result(&mapped);
    assert_eq!(payload, failure);
    Ok(())
}

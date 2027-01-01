// SPDX-License-Identifier: MIT

//! Unit tests for the JSON-RPC response encoding and the result mapping.

use serde_json::{Value, json};

use super::{
    ERROR_CODE_INVALID_ARGUMENTS, ERROR_MALFORMED_ARGUMENTS, RPC_INVALID_PARAMS,
    RPC_INVALID_REQUEST, RPC_METHOD_NOT_FOUND, RPC_PARSE_ERROR, RPC_TRANSPORT_ERROR, RpcError,
    ToolReply, error_response, malformed_arguments, map_envelope, success_response,
};
use crate::mcp::client::ClientError;
use cu_core::attachment::Attachment;

#[test]
fn test_result_rpc_error_codes_match_json_rpc_2_0() {
    // Arrange
    let expected = [-32700_i64, -32600, -32601, -32602, -32000];

    // Act
    let actual = [
        RPC_PARSE_ERROR,
        RPC_INVALID_REQUEST,
        RPC_METHOD_NOT_FOUND,
        RPC_INVALID_PARAMS,
        RPC_TRANSPORT_ERROR,
    ];

    // Assert
    assert_eq!(actual, expected);
}

#[test]
fn test_result_rpc_error_to_value_without_data_carries_code_and_message() {
    // Arrange
    let error = RpcError::new(RPC_INVALID_REQUEST, "Invalid Request");

    // Act
    let value = error.to_value();

    // Assert
    assert_eq!(error.code(), RPC_INVALID_REQUEST);
    assert_eq!(error.message(), "Invalid Request");
    assert_eq!(error.data(), None);
    assert_eq!(value, json!({"code": -32600, "message": "Invalid Request"}));
}

#[test]
fn test_result_rpc_error_to_value_with_data_carries_data() {
    // Arrange
    let error = RpcError::new(RPC_TRANSPORT_ERROR, "unsupported method")
        .with_data(json!({"error_code": "invalid_request"}));

    // Act
    let value = error.to_value();

    // Assert
    assert_eq!(
        error.data(),
        Some(&json!({"error_code": "invalid_request"}))
    );
    assert_eq!(
        value,
        json!({
            "code": -32000,
            "message": "unsupported method",
            "data": {"error_code": "invalid_request"},
        })
    );
}

#[test]
fn test_result_map_client_error_wraps_the_service_code_and_message() {
    // Arrange
    let client_error = ClientError::service("invalid_request", "unsupported method");

    // Act
    let error = RpcError::from_client(&client_error);

    // Assert
    assert_eq!(error.code(), RPC_TRANSPORT_ERROR);
    assert_eq!(error.message(), "unsupported method");
    assert_eq!(
        error.data(),
        Some(&json!({"error_code": "invalid_request"}))
    );
}

#[test]
fn test_result_success_response_has_jsonrpc_id_and_result() {
    // Arrange
    let id = json!(7);
    let result = json!({"ok": true});

    // Act
    let response = success_response(&id, result.clone());

    // Assert
    assert_eq!(
        response,
        json!({"jsonrpc": "2.0", "id": 7, "result": {"ok": true}})
    );
    assert_eq!(response["result"], result);
}

#[test]
fn test_result_error_response_has_jsonrpc_id_and_error() {
    // Arrange
    let id = json!("request-a");
    let error = RpcError::new(RPC_METHOD_NOT_FOUND, "Method not found: bogus");

    // Act
    let response = error_response(&id, &error);

    // Assert
    assert_eq!(
        response,
        json!({
            "jsonrpc": "2.0",
            "id": "request-a",
            "error": {"code": -32601, "message": "Method not found: bogus"},
        })
    );
}

#[test]
fn test_result_malformed_arguments_returns_a_tool_error_object() {
    // Arrange
    let expected = json!({
        "ok": false,
        "error": "bad args: arguments must be an object",
        "error_code": "invalid_arguments",
    });

    // Act
    let value = malformed_arguments();

    // Assert
    assert_eq!(value, expected);
    assert_eq!(
        ERROR_MALFORMED_ARGUMENTS,
        "bad args: arguments must be an object"
    );
    assert_eq!(ERROR_CODE_INVALID_ARGUMENTS, "invalid_arguments");
}

#[test]
fn test_result_map_envelope_returns_the_tool_value() {
    // Arrange
    let reply = json!({
        "id": "mcp-1",
        "ok": true,
        "value": {"ok": true, "apps": []},
        "attachments": [],
    });

    // Act
    let mapped = map_envelope(reply);

    // Assert
    assert_eq!(
        mapped.map(ToolReply::into_mcp_result),
        Ok(json!({"ok": true, "apps": []}))
    );
}

#[test]
fn test_result_map_envelope_returns_a_failed_tool_value_without_transport_error() {
    // Arrange
    let value = json!({
        "ok": false,
        "error": "bad args: running_only must be a boolean",
        "error_code": "invalid_arguments",
    });
    let reply = json!({
        "id": "mcp-1",
        "ok": false,
        "error": "bad args: running_only must be a boolean",
        "error_code": "invalid_arguments",
        "value": value,
        "attachments": [],
    });

    // Act
    let mapped = map_envelope(reply);

    // Assert
    assert_eq!(mapped.map(ToolReply::into_mcp_result), Ok(value));
}

#[test]
fn test_result_map_envelope_returns_a_service_error_for_a_refusal() {
    // Arrange
    let reply = json!({
        "id": "mcp-1",
        "ok": false,
        "error_code": "invalid_request",
        "error": "unsupported method",
    });

    // Act
    let mapped = map_envelope(reply);

    // Assert
    assert_eq!(
        mapped,
        Err(ClientError::service(
            "invalid_request",
            "unsupported method"
        ))
    );
}

#[test]
fn test_result_map_envelope_refusal_defaults_when_fields_are_absent() {
    // Arrange
    let reply = json!({"id": "mcp-1", "ok": false});

    // Act
    let mapped = map_envelope(reply);

    // Assert
    assert_eq!(
        mapped,
        Err(ClientError::service(
            "invalid_request",
            "runtime request rejected"
        ))
    );
}

#[test]
fn test_result_map_envelope_success_without_value_returns_invalid_response() {
    // Arrange
    let reply = json!({"id": "mcp-1", "ok": true});

    // Act
    let mapped = map_envelope(reply);

    // Assert
    assert_eq!(
        mapped,
        Err(ClientError::service(
            "invalid_response",
            "runtime reply contained no value"
        ))
    );
}

#[test]
fn test_result_map_envelope_null_value_is_returned_as_a_tool_value() {
    // Arrange
    let reply = json!({"id": "mcp-1", "ok": true, "value": Value::Null});

    // Act
    let mapped = map_envelope(reply);

    // Assert
    assert_eq!(mapped.map(ToolReply::into_mcp_result), Ok(Value::Null));
}

fn test_attachment() -> Attachment {
    cu_core::attachment::top_level("aGVsbG8=", Some("shot-1")).expect("attachment")
}

#[test]
fn test_result_map_envelope_keeps_envelope_attachments() {
    // Arrange
    let attachment = test_attachment();
    let reply = json!({
        "id": "mcp-1",
        "ok": true,
        "value": {"ok": true, "apps": []},
        "attachments": [attachment],
    });

    // Act
    let mapped = map_envelope(reply).expect("mapped reply");

    // Assert
    assert_eq!(mapped.attachments, vec![attachment.clone()]);
    assert_eq!(
        mapped.into_mcp_result(),
        json!({
            "ok": true,
            "apps": [],
            "attachments": [attachment],
        })
    );
}

#[test]
fn test_result_tool_reply_without_attachments_adds_no_attachments_key() {
    // Arrange
    let value = json!({"ok": true, "apps": []});

    // Act
    let result = ToolReply::value_only(value.clone()).into_mcp_result();

    // Assert
    assert_eq!(result, value);
    assert_eq!(result.get("attachments"), None);
}

#[test]
fn test_result_map_envelope_ignores_malformed_attachments() {
    // Arrange
    let non_array = json!({
        "id": "mcp-1",
        "ok": true,
        "value": {"ok": true},
        "attachments": "bad",
    });
    let invalid_items = json!({
        "id": "mcp-2",
        "ok": true,
        "value": {"ok": true},
        "attachments": [{"id": 7}],
    });

    // Act
    let mapped = map_envelope(non_array).expect("mapped non-array");
    let mapped_items = map_envelope(invalid_items).expect("mapped invalid items");

    // Assert
    assert_eq!(mapped.attachments, Vec::new());
    assert_eq!(mapped.into_mcp_result(), json!({"ok": true}));
    assert_eq!(mapped_items.attachments, Vec::new());
    assert_eq!(mapped_items.into_mcp_result(), json!({"ok": true}));
}

#[test]
fn test_result_tool_reply_non_object_value_wraps_value_and_attachments() {
    // Arrange
    let attachment = test_attachment();

    // Act
    let result = ToolReply {
        value: Value::Null,
        attachments: vec![attachment.clone()],
    }
    .into_mcp_result();

    // Assert
    assert_eq!(result, json!({"value": null, "attachments": [attachment]}));
}

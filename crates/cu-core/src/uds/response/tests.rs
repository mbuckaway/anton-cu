// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the result envelope and its attachments.

use std::collections::BTreeSet;

use serde_json::{Map, Number, Value, json};

use super::{Attachment, ResultEnvelope};
use crate::uds::json::{RpcId, WireError, WireKeys, snake_case};

fn artifact() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../artifacts/kimicu-uds-protocol.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn keys(value: &Value) -> Result<BTreeSet<String>, Box<dyn std::error::Error>> {
    let object = value
        .as_object()
        .ok_or_else(|| std::io::Error::other("object"))?;
    Ok(object.keys().cloned().collect())
}

fn attachment() -> Attachment {
    Attachment {
        id: "att-1".to_owned(),
        screenshot_id: "shot-1".to_owned(),
        window_id: Some("win-1".to_owned()),
        mime_type: "image/png".to_owned(),
        byte_length: 3,
        data_base64: "AAAA".to_owned(),
        sha256: "00".repeat(32),
    }
}

#[test]
fn uds07_result_envelope_keys() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let artifact = artifact()?;
    let response = artifact["messages"]["RuntimeInvokeResponse"]
        .as_object()
        .ok_or_else(|| std::io::Error::other("RuntimeInvokeResponse"))?;
    let mut expected: BTreeSet<String> = response.keys().map(|key| snake_case(key)).collect();
    expected.insert(WireKeys::ID.to_owned());
    let reply_fields = artifact["handshake"]["replyFields"]
        .as_array()
        .ok_or_else(|| std::io::Error::other("replyFields"))?;
    let session_field = reply_fields
        .iter()
        .filter_map(Value::as_str)
        .find(|field| field.trim_end_matches('?') == WireKeys::SESSION_ID)
        .ok_or_else(|| std::io::Error::other("session_id"))?;
    expected.insert(session_field.trim_end_matches('?').to_owned());
    let envelope = ResultEnvelope {
        id: RpcId::Number(Number::from(42)),
        ok: false,
        request_id: Some("req-1".to_owned()),
        session_id: Some("session-1".to_owned()),
        value: Some(json!({"ok": false, "error": "boom", "error_code": "invalid_request"})),
        attachments: vec![attachment()],
        error: Some("boom".to_owned()),
        error_code: Some("invalid_request".to_owned()),
        meta: Some(Map::new()),
    };

    // Act
    let body = envelope.to_body()?;
    let parsed: Value = serde_json::from_slice(&body)?;

    // Assert
    assert_eq!(keys(&parsed)?, expected);
    Ok(())
}

#[test]
fn test_response_new_omits_nil_optionals() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let envelope = ResultEnvelope::new(RpcId::Null);

    // Act
    let body = envelope.to_body()?;
    let parsed: Value = serde_json::from_slice(&body)?;

    // Assert
    assert_eq!(parsed, json!({"id": null, "ok": true, "attachments": []}));
    Ok(())
}

#[test]
fn test_response_from_value_promotes_error_strings() {
    // Arrange
    let value = json!({"ok": false, "error": "boom", "error_code": "invalid_request"});

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value);

    // Assert
    assert!(!envelope.ok);
    assert_eq!(envelope.error, Some("boom".to_owned()));
    assert_eq!(envelope.error_code, Some("invalid_request".to_owned()));
}

#[test]
fn test_response_from_value_without_error_fields_keeps_none() {
    // Arrange
    let value = json!({"ok": true});

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value);

    // Assert
    assert!(envelope.ok);
    assert_eq!(envelope.error, None);
    assert_eq!(envelope.error_code, None);
}

#[test]
fn test_response_from_value_ignores_non_string_error() {
    // Arrange
    let value = json!({"error": 7, "error_code": ["x"]});

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value);

    // Assert
    assert!(envelope.ok);
    assert_eq!(envelope.error, None);
    assert_eq!(envelope.error_code, None);
}

#[test]
fn test_response_from_body_defaults_ok_to_true() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let body = br#"{"id":7,"attachments":[]}"#;

    // Act
    let envelope = ResultEnvelope::from_body(body)?;

    // Assert
    assert_eq!(
        envelope,
        ResultEnvelope::new(RpcId::Number(Number::from(7)))
    );
    Ok(())
}

#[test]
fn test_response_from_body_ignores_unknown_fields() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let body = br#"{"id":1,"attachments":[],"future_field":true}"#;

    // Act
    let envelope = ResultEnvelope::from_body(body)?;

    // Assert
    assert_eq!(envelope.id, RpcId::Number(Number::from(1)));
    Ok(())
}

#[test]
fn test_response_from_body_non_object_returns_typed_error() {
    // Arrange
    let body = b"[]";

    // Act
    let result = ResultEnvelope::from_body(body);

    // Assert
    assert_eq!(result, Err(WireError::NotAnObject));
}

#[test]
fn test_response_from_body_invalid_json_returns_typed_error() {
    // Arrange
    let body = b"{";

    // Act
    let result = ResultEnvelope::from_body(body);

    // Assert
    assert_eq!(result, Err(WireError::InvalidJson));
}

#[test]
fn test_response_from_body_invalid_id_returns_typed_error() {
    // Arrange
    let body = br#"{"id":true}"#;

    // Act
    let result = ResultEnvelope::from_body(body);

    // Assert
    assert_eq!(result, Err(WireError::InvalidEnvelope));
}

#[test]
fn test_response_attachment_keys_match_artifact() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let artifact = artifact()?;
    let fields = artifact["messages"]["RuntimeAttachment"]
        .as_object()
        .ok_or_else(|| std::io::Error::other("RuntimeAttachment"))?;
    let mut expected: BTreeSet<String> = fields.keys().map(|key| snake_case(key)).collect();
    expected.insert(WireKeys::SCREENSHOT_ID.to_owned());
    expected.insert(WireKeys::WINDOW_ID.to_owned());

    // Act
    let value = serde_json::to_value(attachment())?;

    // Assert
    assert_eq!(keys(&value)?, expected);
    Ok(())
}

#[test]
fn test_response_attachment_omits_absent_window_id() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut attachment = attachment();
    attachment.window_id = None;

    // Act
    let value = serde_json::to_value(&attachment)?;

    // Assert
    assert_eq!(
        value,
        json!({
            "id": "att-1",
            "screenshot_id": "shot-1",
            "mime_type": "image/png",
            "byte_length": 3,
            "data_base64": "AAAA",
            "sha256": "00".repeat(32),
        })
    );
    Ok(())
}

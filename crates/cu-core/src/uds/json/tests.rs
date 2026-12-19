// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the wire keys, `RpcId` and the message types.

use std::collections::BTreeSet;

use serde_json::{Number, Value, json};

use super::{
    MessageKind, RpcId, WireError, WireKeys, generate_wire_key_golden, snake_case, wire_keys_golden,
};

fn artifact() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../artifacts/kimicu-uds-protocol.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

#[test]
fn test_json_wire_keys_match_artifact_snake_case() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let artifact = artifact()?;
    let fields = artifact["messages"]["RuntimeInvokeResponse"]
        .as_object()
        .ok_or_else(|| std::io::Error::other("RuntimeInvokeResponse"))?;

    // Act
    let mapped: BTreeSet<String> = fields.keys().map(|key| snake_case(key)).collect();
    let defined: BTreeSet<String> = [
        WireKeys::REQUEST_ID,
        WireKeys::OK,
        WireKeys::VALUE,
        WireKeys::ATTACHMENTS,
        WireKeys::ERROR,
        WireKeys::ERROR_CODE,
        WireKeys::META,
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();

    // Assert
    assert_eq!(mapped, defined);
    Ok(())
}

#[test]
fn test_json_snake_case_maps_swift_identifiers() {
    // Arrange
    let request = "requestID";
    let session = "sessionID";
    let code = "errorCode";
    let length = "byteLength";

    // Act
    let request_key = snake_case(request);
    let session_key = snake_case(session);
    let code_key = snake_case(code);
    let length_key = snake_case(length);

    // Assert
    assert_eq!(request_key, WireKeys::REQUEST_ID);
    assert_eq!(session_key, WireKeys::SESSION_ID);
    assert_eq!(code_key, WireKeys::ERROR_CODE);
    assert_eq!(length_key, WireKeys::BYTE_LENGTH);
}

#[test]
fn test_json_rpc_id_number_roundtrips_as_number() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let id = RpcId::Number(Number::from(42));

    // Act
    let wire = serde_json::to_value(&id)?;
    let back: RpcId = serde_json::from_value(wire.clone())?;

    // Assert
    assert_eq!(wire, json!(42));
    assert_eq!(back, id);
    Ok(())
}

#[test]
fn test_json_rpc_id_string_roundtrips_as_string() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let id = RpcId::String("req-num".to_owned());

    // Act
    let wire = serde_json::to_value(&id)?;
    let back: RpcId = serde_json::from_value(wire.clone())?;

    // Assert
    assert_eq!(wire, json!("req-num"));
    assert_eq!(back, id);
    Ok(())
}

#[test]
fn test_json_rpc_id_null_roundtrips_as_null() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let id = RpcId::Null;

    // Act
    let wire = serde_json::to_value(&id)?;
    let back: RpcId = serde_json::from_value(wire.clone())?;

    // Assert
    assert_eq!(wire, Value::Null);
    assert_eq!(back, id);
    Ok(())
}

#[test]
fn test_json_rpc_id_large_number_stays_numeric() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let number = Number::from(u64::MAX);

    // Act
    let text = serde_json::to_string(&RpcId::Number(number))?;

    // Assert
    assert_eq!(text, u64::MAX.to_string());
    Ok(())
}

#[test]
fn test_json_rpc_id_float_roundtrips_as_number() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let wire = json!(1.5);

    // Act
    let id: RpcId = serde_json::from_value(wire.clone())?;

    // Assert
    assert_eq!(serde_json::to_value(&id)?, wire);
    Ok(())
}

#[test]
fn test_json_rpc_id_boolean_returns_typed_error() {
    // Arrange
    let wire = json!(true);

    // Act
    let result = serde_json::from_value::<RpcId>(wire);

    // Assert
    assert_eq!(
        result.map_err(|error| error.to_string()),
        Err("the request id is not a number, a string or null".to_owned())
    );
}

#[test]
fn test_json_rpc_id_defaults_to_null() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let id = RpcId::default();

    // Act
    let wire = serde_json::to_value(&id)?;

    // Assert
    assert_eq!(wire, Value::Null);
    Ok(())
}

#[test]
fn test_json_message_kinds_match_artifact_order() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let artifact = artifact()?;
    let listed = artifact["messageTypes"]
        .as_array()
        .ok_or_else(|| std::io::Error::other("messageTypes"))?;
    let expected: Vec<&str> = listed.iter().filter_map(Value::as_str).collect();

    // Act
    let actual: Vec<&str> = MessageKind::ALL.iter().map(MessageKind::as_str).collect();

    // Assert
    assert_eq!(expected.len(), 4);
    assert_eq!(actual, expected);
    Ok(())
}

#[test]
fn test_json_message_kind_from_body_reads_hello() {
    // Arrange
    let body = json!({"type": "hello"});

    // Act
    let kind = MessageKind::from_body(&body);

    // Assert
    assert_eq!(kind, Ok(MessageKind::Hello));
}

#[test]
fn test_json_message_kind_missing_type_returns_typed_error() {
    // Arrange
    let body = json!({});

    // Act
    let kind = MessageKind::from_body(&body);

    // Assert
    assert_eq!(kind, Err(WireError::MissingType));
}

#[test]
fn test_json_message_kind_non_string_type_returns_typed_error() {
    // Arrange
    let body = json!({"type": 1});

    // Act
    let kind = MessageKind::from_body(&body);

    // Assert
    assert_eq!(kind, Err(WireError::TypeNotString));
}

#[test]
fn test_json_message_kind_unknown_type_returns_typed_error() {
    // Arrange
    let body = json!({"type": "bogus"});

    // Act
    let kind = MessageKind::from_body(&body);

    // Assert
    assert_eq!(kind, Err(WireError::UnknownType));
}

#[test]
fn test_json_message_kind_non_object_body_returns_typed_error() {
    // Arrange
    let body = json!("hello");

    // Act
    let kind = MessageKind::from_body(&body);

    // Assert
    assert_eq!(kind, Err(WireError::NotAnObject));
}

#[test]
fn test_json_snake_case_keeps_leading_uppercase_lowercased() {
    // Arrange
    let name = "ID";

    // Act
    let key = snake_case(name);

    // Assert
    assert_eq!(key, "id");
}

#[test]
fn test_json_wire_error_display_returns_each_message() {
    // Arrange
    let not_object = WireError::NotAnObject;
    let invalid_json = WireError::InvalidJson;
    let missing = WireError::MissingType;
    let not_string = WireError::TypeNotString;
    let unknown = WireError::UnknownType;
    let envelope = WireError::InvalidEnvelope;
    let artifact = WireError::InvalidArtifact;

    // Act
    let not_object_message = not_object.to_string();
    let invalid_json_message = invalid_json.to_string();
    let missing_message = missing.to_string();
    let not_string_message = not_string.to_string();
    let unknown_message = unknown.to_string();
    let envelope_message = envelope.to_string();
    let artifact_message = artifact.to_string();

    // Assert
    assert_eq!(not_object_message, "the body is not a JSON object");
    assert_eq!(invalid_json_message, "the body is not valid JSON");
    assert_eq!(missing_message, "the message has no type field");
    assert_eq!(not_string_message, "the message type is not a string");
    assert_eq!(unknown_message, "the message type is not a version-1 type");
    assert_eq!(envelope_message, "the envelope has the wrong field type");
    assert_eq!(artifact_message, "the protocol artifact is malformed");
}

#[test]
fn test_json_snake_case_treats_a_digit_as_lowercase_boundary() {
    // Arrange
    let camel = "utf8Mode";
    let digits = "sha256";

    // Act
    let camel_key = snake_case(camel);
    let digits_key = snake_case(digits);

    // Assert
    assert_eq!(camel_key, "utf8_mode");
    assert_eq!(digits_key, "sha256");
}

#[test]
fn test_json_wire_key_golden_matches_artifact_generation() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let artifact = artifact()?;

    // Act
    let generated = generate_wire_key_golden(&artifact)?;
    let committed = include_str!("wire_keys_golden.rs");

    // Assert
    assert_eq!(committed, generated);
    Ok(())
}

#[test]
fn test_json_wire_key_golden_uses_only_snake_case_wire_keys() {
    // Arrange
    let message_fields = wire_keys_golden::MESSAGE_FIELDS;

    // Act
    let mixed_case: Vec<&str> = message_fields
        .iter()
        .map(|(_, _, wire)| *wire)
        .chain(wire_keys_golden::CAPABILITY_KEYS.iter().copied())
        .chain(wire_keys_golden::HANDSHAKE_REPLY_FIELDS.iter().copied())
        .filter(|wire| wire.chars().any(|character| character.is_ascii_uppercase()))
        .collect();
    let mismatched: Vec<&str> = message_fields
        .iter()
        .filter(|(_, source, wire)| snake_case(source) != *wire)
        .map(|(_, source, _)| *source)
        .collect();

    // Assert
    assert_eq!(mixed_case, Vec::<&str>::new());
    assert_eq!(mismatched, Vec::<&str>::new());
}

#[test]
fn test_json_wire_keys_table_equals_committed_golden() {
    // Act
    let message_fields = WireKeys::MESSAGE_FIELDS;
    let capability_keys = WireKeys::CAPABILITY_KEYS;
    let reply_fields = WireKeys::HANDSHAKE_REPLY_FIELDS;

    // Assert
    assert_eq!(message_fields, wire_keys_golden::MESSAGE_FIELDS);
    assert_eq!(capability_keys, wire_keys_golden::CAPABILITY_KEYS);
    assert_eq!(reply_fields, wire_keys_golden::HANDSHAKE_REPLY_FIELDS);
}

#[test]
fn test_json_wire_key_mapping_covers_every_artifact_message_field()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let artifact = artifact()?;
    let messages = artifact["messages"]
        .as_object()
        .ok_or_else(|| std::io::Error::other("messages"))?;

    // Act
    let missing: Vec<(&str, &str)> = messages
        .iter()
        .flat_map(|(message, fields)| {
            fields.as_object().into_iter().flat_map(move |object| {
                object
                    .keys()
                    .map(move |field| (message.as_str(), field.as_str()))
            })
        })
        .filter(|(message, field)| WireKeys::for_message(message, field).is_none())
        .collect();

    // Assert
    assert_eq!(missing, Vec::<(&str, &str)>::new());
    Ok(())
}

#[test]
fn test_json_wire_key_lookup_uses_the_single_session_id_source() {
    // Act
    let upper = WireKeys::for_source("sessionID");
    let request = WireKeys::for_source("requestID");
    let mixed_case = WireKeys::for_source("sessionId");
    let unknown_field = WireKeys::for_source("noSuchField");
    let unknown_message = WireKeys::for_message("NoSuchMessage", "sessionID");
    let unknown_message_field = WireKeys::for_message("RuntimeHelloResponse", "noSuchField");

    // Assert
    assert_eq!(upper, Some(WireKeys::SESSION_ID));
    assert_eq!(request, Some(WireKeys::REQUEST_ID));
    assert_eq!(mixed_case, None);
    assert_eq!(unknown_field, None);
    assert_eq!(unknown_message, None);
    assert_eq!(unknown_message_field, None);
    assert_eq!(snake_case("sessionId"), WireKeys::SESSION_ID);
    assert_eq!(snake_case("sessionID"), WireKeys::SESSION_ID);
}

#[test]
fn test_json_generate_wire_key_golden_missing_messages_returns_typed_error() {
    // Arrange
    let artifact = json!({"wireCapabilities": {}, "handshake": {"replyFields": []}});

    // Act
    let result = generate_wire_key_golden(&artifact);

    // Assert
    assert_eq!(result, Err(WireError::InvalidArtifact));
}

#[test]
fn test_json_generate_wire_key_golden_non_object_message_returns_typed_error() {
    // Arrange
    let artifact = json!({
        "messages": {"RuntimeHelloRequest": 7},
        "wireCapabilities": {},
        "handshake": {"replyFields": []},
    });

    // Act
    let result = generate_wire_key_golden(&artifact);

    // Assert
    assert_eq!(result, Err(WireError::InvalidArtifact));
}

#[test]
fn test_json_generate_wire_key_golden_missing_capabilities_returns_typed_error() {
    // Arrange
    let artifact = json!({"messages": {}, "handshake": {"replyFields": []}});

    // Act
    let result = generate_wire_key_golden(&artifact);

    // Assert
    assert_eq!(result, Err(WireError::InvalidArtifact));
}

#[test]
fn test_json_generate_wire_key_golden_missing_reply_fields_returns_typed_error() {
    // Arrange
    let artifact = json!({"messages": {}, "wireCapabilities": {}});

    // Act
    let result = generate_wire_key_golden(&artifact);

    // Assert
    assert_eq!(result, Err(WireError::InvalidArtifact));
}

#[test]
fn test_json_generate_wire_key_golden_non_string_reply_field_returns_typed_error() {
    // Arrange
    let artifact = json!({
        "messages": {},
        "wireCapabilities": {},
        "handshake": {"replyFields": [1]},
    });

    // Act
    let result = generate_wire_key_golden(&artifact);

    // Assert
    assert_eq!(result, Err(WireError::InvalidArtifact));
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the envelope rules, the error vocabulary and the hello UUID rule.

use serde_json::{Map, Value, json};

use super::{
    ADMIN_MESSAGE_TYPE, ERROR_ADMISSION, ERROR_APPROVAL, ERROR_CODES, ERROR_HELLO_REQUIRED,
    EnvelopeError, ProtocolError, RESPONSE_TOO_LARGE, SOURCE_MESSAGE_TYPES, optional_uuid,
    parse_envelope,
};
use crate::uds::json::RpcId;

const VALID_UUID: &str = "8421F7FB-16EA-4E68-81F9-ED13EFBE45A1";

fn number(value: i64) -> RpcId {
    RpcId::Number(serde_json::Number::from(value))
}

fn object_of(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

#[test]
fn test_dispatch_unauthorized_error_exposes_code_and_message() {
    // Act
    let error = ProtocolError::unauthorized("hello required");

    // Assert
    assert_eq!(
        (error.code(), error.message()),
        ("unauthorized", "hello required")
    );
}

#[test]
fn test_dispatch_invalid_request_error_exposes_code_and_message() {
    // Act
    let error = ProtocolError::invalid_request("bad value");

    // Assert
    assert_eq!(
        (error.code(), error.message()),
        ("invalid_request", "bad value")
    );
}

#[test]
fn test_dispatch_invalid_menu_owner_error_exposes_code_and_message() {
    // Act
    let error = ProtocolError::invalid_menu_owner("bad owner");

    // Assert
    assert_eq!(
        (error.code(), error.message()),
        ("invalid_menu_owner", "bad owner")
    );
}

#[test]
fn test_dispatch_duplicate_request_error_exposes_code_and_message() {
    // Act
    let error = ProtocolError::duplicate_request("request_id is already in flight");

    // Assert
    assert_eq!(
        (error.code(), error.message()),
        ("duplicate_request", "request_id is already in flight")
    );
}

#[test]
fn test_dispatch_request_not_found_error_exposes_code_and_message() {
    // Act
    let error = ProtocolError::request_not_found("request is not in flight");

    // Assert
    assert_eq!(
        (error.code(), error.message()),
        ("request_not_found", "request is not in flight")
    );
}

#[test]
fn test_dispatch_deadline_exceeded_error_exposes_code_and_message() {
    // Act
    let error = ProtocolError::deadline_exceeded("deadline");

    // Assert
    assert_eq!(
        (error.code(), error.message()),
        ("deadline_exceeded", "deadline")
    );
}

#[test]
fn test_dispatch_approval_required_error_exposes_code_and_message() {
    // Act
    let error = ProtocolError::approval_required(ERROR_APPROVAL);

    // Assert
    assert_eq!(
        (error.code(), error.message()),
        ("approval_required", "approval_token is invalid or missing")
    );
}

#[test]
fn test_dispatch_cancelled_error_exposes_code_and_message() {
    // Act
    let error = ProtocolError::cancelled("runtime request cancelled");

    // Assert
    assert_eq!(
        (error.code(), error.message()),
        ("cancelled", "runtime request cancelled")
    );
}

#[test]
fn test_dispatch_desktop_access_denied_error_exposes_code_and_message() {
    // Act
    let error = ProtocolError::desktop_access_denied(
        "desktop access is off; turn it on in Computer apps and try again",
    );

    // Assert
    assert_eq!(
        (error.code(), error.message()),
        (
            "desktop_access_denied",
            "desktop access is off; turn it on in Computer apps and try again"
        )
    );
}

#[test]
fn test_dispatch_protocol_error_display_uses_code_and_message() {
    // Act
    let error = ProtocolError::invalid_request("bad value");

    // Assert
    assert_eq!(error.to_string(), "invalid_request: bad value");
}

#[test]
fn test_dispatch_error_codes_are_the_frozen_eight() {
    // Act
    let codes = ERROR_CODES;

    // Assert
    assert_eq!(
        codes,
        [
            "unauthorized",
            "invalid_request",
            "invalid_menu_owner",
            "duplicate_request",
            "request_not_found",
            "deadline_exceeded",
            "approval_required",
            "cancelled",
        ]
    );
    assert_eq!(RESPONSE_TOO_LARGE, "response_too_large");
    assert_eq!(ERROR_APPROVAL, "approval_token is invalid or missing");
}

#[test]
fn test_dispatch_source_message_types_stay_the_four_and_admin_is_additive() {
    // Act
    let source = SOURCE_MESSAGE_TYPES;

    // Assert
    assert_eq!(source, ["hello", "finish_cell", "cancel", "invoke"]);
    assert_eq!(ADMIN_MESSAGE_TYPE, "admin");
    assert!(!source.contains(&ADMIN_MESSAGE_TYPE));
}

#[test]
fn test_dispatch_parse_envelope_invalid_json_closes_without_reply() {
    // Act
    let result = parse_envelope(b"not json", false);

    // Assert
    assert_eq!(result.err(), Some(EnvelopeError::CloseNoReply));
}

#[test]
fn test_dispatch_parse_envelope_non_object_closes_without_reply() {
    // Act
    let result = parse_envelope(b"[]", false);

    // Assert
    assert_eq!(result.err(), Some(EnvelopeError::CloseNoReply));
}

#[test]
fn test_dispatch_parse_envelope_empty_object_closes_without_reply() {
    // Act
    let result = parse_envelope(b"{}", false);

    // Assert
    assert_eq!(result.err(), Some(EnvelopeError::CloseNoReply));
}

#[test]
fn test_dispatch_parse_envelope_missing_type_closes_without_reply() {
    // Act
    let result = parse_envelope(br#"{"id":1}"#, false);

    // Assert
    assert_eq!(result.err(), Some(EnvelopeError::CloseNoReply));
}

#[test]
fn test_dispatch_parse_envelope_non_string_type_closes_without_reply() {
    // Act
    let result = parse_envelope(br#"{"type":5}"#, false);

    // Assert
    assert_eq!(result.err(), Some(EnvelopeError::CloseNoReply));
}

#[test]
fn test_dispatch_parse_envelope_hello_without_id_defaults_to_null() {
    // Act
    let result = parse_envelope(br#"{"type":"hello"}"#, false);

    // Assert
    let envelope = result.unwrap_or_else(|_| unreachable_envelope());
    assert_eq!(envelope.kind, "hello");
    assert_eq!(envelope.id, RpcId::Null);
}

#[test]
fn test_dispatch_parse_envelope_preserves_numeric_id() {
    // Act
    let result = parse_envelope(br#"{"type":"hello","id":42}"#, false);

    // Assert
    let envelope = result.unwrap_or_else(|_| unreachable_envelope());
    assert_eq!(envelope.id, number(42));
}

#[test]
fn test_dispatch_parse_envelope_preserves_string_id() {
    // Act
    let result = parse_envelope(br#"{"type":"hello","id":"abc"}"#, false);

    // Assert
    let envelope = result.unwrap_or_else(|_| unreachable_envelope());
    assert_eq!(envelope.id, RpcId::String("abc".to_owned()));
}

#[test]
fn test_dispatch_parse_envelope_preserves_null_id() {
    // Act
    let result = parse_envelope(br#"{"type":"hello","id":null}"#, false);

    // Assert
    let envelope = result.unwrap_or_else(|_| unreachable_envelope());
    assert_eq!(envelope.id, RpcId::Null);
}

#[test]
fn test_dispatch_parse_envelope_non_scalar_id_defaults_to_null() {
    // Act
    let result = parse_envelope(br#"{"type":"hello","id":true}"#, false);

    // Assert
    let envelope = result.unwrap_or_else(|_| unreachable_envelope());
    assert_eq!(envelope.id, RpcId::Null);
}

#[test]
fn test_dispatch_parse_envelope_pre_auth_invoke_returns_unauthorized() {
    // Act
    let result = parse_envelope(br#"{"type":"invoke","id":7}"#, false);

    // Assert
    assert_eq!(
        result.err(),
        Some(EnvelopeError::Unauthorized {
            id: number(7),
            message: ERROR_HELLO_REQUIRED,
        })
    );
}

#[test]
fn test_dispatch_parse_envelope_pre_auth_cancel_returns_unauthorized() {
    // Act
    let result = parse_envelope(br#"{"type":"cancel","id":1}"#, false);

    // Assert
    assert_eq!(
        result.err(),
        Some(EnvelopeError::Unauthorized {
            id: number(1),
            message: ERROR_HELLO_REQUIRED,
        })
    );
}

#[test]
fn test_dispatch_parse_envelope_pre_auth_finish_cell_returns_unauthorized() {
    // Act
    let result = parse_envelope(br#"{"type":"finish_cell","id":2}"#, false);

    // Assert
    assert_eq!(
        result.err(),
        Some(EnvelopeError::Unauthorized {
            id: number(2),
            message: ERROR_HELLO_REQUIRED,
        })
    );
}

#[test]
fn test_dispatch_parse_envelope_pre_auth_admin_returns_unauthorized() {
    // Act
    let result = parse_envelope(br#"{"type":"admin","id":3}"#, false);

    // Assert
    assert_eq!(
        result.err(),
        Some(EnvelopeError::Unauthorized {
            id: number(3),
            message: ERROR_HELLO_REQUIRED,
        })
    );
}

#[test]
fn test_dispatch_parse_envelope_post_auth_invoke_is_accepted() {
    // Act
    let result = parse_envelope(br#"{"type":"invoke","id":4}"#, true);

    // Assert
    let envelope = result.unwrap_or_else(|_| unreachable_envelope());
    assert_eq!(envelope.kind, "invoke");
    assert_eq!(envelope.id, number(4));
}

#[test]
fn test_dispatch_parse_envelope_post_auth_cancel_is_accepted() {
    // Act
    let result = parse_envelope(br#"{"type":"cancel"}"#, true);

    // Assert
    let envelope = result.unwrap_or_else(|_| unreachable_envelope());
    assert_eq!(envelope.kind, "cancel");
}

#[test]
fn test_dispatch_parse_envelope_post_auth_finish_cell_is_accepted() {
    // Act
    let result = parse_envelope(br#"{"type":"finish_cell"}"#, true);

    // Assert
    let envelope = result.unwrap_or_else(|_| unreachable_envelope());
    assert_eq!(envelope.kind, "finish_cell");
}

#[test]
fn test_dispatch_parse_envelope_post_auth_admin_is_accepted() {
    // Act
    let result = parse_envelope(br#"{"type":"admin","id":9}"#, true);

    // Assert
    let envelope = result.unwrap_or_else(|_| unreachable_envelope());
    assert_eq!(envelope.kind, "admin");
    assert_eq!(envelope.id, number(9));
}

#[test]
fn test_dispatch_parse_envelope_unknown_type_pre_auth_returns_invalid_request() {
    // Act
    let result = parse_envelope(br#"{"type":"bogus","id":3}"#, false);

    // Assert
    assert_eq!(
        result.err(),
        Some(EnvelopeError::InvalidRequest {
            id: number(3),
            message: ERROR_ADMISSION,
        })
    );
}

#[test]
fn test_dispatch_parse_envelope_unknown_type_post_auth_returns_invalid_request() {
    // Act
    let result = parse_envelope(br#"{"type":"bogus"}"#, true);

    // Assert
    assert_eq!(
        result.err(),
        Some(EnvelopeError::InvalidRequest {
            id: RpcId::Null,
            message: ERROR_ADMISSION,
        })
    );
}

#[test]
fn test_dispatch_parse_envelope_keeps_unknown_object_fields() {
    // Act
    let result = parse_envelope(br#"{"type":"hello","extra":1}"#, false);

    // Assert
    let envelope = result.unwrap_or_else(|_| unreachable_envelope());
    assert_eq!(envelope.object.get("extra"), Some(&json!(1)));
}

#[test]
fn test_dispatch_envelope_error_close_has_no_id_and_no_protocol_error() {
    // Arrange
    let error = EnvelopeError::CloseNoReply;

    // Assert
    assert_eq!((error.id(), error.protocol_error()), (None, None));
    assert_eq!(error.to_string(), "the envelope closes without a reply");
}

#[test]
fn test_dispatch_envelope_error_unauthorized_exposes_id_and_protocol_error() {
    // Arrange
    let error = EnvelopeError::Unauthorized {
        id: number(7),
        message: ERROR_HELLO_REQUIRED,
    };

    // Assert
    assert_eq!(error.id(), Some(&number(7)));
    assert_eq!(
        error.protocol_error(),
        Some(ProtocolError::unauthorized(ERROR_HELLO_REQUIRED))
    );
    assert_eq!(error.to_string(), ERROR_HELLO_REQUIRED);
}

#[test]
fn test_dispatch_envelope_error_invalid_request_exposes_id_and_protocol_error() {
    // Arrange
    let error = EnvelopeError::InvalidRequest {
        id: number(8),
        message: ERROR_ADMISSION,
    };

    // Assert
    assert_eq!(error.id(), Some(&number(8)));
    assert_eq!(
        error.protocol_error(),
        Some(ProtocolError::invalid_request(ERROR_ADMISSION))
    );
    assert_eq!(error.to_string(), ERROR_ADMISSION);
}

#[test]
fn test_dispatch_optional_uuid_absent_returns_none() {
    // Arrange
    let object = object_of(json!({}));

    // Act
    let result = optional_uuid(&object, "recording_task_id");

    // Assert
    assert_eq!(result, Ok(None));
}

#[test]
fn test_dispatch_optional_uuid_valid_returns_some() {
    // Arrange
    let object = object_of(json!({"recording_task_id": VALID_UUID}));

    // Act
    let result = optional_uuid(&object, "recording_task_id");

    // Assert
    assert_eq!(result, Ok(Some(VALID_UUID.to_owned())));
}

#[test]
fn test_dispatch_optional_uuid_invalid_returns_recording_message() {
    // Arrange
    let object = object_of(json!({"recording_task_id": "not-a-uuid"}));

    // Act
    let result = optional_uuid(&object, "recording_task_id");

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(
            "recording_task_id must be a UUID"
        ))
    );
    assert_eq!(
        result
            .as_ref()
            .err()
            .map(ProtocolError::message)
            .map(str::len),
        Some(32)
    );
}

#[test]
fn test_dispatch_optional_uuid_non_string_returns_invalid_request() {
    // Arrange
    let object = object_of(json!({"recording_task_id": 7}));

    // Act
    let result = optional_uuid(&object, "recording_task_id");

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(
            "recording_task_id must be a UUID"
        ))
    );
}

#[test]
fn test_dispatch_optional_uuid_observation_context_message() {
    // Arrange
    let object = object_of(json!({"observation_context": "not-a-uuid"}));

    // Act
    let result = optional_uuid(&object, "observation_context");

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(
            "observation_context must be a UUID"
        ))
    );
}

fn unreachable_envelope() -> super::ParsedEnvelope {
    super::ParsedEnvelope {
        kind: String::new(),
        id: RpcId::Null,
        object: Map::new(),
    }
}

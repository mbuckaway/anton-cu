// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the result envelope and its attachments.

use std::collections::BTreeSet;

use serde_json::{Map, Number, Value, json};

use super::{Attachment, PrepareOutcome, ResultEnvelope, decode_base64, prepare};
use crate::uds::frame::MAX_BODY;
use crate::uds::handshake::sha256_hex;
use crate::uds::json::{RpcId, WireError, WireKeys, snake_case};

fn artifact() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../artifacts/kimicu-uds-protocol.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn too_large_fixture() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/kimicu-0.7.10/uds/response-too-large.json"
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
        window_id: Some(7),
        mime_type: "image/png".to_owned(),
        byte_length: 3,
        data_base64: "AAAA".to_owned(),
        sha256: "00".repeat(32),
    }
}

fn prepared_body(outcome: PrepareOutcome) -> Result<(Vec<u8>, bool), Box<dyn std::error::Error>> {
    match outcome {
        PrepareOutcome::Body { body, discarded } => Ok((body, discarded)),
        PrepareOutcome::Close => Err(std::io::Error::other("expected a body, got Close").into()),
    }
}

fn envelope_with_body_len(target: usize) -> Result<ResultEnvelope, Box<dyn std::error::Error>> {
    let mut envelope = ResultEnvelope::new(RpcId::Number(Number::from(42)));
    envelope.request_id = Some("req-1".to_owned());
    envelope.session_id = Some("session-1".to_owned());
    envelope.value = Some(json!({"pad": ""}));
    let base = envelope.to_body()?.len();
    if target < base {
        Err(std::io::Error::other("target body length is shorter than the envelope").into())
    } else {
        envelope.value = Some(json!({"pad": "a".repeat(target - base)}));
        Ok(envelope)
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
    let value = json!({
        "ok": false,
        "error": "boom",
        "error_code": "invalid_request",
        "image_b64": "AAAA",
    });
    let mut envelope = ResultEnvelope::from_value(RpcId::Number(Number::from(42)), value);
    envelope.request_id = Some("req-1".to_owned());
    envelope.session_id = Some("session-1".to_owned());
    envelope.meta = Some(Map::new());

    // Act
    let body = envelope.to_body()?;
    let parsed: Value = serde_json::from_slice(&body)?;

    // Assert
    assert_eq!(keys(&parsed)?, expected);
    assert_eq!(parsed["attachments"].as_array().map(Vec::len), Some(1));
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

#[test]
fn test_response_attachment_serializes_window_id_as_a_number()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let attachment = attachment();

    // Act
    let value = serde_json::to_value(&attachment)?;

    // Assert
    assert_eq!(value["window_id"], json!(7));
    Ok(())
}

#[test]
fn test_response_hydrate_top_level_image_builds_attachment() {
    // Arrange
    let value = json!({"image_b64": "aGVsbG8=", "screenshot_id": "shot-1"});

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value);

    // Assert
    assert_eq!(
        envelope.attachments,
        vec![Attachment {
            id: "screenshot".to_owned(),
            screenshot_id: "shot-1".to_owned(),
            window_id: None,
            mime_type: "image/jpeg".to_owned(),
            byte_length: 5,
            data_base64: "aGVsbG8=".to_owned(),
            sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824".to_owned(),
        }]
    );
    assert_eq!(envelope.value, Some(json!({"screenshot_id": "shot-1"})));
}

#[test]
fn test_response_hydrate_top_level_image_without_screenshot_id_falls_back() {
    // Arrange
    let value = json!({"image_b64": "QQ=="});

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value);

    // Assert
    assert_eq!(
        envelope.attachments,
        vec![Attachment {
            id: "screenshot".to_owned(),
            screenshot_id: "screenshot".to_owned(),
            window_id: None,
            mime_type: "image/jpeg".to_owned(),
            byte_length: 1,
            data_base64: "QQ==".to_owned(),
            sha256: "559aead08264d5795d3909718cdd05abd49572e84fe55590eef31a88a08fdffd".to_owned(),
        }]
    );
}

#[test]
fn test_response_hydrate_invalid_top_level_image_adds_no_attachment() {
    // Arrange
    let value = json!({"image_b64": "not base64!", "screenshot_id": "shot-1"});

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value);

    // Assert
    assert_eq!(envelope.attachments, Vec::new());
    assert_eq!(envelope.value, Some(json!({"screenshot_id": "shot-1"})));
}

#[test]
fn test_response_hydrate_non_string_top_level_image_adds_no_attachment() {
    // Arrange
    let value = json!({"image_b64": 7, "screenshot_id": "shot-1"});

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value);

    // Assert
    assert_eq!(envelope.attachments, Vec::new());
    assert_eq!(envelope.value, Some(json!({"screenshot_id": "shot-1"})));
}

#[test]
fn test_response_hydrate_missing_image_keeps_attachments_empty() {
    // Arrange
    let value = json!({"screenshot_id": "shot-1"});

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value.clone());

    // Assert
    assert_eq!(envelope.attachments, Vec::new());
    assert_eq!(envelope.value, Some(value));
}

#[test]
fn test_response_hydrate_non_object_value_leaves_attachments_empty() {
    // Arrange
    let value = json!("not an object");

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value.clone());

    // Assert
    assert_eq!(envelope.attachments, Vec::new());
    assert_eq!(envelope.value, Some(value));
}

#[test]
fn test_response_hydrate_screenshots_builds_attachments_and_removes_image_keys()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let value = json!({
        "screenshots": [
            {"id": "shot-a", "image_b64": "QQ=="},
            {"id": "shot-b", "window_id": 9, "image_b64": "QUI="},
            {"id": "shot-c"}
        ]
    });

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value);

    // Assert
    assert_eq!(
        envelope.attachments,
        vec![
            Attachment {
                id: "screenshot:0".to_owned(),
                screenshot_id: "shot-a".to_owned(),
                window_id: Some(0),
                mime_type: "image/jpeg".to_owned(),
                byte_length: 1,
                data_base64: "QQ==".to_owned(),
                sha256: "559aead08264d5795d3909718cdd05abd49572e84fe55590eef31a88a08fdffd"
                    .to_owned(),
            },
            Attachment {
                id: "screenshot:9".to_owned(),
                screenshot_id: "shot-b".to_owned(),
                window_id: Some(9),
                mime_type: "image/jpeg".to_owned(),
                byte_length: 2,
                data_base64: "QUI=".to_owned(),
                sha256: "38164fbd17603d73f696b8b4d72664d735bb6a7c88577687fd2ae33fd6964153"
                    .to_owned(),
            },
        ]
    );
    let attachments = serde_json::to_value(&envelope.attachments)?;
    assert_eq!(attachments[0]["window_id"], json!(0));
    assert_eq!(attachments[1]["window_id"], json!(9));
    assert_eq!(
        envelope.value,
        Some(json!({
            "screenshots": [
                {"id": "shot-a"},
                {"id": "shot-b", "window_id": 9},
                {"id": "shot-c"}
            ]
        }))
    );
    Ok(())
}

#[test]
fn test_response_hydrate_screenshot_without_id_or_window_uses_fallbacks() {
    // Arrange
    let value = json!({
        "screenshot_id": "top-shot",
        "screenshots": [{"image_b64": "QUJD"}]
    });

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value);

    // Assert
    assert_eq!(
        envelope.attachments,
        vec![Attachment {
            id: "screenshot:0".to_owned(),
            screenshot_id: "screenshot".to_owned(),
            window_id: Some(0),
            mime_type: "image/jpeg".to_owned(),
            byte_length: 3,
            data_base64: "QUJD".to_owned(),
            sha256: "b5d4045c3f466fa91fe2cc6abe79232a1a57cdf104f7a26e716e0a1e2789df78".to_owned(),
        }]
    );
}

#[test]
fn test_response_hydrate_screenshots_dedupes_top_level_screenshot_id() {
    // Arrange
    let value = json!({
        "image_b64": "aGVsbG8=",
        "screenshot_id": "shot-1",
        "screenshots": [
            {"id": "shot-1", "image_b64": "QQ=="},
            {"id": "shot-2", "window_id": 4, "image_b64": "QUI="},
            {}
        ]
    });

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value);

    // Assert
    assert_eq!(envelope.attachments.len(), 2);
    assert_eq!(envelope.attachments[0].id, "screenshot");
    assert_eq!(
        envelope.attachments[1],
        Attachment {
            id: "screenshot:4".to_owned(),
            screenshot_id: "shot-2".to_owned(),
            window_id: Some(4),
            mime_type: "image/jpeg".to_owned(),
            byte_length: 2,
            data_base64: "QUI=".to_owned(),
            sha256: "38164fbd17603d73f696b8b4d72664d735bb6a7c88577687fd2ae33fd6964153".to_owned(),
        }
    );
    assert_eq!(
        envelope.value,
        Some(json!({
            "screenshot_id": "shot-1",
            "screenshots": [
                {"id": "shot-1"},
                {"id": "shot-2", "window_id": 4},
                {}
            ]
        }))
    );
}

#[test]
fn test_response_hydrate_screenshot_invalid_base64_drops_key_only() {
    // Arrange
    let value = json!({"screenshots": [{"id": "shot-a", "image_b64": "AA!A"}]});

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value);

    // Assert
    assert_eq!(envelope.attachments, Vec::new());
    assert_eq!(
        envelope.value,
        Some(json!({"screenshots": [{"id": "shot-a"}]}))
    );
}

#[test]
fn test_response_hydrate_screenshot_non_string_image_drops_key_only() {
    // Arrange
    let value = json!({"screenshots": [{"id": "shot-a", "image_b64": 7}]});

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value);

    // Assert
    assert_eq!(envelope.attachments, Vec::new());
    assert_eq!(
        envelope.value,
        Some(json!({"screenshots": [{"id": "shot-a"}]}))
    );
}

#[test]
fn test_response_hydrate_preserves_untouched_screenshots_without_images() {
    // Arrange
    let value = json!({
        "screenshots": [
            {"id": "shot-a", "keep": true},
            {"id": "shot-b", "image_b64": "QQ=="}
        ]
    });

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value);

    // Assert
    assert_eq!(envelope.attachments.len(), 1);
    assert_eq!(
        envelope.value,
        Some(json!({
            "screenshots": [
                {"id": "shot-a", "keep": true},
                {"id": "shot-b"}
            ]
        }))
    );
}

#[test]
fn test_response_hydrate_screenshots_wrong_type_is_unchanged() {
    // Arrange
    let value = json!({"screenshots": "not an array"});

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value.clone());

    // Assert
    assert_eq!(envelope.attachments, Vec::new());
    assert_eq!(envelope.value, Some(value));
}

#[test]
fn test_response_hydrate_screenshots_non_object_element_is_unchanged() {
    // Arrange
    let value = json!({"screenshots": [{"id": "shot-a", "image_b64": "QQ=="}, 5]});

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value.clone());

    // Assert
    assert_eq!(envelope.attachments, Vec::new());
    assert_eq!(envelope.value, Some(value));
}

#[test]
fn test_response_base64_decodes_empty_string_to_empty_bytes() {
    // Arrange
    let input = "";

    // Act
    let decoded = decode_base64(input);

    // Assert
    assert_eq!(decoded, Some(Vec::new()));
}

#[test]
fn test_response_base64_decodes_one_padded_byte() {
    // Arrange
    let input = "QQ==";

    // Act
    let decoded = decode_base64(input);

    // Assert
    assert_eq!(decoded, Some(b"A".to_vec()));
}

#[test]
fn test_response_base64_decodes_two_padded_bytes() {
    // Arrange
    let input = "QUI=";

    // Act
    let decoded = decode_base64(input);

    // Assert
    assert_eq!(decoded, Some(b"AB".to_vec()));
}

#[test]
fn test_response_base64_decodes_three_unpadded_bytes() {
    // Arrange
    let input = "QUJD";

    // Act
    let decoded = decode_base64(input);

    // Assert
    assert_eq!(decoded, Some(b"ABC".to_vec()));
}

#[test]
fn test_response_base64_decodes_lowercase_and_digits() {
    // Arrange
    let input = "aGVsbG8=";

    // Act
    let decoded = decode_base64(input);

    // Assert
    assert_eq!(decoded, Some(b"hello".to_vec()));
}

#[test]
fn test_response_base64_decodes_plus_and_slash_alphabet() {
    // Arrange
    let input = "+/8=";

    // Act
    let decoded = decode_base64(input);

    // Assert
    assert_eq!(decoded, Some(vec![0xfb, 0xff]));
}

#[test]
fn test_response_base64_rejects_length_not_multiple_of_four() {
    // Arrange
    let input = "QQ";

    // Act
    let decoded = decode_base64(input);

    // Assert
    assert_eq!(decoded, None);
}

#[test]
fn test_response_base64_rejects_invalid_first_char() {
    // Arrange
    let input = "!AAA";

    // Act
    let decoded = decode_base64(input);

    // Assert
    assert_eq!(decoded, None);
}

#[test]
fn test_response_base64_rejects_invalid_second_char() {
    // Arrange
    let input = "A!AA";

    // Act
    let decoded = decode_base64(input);

    // Assert
    assert_eq!(decoded, None);
}

#[test]
fn test_response_base64_rejects_invalid_third_char() {
    // Arrange
    let input = "AA!A";

    // Act
    let decoded = decode_base64(input);

    // Assert
    assert_eq!(decoded, None);
}

#[test]
fn test_response_base64_rejects_invalid_fourth_char() {
    // Arrange
    let input = "AAA!";

    // Act
    let decoded = decode_base64(input);

    // Assert
    assert_eq!(decoded, None);
}

#[test]
fn test_response_base64_rejects_padding_in_second_position() {
    // Arrange
    let input = "A===";

    // Act
    let decoded = decode_base64(input);

    // Assert
    assert_eq!(decoded, None);
}

#[test]
fn test_response_base64_rejects_padding_in_third_position_without_fourth() {
    // Arrange
    let input = "AA=A";

    // Act
    let decoded = decode_base64(input);

    // Assert
    assert_eq!(decoded, None);
}

#[test]
fn test_response_prepare_under_limit_returns_the_encoded_envelope()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let fixture = too_large_fixture()?;
    let limit = usize::try_from(
        fixture["observed"]["limit_bytes"]
            .as_u64()
            .ok_or_else(|| std::io::Error::other("limit_bytes"))?,
    )?;
    let envelope = ResultEnvelope::new(RpcId::Number(Number::from(42)));
    let expected = envelope.to_body()?;

    // Act
    let outcome = prepare(&envelope, limit);

    // Assert
    assert_eq!(limit, MAX_BODY);
    assert_eq!(
        outcome,
        PrepareOutcome::Body {
            body: expected,
            discarded: false,
        }
    );
    Ok(())
}

#[test]
fn test_response_prepare_at_exact_limit_fits_without_fallback()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let fixture = too_large_fixture()?;
    let limit = usize::try_from(
        fixture["observed"]["limit_bytes"]
            .as_u64()
            .ok_or_else(|| std::io::Error::other("limit_bytes"))?,
    )?;
    let envelope = envelope_with_body_len(limit)?;
    let expected = envelope.to_body()?;

    // Act
    let outcome = prepare(&envelope, limit);

    // Assert
    assert_eq!(expected.len(), limit);
    assert_eq!(
        outcome,
        PrepareOutcome::Body {
            body: expected,
            discarded: false,
        }
    );
    Ok(())
}

#[test]
fn test_response_prepare_one_byte_over_limit_returns_fixture_fallback()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let fixture = too_large_fixture()?;
    let observed = fixture["observed"]
        .as_object()
        .ok_or_else(|| std::io::Error::other("observed"))?;
    let limit = usize::try_from(
        observed["limit_bytes"]
            .as_u64()
            .ok_or_else(|| std::io::Error::other("limit_bytes"))?,
    )?;
    let error_code = observed["error_code"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("error_code"))?;
    let error_text = observed["error_text"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("error_text"))?;
    let error_sha = observed["error_text_sha256"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("error_text_sha256"))?;
    let error_bytes = usize::try_from(
        observed["error_bytes"]
            .as_u64()
            .ok_or_else(|| std::io::Error::other("error_bytes"))?,
    )?;
    let merged_keys = observed["merged_id_keys"]
        .as_array()
        .ok_or_else(|| std::io::Error::other("merged_id_keys"))?;
    let mut expected_keys: BTreeSet<String> = merged_keys
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    expected_keys.insert(WireKeys::OK.to_owned());
    expected_keys.insert(WireKeys::ERROR_CODE.to_owned());
    expected_keys.insert(WireKeys::ERROR.to_owned());
    let envelope = envelope_with_body_len(limit + 1)?;

    // Act
    let outcome = prepare(&envelope, limit);
    let (body, discarded) = prepared_body(outcome)?;
    let parsed: Value = serde_json::from_slice(&body)?;

    // Assert
    assert!(body.len() <= limit);
    assert!(discarded);
    assert_eq!(keys(&parsed)?, expected_keys);
    assert_eq!(parsed[WireKeys::OK], json!(false));
    assert_eq!(parsed[WireKeys::ID], json!(42));
    assert_eq!(parsed[WireKeys::REQUEST_ID], json!("req-1"));
    assert_eq!(parsed[WireKeys::SESSION_ID], json!("session-1"));
    assert_eq!(parsed[WireKeys::ERROR_CODE], json!(error_code));
    assert_eq!(parsed[WireKeys::ERROR], json!(error_text));
    let parsed_error = parsed[WireKeys::ERROR]
        .as_str()
        .ok_or_else(|| std::io::Error::other("error"))?;
    assert_eq!(parsed_error.len(), error_bytes);
    assert_eq!(sha256_hex(parsed_error.as_bytes()), error_sha);
    Ok(())
}

#[test]
fn test_response_prepare_fallback_still_over_limit_closes() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let fixture = too_large_fixture()?;
    let limit = usize::try_from(
        fixture["observed"]["error_bytes"]
            .as_u64()
            .ok_or_else(|| std::io::Error::other("error_bytes"))?,
    )?;
    let envelope = envelope_with_body_len(limit + 1)?;

    // Act
    let outcome = prepare(&envelope, limit);

    // Assert
    assert_eq!(outcome, PrepareOutcome::Close);
    Ok(())
}

#[test]
fn test_response_prepare_over_limit_omits_absent_optional_ids_and_preserves_string_id()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let fixture = too_large_fixture()?;
    let observed = &fixture["observed"];
    let error_code = observed["error_code"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("error_code"))?;
    let error_text = observed["error_text"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("error_text"))?;
    let limit = 1_000_usize;
    let mut envelope = ResultEnvelope::new(RpcId::String("req-7".to_owned()));
    envelope.value = Some(json!({"pad": "a".repeat(2_000)}));

    // Act
    let outcome = prepare(&envelope, limit);
    let (body, discarded) = prepared_body(outcome)?;
    let parsed: Value = serde_json::from_slice(&body)?;

    // Assert
    assert!(discarded);
    assert_eq!(
        keys(&parsed)?,
        BTreeSet::from([
            WireKeys::ID.to_owned(),
            WireKeys::OK.to_owned(),
            WireKeys::ERROR_CODE.to_owned(),
            WireKeys::ERROR.to_owned(),
        ])
    );
    assert_eq!(parsed[WireKeys::ID], json!("req-7"));
    assert_eq!(parsed[WireKeys::ERROR_CODE], json!(error_code));
    assert_eq!(parsed[WireKeys::ERROR], json!(error_text));
    Ok(())
}

#[test]
fn test_response_prepare_removes_image_b64_before_sizing() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let value = json!({"image_b64": "aGVsbG8=", "screenshot_id": "shot-1"});
    let envelope = ResultEnvelope::from_value(RpcId::Number(Number::from(42)), value);
    let expected = envelope.to_body()?;
    let limit = expected.len();

    // Act
    let outcome = prepare(&envelope, limit);

    // Assert
    assert_eq!(
        outcome,
        PrepareOutcome::Body {
            body: expected,
            discarded: false,
        }
    );
    let parsed: Value = serde_json::from_slice(&envelope.to_body()?)?;
    assert_eq!(parsed["value"], json!({"screenshot_id": "shot-1"}));
    assert_eq!(parsed["attachments"].as_array().map(Vec::len), Some(1));
    Ok(())
}

#[test]
fn test_response_source_does_not_persist_or_log_payloads() {
    // Arrange
    let source = include_str!("../response.rs");
    let forbidden = [
        "std::fs",
        "std::io::stdout",
        "std::io::stderr",
        "println!",
        "eprintln!",
        "dbg!",
    ];

    // Act
    let hits: Vec<&str> = forbidden
        .into_iter()
        .filter(|needle| source.contains(needle))
        .collect();

    // Assert
    assert_eq!(hits, Vec::<&str>::new());
}

#[test]
fn test_response_from_value_extends_valid_attachments_array()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let existing = attachment();
    let value = json!({"ok": true, "attachments": [serde_json::to_value(&existing)?]});

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value);

    // Assert
    assert_eq!(envelope.attachments, vec![existing]);
    assert_eq!(envelope.value, Some(json!({"ok": true})));
    Ok(())
}

#[test]
fn test_response_from_value_ignores_invalid_attachments_array() {
    // Arrange
    let value = json!({"attachments": [{"id": "bad"}]});

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value);

    // Assert
    assert!(envelope.attachments.is_empty());
    assert_eq!(envelope.value, Some(json!({})));
}

#[test]
fn test_response_from_value_removes_non_array_attachments_payload() {
    // Arrange
    let value = json!({"attachments": "not-an-array"});

    // Act
    let envelope = ResultEnvelope::from_value(RpcId::Null, value);

    // Assert
    assert!(envelope.attachments.is_empty());
    assert_eq!(envelope.value, Some(json!({})));
}

#[test]
fn test_response_prepare_empty_limit_still_closes_when_fallback_exceeds() {
    // Arrange
    let mut envelope = ResultEnvelope::new(RpcId::Null);
    envelope.value = Some(json!({"pad": "a".repeat(1_000)}));

    // Act
    let outcome = prepare(&envelope, 1);

    // Assert
    assert_eq!(outcome, PrepareOutcome::Close);
}

#[test]
fn test_response_unknown_fields_decode_and_are_not_emitted_on_write()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let body = br#"{
        "id": 1,
        "attachments": [{
            "id": "att-1",
            "screenshot_id": "shot-1",
            "mime_type": "image/png",
            "byte_length": 3,
            "data_base64": "AAAA",
            "sha256": "00",
            "future_attachment_field": true
        }],
        "future_envelope_field": true
    }"#;

    // Act
    let envelope = ResultEnvelope::from_body(body)?;
    let encoded = envelope.to_body()?;
    let parsed: Value = serde_json::from_slice(&encoded)?;

    // Assert
    assert_eq!(envelope.attachments.len(), 1);
    assert_eq!(parsed.get("future_envelope_field"), None);
    assert_eq!(
        parsed["attachments"][0].get("future_attachment_field"),
        None
    );
    assert_eq!(parsed["id"], json!(1));
    Ok(())
}

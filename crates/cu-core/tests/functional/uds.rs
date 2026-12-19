// SPDX-License-Identifier: LicenseRef-Proprietary

//! Functional tests for the UDS result-envelope response cap.

use std::collections::BTreeSet;
use std::time::Duration;

use cu_core::uds::cancel::{CancelOutcome, cancel};
use cu_core::uds::deadline::{Deadline, DeadlineOutcome, complete};
use cu_core::uds::dispatch::{EnvelopeError, parse_envelope};
use cu_core::uds::frame::MAX_BODY;
use cu_core::uds::invoke::{InvokeRequest, Session};
use cu_core::uds::json::{RpcId, WireKeys, generate_wire_key_golden, snake_case};
use cu_core::uds::pending::Pending;
use cu_core::uds::response::{PrepareOutcome, ResultEnvelope, prepare};
use serde_json::{Map, Number, Value, json};

mod clock_mock {
    use std::time::Duration;

    mockall::mock! {
        pub Clock {}
        impl cu_core::clock::Clock for Clock {
            fn now(&self) -> Duration;
        }
    }
}

fn clock_at(millis: u64) -> clock_mock::MockClock {
    let mut clock = clock_mock::MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(millis));
    clock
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

fn prepared_body(outcome: PrepareOutcome) -> Result<(Vec<u8>, bool), Box<dyn std::error::Error>> {
    match outcome {
        PrepareOutcome::Body { body, discarded } => Ok((body, discarded)),
        PrepareOutcome::Close => Err(std::io::Error::other("expected a prepared body").into()),
    }
}

#[test]
fn uds06_response_too_large_fallback() -> Result<(), Box<dyn std::error::Error>> {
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
    let error_bytes = usize::try_from(
        observed["error_bytes"]
            .as_u64()
            .ok_or_else(|| std::io::Error::other("error_bytes"))?,
    )?;
    let merged_id_keys = observed["merged_id_keys"]
        .as_array()
        .ok_or_else(|| std::io::Error::other("merged_id_keys"))?;
    let mut expected_keys: BTreeSet<String> = merged_id_keys
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    expected_keys.insert(WireKeys::OK.to_owned());
    expected_keys.insert(WireKeys::ERROR_CODE.to_owned());
    expected_keys.insert(WireKeys::ERROR.to_owned());
    let mut envelope = ResultEnvelope::from_value(
        RpcId::Number(Number::from(42)),
        json!({"pad": "a".repeat(limit)}),
    );
    envelope.request_id = Some("req-1".to_owned());
    envelope.session_id = Some("session-1".to_owned());

    // Act
    let outcome = prepare(&envelope, limit);
    let (body, discarded) = prepared_body(outcome)?;
    let parsed: Value = serde_json::from_slice(&body)?;
    let fallback_over_limit = prepare(&envelope, error_bytes);

    // Assert
    assert_eq!(limit, MAX_BODY);
    assert_eq!(limit, 8 * 1024 * 1024);
    assert_eq!(error_code, "response_too_large");
    assert_eq!(error_code.len(), 18);
    assert_eq!(error_bytes, 300);
    assert_eq!(error_text.len(), error_bytes);
    assert!(body.len() <= limit);
    assert!(discarded);
    assert_eq!(keys(&parsed)?, expected_keys);
    assert_eq!(parsed[WireKeys::OK], json!(false));
    assert_eq!(parsed[WireKeys::ID], json!(42));
    assert_eq!(parsed[WireKeys::REQUEST_ID], json!("req-1"));
    assert_eq!(parsed[WireKeys::SESSION_ID], json!("session-1"));
    assert_eq!(parsed[WireKeys::ERROR_CODE], json!(error_code));
    assert_eq!(parsed[WireKeys::ERROR], json!(error_text));
    assert_eq!(
        parsed[WireKeys::ERROR].as_str().map(str::len),
        Some(error_bytes)
    );
    assert_eq!(fallback_over_limit, PrepareOutcome::Close);
    Ok(())
}

fn assert_envelope_and_error_preserve_id(
    id: &RpcId,
    expected: &Value,
) -> Result<(), Box<dyn std::error::Error>> {
    let request = json!({"type": "invoke", "id": id, "request_id": "req-1"});
    let parsed = parse_envelope(&serde_json::to_vec(&request)?, true)?;
    assert_eq!(parsed.id, *id);

    let pre_auth = json!({"type": "invoke", "id": id});
    let error = parse_envelope(&serde_json::to_vec(&pre_auth)?, false)
        .err()
        .ok_or_else(|| std::io::Error::other("expected an unauthorized refusal"))?;
    let EnvelopeError::Unauthorized { id: carried, .. } = error else {
        return Err(std::io::Error::other("expected an unauthorized refusal").into());
    };
    assert_eq!(serde_json::to_value(&carried)?, *expected);

    let error_reply = json!({
        "id": id,
        "ok": false,
        "attachments": [],
        "error_code": "invalid_request",
        "error": "boom",
    });
    let result = ResultEnvelope::from_body(&serde_json::to_vec(&error_reply)?)?;
    let wire: Value = serde_json::from_slice(&result.to_body()?)?;
    assert_eq!(wire.get(WireKeys::ID), Some(expected));
    Ok(())
}

fn assert_deadline_preserves_id(
    id: &RpcId,
    expected: &Value,
) -> Result<(), Box<dyn std::error::Error>> {
    let request = InvokeRequest {
        request_id: "req-num".to_owned(),
        method: "list_apps".to_owned(),
        arguments: Map::new(),
        deadline_ms: 10,
    };
    let mut pending = Pending::new();
    pending.register_request(&request.request_id, &request.method);
    let deadline = Deadline::start(Duration::ZERO, 10);
    let clock = clock_at(10);

    let outcome = complete(&mut pending, id, &request, "session-1", &deadline, &clock);

    let DeadlineOutcome::Expired { reply, .. } = outcome else {
        return Err(std::io::Error::other("the deadline did not expire").into());
    };
    let wire: Value = serde_json::from_slice(&reply)?;
    assert_eq!(wire.get(WireKeys::ID), Some(expected));
    Ok(())
}

fn assert_cancel_preserves_id(
    id: &RpcId,
    expected: &Value,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut session = Session::new();
    session.authenticate("session-1".to_owned());
    session.reserve("req-num");
    let object = json!({
        "type": "cancel",
        "id": id,
        "request_id": "req-num",
        "session_id": "session-1",
    });
    let fields = object
        .as_object()
        .ok_or_else(|| std::io::Error::other("cancel object"))?;
    let clock = clock_at(5);

    let outcome = cancel(&mut session, id, fields, &clock);

    let CancelOutcome::Cancelled { reply, .. } = outcome else {
        return Err(std::io::Error::other("the cancel did not find the request").into());
    };
    let wire: Value = serde_json::from_slice(&reply)?;
    assert_eq!(wire.get(WireKeys::ID), Some(expected));
    Ok(())
}

#[test]
fn uds20_rpc_id_type_preservation() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: read the committed fixture captured from the pin.
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/kimicu-0.7.10/uds/id-type-preservation.json"
    );
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let observed_id = fixture["observed"]["reply_id"].clone();
    let reply_id = fixture["reply"]["id"].clone();
    let numeric_id = RpcId::Number(Number::from(42));
    let string_id = RpcId::String("req-num".to_owned());
    let null_id = RpcId::Null;
    let numeric_wire = json!(42);
    let string_wire = json!("req-num");
    let null_wire = Value::Null;

    // Act: round-trip the fixture's numeric 42 through each path.
    let fixture_request = parse_envelope(&serde_json::to_vec(&fixture["request"])?, true)?;
    let fixture_reply = ResultEnvelope::from_body(&serde_json::to_vec(&fixture["reply"])?)?;
    let fixture_reply_wire: Value = serde_json::from_slice(&fixture_reply.to_body()?)?;
    let fixture_reply_id: RpcId = serde_json::from_value(reply_id.clone())?;

    // Act: preserve number, string and null across envelope, deadline and error paths.
    assert_envelope_and_error_preserve_id(&numeric_id, &numeric_wire)?;
    assert_envelope_and_error_preserve_id(&string_id, &string_wire)?;
    assert_envelope_and_error_preserve_id(&null_id, &null_wire)?;
    assert_deadline_preserves_id(&numeric_id, &numeric_wire)?;
    assert_deadline_preserves_id(&string_id, &string_wire)?;
    assert_deadline_preserves_id(&null_id, &null_wire)?;
    assert_cancel_preserves_id(&numeric_id, &numeric_wire)?;
    assert_cancel_preserves_id(&string_id, &string_wire)?;
    assert_cancel_preserves_id(&null_id, &null_wire)?;

    // Assert: the fixture's numeric 42 stays a JSON number, not a string.
    assert_eq!(fixture["observed"]["reply_id_type"], json!("int"));
    assert_eq!(observed_id, json!(42));
    assert_eq!(reply_id, json!(42));
    assert_eq!(reply_id.as_str(), None);
    assert_eq!(reply_id.as_i64(), Some(42));
    assert_eq!(fixture_request.id, numeric_id);
    assert_eq!(fixture_reply.id, numeric_id);
    assert_eq!(fixture_reply_id, numeric_id);
    assert_eq!(fixture_reply_wire.get(WireKeys::ID), Some(&json!(42)));
    assert_eq!(
        fixture["asserts"],
        json!("a numeric request id is echoed as a JSON number, not stringified")
    );
    Ok(())
}

#[test]
fn uds29_wire_key_naming() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: read the committed artifact and golden, and decode a wire body.
    let artifact_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../artifacts/kimicu-uds-protocol.json"
    );
    let artifact: Value = serde_json::from_str(&std::fs::read_to_string(artifact_path)?)?;
    let golden_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/uds/json/wire_keys_golden.rs"
    );
    let committed = std::fs::read_to_string(golden_path)?;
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
    let envelope = ResultEnvelope::from_body(body)?;

    // Act: regenerate the golden and inspect the single mapping table.
    let generated = generate_wire_key_golden(&artifact)?;
    let wire: Value = serde_json::from_slice(&envelope.to_body()?)?;
    let wire_keys = keys(&wire)?;
    let uppercase: Vec<&str> = WireKeys::MESSAGE_FIELDS
        .iter()
        .map(|(_, _, wire)| *wire)
        .chain(WireKeys::CAPABILITY_KEYS.iter().copied())
        .chain(WireKeys::HANDSHAKE_REPLY_FIELDS.iter().copied())
        .filter(|key| key.chars().any(|character| character.is_ascii_uppercase()))
        .collect();
    let mismatched: Vec<&str> = WireKeys::MESSAGE_FIELDS
        .iter()
        .filter(|(_, source, wire)| snake_case(source) != *wire)
        .map(|(_, source, _)| *source)
        .collect();
    let session_upper = WireKeys::for_message("RuntimeHelloResponse", "sessionID");
    let session_mixed = WireKeys::for_source("sessionId");

    // Assert: the golden regenerated from the artifact matches the committed file.
    assert_eq!(committed, generated);
    assert_eq!(uppercase, Vec::<&str>::new());
    assert_eq!(mismatched, Vec::<&str>::new());
    assert_eq!(session_upper, Some(WireKeys::SESSION_ID));
    assert_eq!(session_mixed, None);
    assert_eq!(snake_case("sessionId"), WireKeys::SESSION_ID);
    assert_eq!(snake_case("sessionID"), WireKeys::SESSION_ID);
    assert_eq!(
        wire_keys,
        BTreeSet::from([
            WireKeys::ATTACHMENTS.to_owned(),
            WireKeys::ID.to_owned(),
            WireKeys::OK.to_owned(),
        ])
    );
    assert_eq!(wire.get("future_envelope_field"), None);
    assert_eq!(wire["attachments"][0].get("future_attachment_field"), None);
    assert_eq!(wire["id"], json!(1));
    Ok(())
}

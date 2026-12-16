// SPDX-License-Identifier: LicenseRef-Proprietary

//! Functional tests for the UDS result-envelope response cap.

use std::collections::BTreeSet;

use cu_core::uds::frame::MAX_BODY;
use cu_core::uds::json::{RpcId, WireKeys};
use cu_core::uds::response::{PrepareOutcome, ResultEnvelope, prepare};
use serde_json::{Number, Value, json};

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

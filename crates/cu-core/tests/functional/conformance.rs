// SPDX-License-Identifier: MIT

//! Functional tests for the committed client conformance vectors (RE12 RT170).
//!
//! Every `fixtures/conformance/*.json` vector carries one complete
//! `ANTON-CU-UDS-1` JSON message body. The test discovers each vector,
//! round-trips it through the production frame codec, JSON parser, message
//! classifier and result envelope, and asserts the set covers the `hello`,
//! `invoke`, `cancel` and reply shapes.

use std::collections::BTreeSet;
use std::io::Cursor;

use cu_core::uds::cancel::{ERROR_CANCELLED, ERROR_CODE_CANCELLED};
use cu_core::uds::dispatch::{
    ERROR_CODES, ERROR_HANDSHAKE, EnvelopeError, SOURCE_MESSAGE_TYPES, parse_envelope,
};
use cu_core::uds::frame::FrameCodec;
use cu_core::uds::is_uuid;
use cu_core::uds::json::{MessageKind, RpcId, WireKeys};
use cu_core::uds::response::ResultEnvelope;
use serde_json::Value;

const CONFORMANCE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/conformance");

const EXPECTED_SHAPES: [&str; 8] = [
    "cancel-reply",
    "cancel-request",
    "error-reply",
    "hello-reply",
    "hello-request",
    "invoke-error-reply",
    "invoke-reply",
    "invoke-request",
];

const ENVELOPE_KEYS: [&str; 9] = [
    WireKeys::ID,
    WireKeys::OK,
    WireKeys::REQUEST_ID,
    WireKeys::SESSION_ID,
    WireKeys::VALUE,
    WireKeys::ATTACHMENTS,
    WireKeys::ERROR,
    WireKeys::ERROR_CODE,
    WireKeys::META,
];

const HELLO_REQUEST_KEYS: [&str; 9] = [
    WireKeys::TYPE,
    WireKeys::ID,
    WireKeys::PROTOCOL,
    WireKeys::VERSIONS,
    "token",
    WireKeys::CLIENT_NAME,
    WireKeys::CLIENT_VERSION,
    WireKeys::OBSERVATION_CONTEXT,
    "recording_task_id",
];

const INVOKE_REQUEST_KEYS: [&str; 8] = [
    WireKeys::TYPE,
    WireKeys::ID,
    WireKeys::REQUEST_ID,
    WireKeys::SESSION_ID,
    WireKeys::METHOD,
    WireKeys::ARGUMENTS,
    WireKeys::DEADLINE_MS,
    WireKeys::APPROVAL_TOKEN,
];

const CANCEL_REQUEST_KEYS: [&str; 4] = [
    WireKeys::TYPE,
    WireKeys::ID,
    WireKeys::REQUEST_ID,
    WireKeys::SESSION_ID,
];

const CANCEL_REPLY_KEYS: [&str; 6] = [
    WireKeys::ID,
    WireKeys::OK,
    WireKeys::REQUEST_ID,
    WireKeys::SESSION_ID,
    WireKeys::ERROR_CODE,
    WireKeys::ERROR,
];

struct Vector {
    shape: String,
    message: MessageKind,
    result_envelope: bool,
    body: Value,
}

fn keys(value: &Value) -> Result<BTreeSet<String>, Box<dyn std::error::Error>> {
    let object = value
        .as_object()
        .ok_or_else(|| std::io::Error::other("the body is not a JSON object"))?;
    Ok(object.keys().cloned().collect())
}

fn only_allowed(body_keys: &BTreeSet<String>, allowed: &[&str]) -> bool {
    body_keys.iter().all(|key| allowed.contains(&key.as_str()))
}

fn rpc_id(body: &Value) -> RpcId {
    match body.get(WireKeys::ID) {
        Some(Value::Number(number)) => RpcId::Number(number.clone()),
        Some(Value::String(text)) => RpcId::String(text.clone()),
        _ => RpcId::Null,
    }
}

fn load_vectors() -> Result<Vec<Vector>, Box<dyn std::error::Error>> {
    let mut paths: Vec<_> = std::fs::read_dir(CONFORMANCE_DIR)?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("json"))
        .collect();
    paths.sort();
    if paths.is_empty() {
        return Err(std::io::Error::other(format!(
            "no conformance vectors found under {CONFORMANCE_DIR}"
        ))
        .into());
    }
    let mut vectors = Vec::with_capacity(paths.len());
    for path in paths {
        let text = std::fs::read_to_string(&path)?;
        let fixture: Value = serde_json::from_str(&text)?;
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or_else(|| std::io::Error::other("the fixture path has no stem"))?;
        let name = fixture["name"]
            .as_str()
            .ok_or_else(|| std::io::Error::other("the vector has no name"))?;
        let shape = fixture["shape"]
            .as_str()
            .ok_or_else(|| std::io::Error::other("the vector has no shape"))?
            .to_owned();
        let message_name = fixture["message"]
            .as_str()
            .ok_or_else(|| std::io::Error::other("the vector has no message"))?;
        let message = MessageKind::ALL
            .into_iter()
            .find(|kind| kind.as_str() == message_name)
            .ok_or_else(|| std::io::Error::other(format!("unknown message {message_name}")))?;
        let result_envelope = fixture["result_envelope"]
            .as_bool()
            .ok_or_else(|| std::io::Error::other("the vector has no result_envelope flag"))?;
        let body = fixture["body"].clone();
        if !body.is_object() {
            return Err(std::io::Error::other(format!("{name} has no object body")).into());
        }
        assert_eq!(fixture["kind"], "conformance-vector");
        assert_eq!(fixture["protocol"], "ANTON-CU-UDS-1");
        assert_eq!(fixture["version"], 1);
        assert_eq!(name, stem);
        assert_eq!(shape, stem);
        vectors.push(Vector {
            shape,
            message,
            result_envelope,
            body,
        });
    }
    Ok(vectors)
}

fn assert_shape(
    vector: &Vector,
    body_keys: &BTreeSet<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let body = &vector.body;
    match vector.shape.as_str() {
        "hello-request" => {
            assert!(only_allowed(body_keys, &HELLO_REQUEST_KEYS));
            assert_eq!(body[WireKeys::PROTOCOL].as_str(), Some("ANTON-CU-UDS-1"));
            assert_eq!(body[WireKeys::VERSIONS], serde_json::json!([1]));
            assert!(body[WireKeys::CLIENT_NAME].is_string());
            assert!(body[WireKeys::CLIENT_VERSION].is_string());
            assert!(
                body["token"]
                    .as_str()
                    .is_some_and(|token| !token.is_empty())
            );
        }
        "hello-reply" => {
            let mut allowed = WireKeys::HANDSHAKE_REPLY_FIELDS.to_vec();
            allowed.extend([WireKeys::ID, WireKeys::OK]);
            assert!(only_allowed(body_keys, &allowed));
            assert_eq!(body[WireKeys::OK].as_bool(), Some(true));
            assert_eq!(body[WireKeys::PROTOCOL].as_str(), Some("ANTON-CU-UDS-1"));
            assert_eq!(body[WireKeys::VERSION], serde_json::json!(1));
            assert!(
                body[WireKeys::RUNTIME_VERSION]
                    .as_str()
                    .is_some_and(|version| !version.is_empty())
            );
            assert!(body[WireKeys::SESSION_ID].as_str().is_some_and(is_uuid));
            assert!(
                body[WireKeys::OBSERVATION_CONTEXT]
                    .as_str()
                    .is_some_and(is_uuid)
            );
            assert!(
                body[WireKeys::METHODS]
                    .as_array()
                    .is_some_and(|methods| !methods.is_empty())
            );
            let capabilities = body[WireKeys::CAPABILITIES]
                .as_object()
                .ok_or_else(|| std::io::Error::other("capabilities is not an object"))?;
            let capability_keys: BTreeSet<&str> = capabilities.keys().map(String::as_str).collect();
            let expected: BTreeSet<&str> = WireKeys::CAPABILITY_KEYS.iter().copied().collect();
            assert_eq!(capability_keys, expected);
            assert!(capabilities.values().all(Value::is_boolean));
            if let Some(identity) = body.get(WireKeys::SERVICE_IDENTITY) {
                let identity = identity
                    .as_str()
                    .ok_or_else(|| std::io::Error::other("service_identity is not a string"))?;
                assert_eq!(identity.len(), 64);
                assert!(
                    identity
                        .chars()
                        .all(|character| character.is_ascii_hexdigit()
                            && !character.is_ascii_uppercase())
                );
            }
        }
        "invoke-request" => {
            assert!(only_allowed(body_keys, &INVOKE_REQUEST_KEYS));
            assert!(
                body[WireKeys::REQUEST_ID]
                    .as_str()
                    .is_some_and(|request_id| !request_id.is_empty())
            );
            assert!(body[WireKeys::SESSION_ID].as_str().is_some_and(is_uuid));
            assert!(
                body[WireKeys::METHOD]
                    .as_str()
                    .is_some_and(|method| !method.is_empty())
            );
            assert!(body[WireKeys::ARGUMENTS].is_object());
            assert!(
                body[WireKeys::DEADLINE_MS]
                    .as_i64()
                    .is_some_and(|deadline| deadline > 0)
            );
            if let Some(token) = body.get(WireKeys::APPROVAL_TOKEN) {
                assert!(token.as_str().is_some_and(|value| !value.is_empty()));
            }
        }
        "invoke-reply" => {
            assert!(only_allowed(body_keys, &ENVELOPE_KEYS));
            assert!(vector.result_envelope);
            assert_eq!(body[WireKeys::OK].as_bool(), Some(true));
            assert_eq!(body.get(WireKeys::ID), Some(&serde_json::json!(42)));
            assert!(
                body[WireKeys::REQUEST_ID]
                    .as_str()
                    .is_some_and(|request_id| !request_id.is_empty())
            );
            assert!(body[WireKeys::SESSION_ID].as_str().is_some_and(is_uuid));
            assert!(body.get(WireKeys::VALUE).is_some());
            assert!(body[WireKeys::ATTACHMENTS].is_array());
        }
        "invoke-error-reply" => {
            assert!(only_allowed(body_keys, &ENVELOPE_KEYS));
            assert!(vector.result_envelope);
            assert_eq!(body[WireKeys::OK].as_bool(), Some(false));
            assert_eq!(body.get(WireKeys::ID), Some(&serde_json::json!(42)));
            assert!(
                body[WireKeys::ERROR_CODE]
                    .as_str()
                    .is_some_and(|code| !code.is_empty())
            );
            assert!(
                body[WireKeys::ERROR]
                    .as_str()
                    .is_some_and(|error| !error.is_empty())
            );
        }
        "cancel-request" => {
            assert!(only_allowed(body_keys, &CANCEL_REQUEST_KEYS));
            assert!(
                body[WireKeys::REQUEST_ID]
                    .as_str()
                    .is_some_and(|request_id| !request_id.is_empty())
            );
            assert!(body[WireKeys::SESSION_ID].as_str().is_some_and(is_uuid));
        }
        "cancel-reply" => {
            assert!(only_allowed(body_keys, &CANCEL_REPLY_KEYS));
            assert_eq!(body[WireKeys::OK].as_bool(), Some(false));
            assert_eq!(
                body[WireKeys::ERROR_CODE].as_str(),
                Some(ERROR_CODE_CANCELLED)
            );
            assert_eq!(body[WireKeys::ERROR].as_str(), Some(ERROR_CANCELLED));
            assert!(body[WireKeys::REQUEST_ID].is_string());
            assert!(body[WireKeys::SESSION_ID].is_string());
        }
        "error-reply" => {
            assert!(only_allowed(body_keys, &ENVELOPE_KEYS));
            assert_eq!(body[WireKeys::OK].as_bool(), Some(false));
            assert_eq!(body[WireKeys::ERROR_CODE].as_str(), Some("unauthorized"));
            assert_eq!(body[WireKeys::ERROR].as_str(), Some(ERROR_HANDSHAKE));
            assert!(ERROR_CODES.contains(&"unauthorized"));
        }
        other => {
            return Err(std::io::Error::other(format!("unknown vector shape {other}")).into());
        }
    }
    Ok(())
}

fn check_vector(vector: &Vector) -> Result<(), Box<dyn std::error::Error>> {
    let body_bytes = serde_json::to_vec(&vector.body)?;
    let body_keys = keys(&vector.body)?;

    // Frame round trip through both the buffer decoder and the reader codec.
    let frame = FrameCodec::encode(&body_bytes)?;
    let decoded = FrameCodec::decode(&frame)?;
    let read = FrameCodec::read_frame(&mut Cursor::new(&frame))?;

    // JSON round trip: re-serialising the parsed body re-parses identically.
    let reparsed: Value = serde_json::from_slice(&body_bytes)?;
    let reserialized = serde_json::to_vec(&reparsed)?;
    let reparsed_again: Value = serde_json::from_slice(&reserialized)?;

    assert_eq!(decoded.body, body_bytes.as_slice());
    assert!(decoded.rest.is_empty());
    assert_eq!(read, body_bytes);
    assert_eq!(reparsed, vector.body);
    assert_eq!(reparsed_again, vector.body);

    let is_request = vector.shape.ends_with("-request");
    let is_reply = vector.shape.ends_with("-reply");
    assert!(is_request ^ is_reply, "every shape is a request or a reply");

    let expected_id = rpc_id(&vector.body);
    if is_request {
        assert_eq!(MessageKind::from_body(&vector.body)?, vector.message);
        assert!(SOURCE_MESSAGE_TYPES.contains(&vector.message.as_str()));
        let parsed = parse_envelope(&body_bytes, true)?;
        assert_eq!(parsed.kind, vector.message.as_str());
        assert_eq!(parsed.id, expected_id);
        if vector.message == MessageKind::Hello {
            let parsed = parse_envelope(&body_bytes, false)?;
            assert_eq!(parsed.kind, "hello");
        } else {
            let refused = parse_envelope(&body_bytes, false)
                .err()
                .ok_or_else(|| std::io::Error::other("a pre-auth request must be refused"))?;
            let EnvelopeError::Unauthorized { id, .. } = refused else {
                return Err(std::io::Error::other("expected an unauthorized refusal").into());
            };
            assert_eq!(id, expected_id);
        }
    }
    if is_reply {
        let envelope = ResultEnvelope::from_body(&body_bytes)?;
        let expected_ok = vector.body[WireKeys::OK].as_bool().unwrap_or(true);
        assert_eq!(envelope.ok, expected_ok);
        assert_eq!(envelope.id, expected_id);
        let encoded = envelope.to_body()?;
        let reparsed_envelope = ResultEnvelope::from_body(&encoded)?;
        assert_eq!(reparsed_envelope, envelope);
        if vector.result_envelope {
            let canonical: Value = serde_json::from_slice(&encoded)?;
            assert_eq!(canonical, vector.body);
        }
    }

    assert_shape(vector, &body_keys)?;
    Ok(())
}

#[test]
fn conformance_vectors_round_trip() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let vectors = load_vectors()?;
    let mut shapes = BTreeSet::new();
    let mut messages = BTreeSet::new();
    let mut directions = BTreeSet::new();

    // Act
    for vector in &vectors {
        check_vector(vector)?;
        shapes.insert(vector.shape.clone());
        messages.insert(vector.message.as_str());
        directions.insert(vector.shape.ends_with("-request"));
    }

    // Assert
    let expected: BTreeSet<String> = EXPECTED_SHAPES
        .iter()
        .map(|shape| (*shape).to_owned())
        .collect();
    assert_eq!(shapes, expected);
    assert_eq!(messages, BTreeSet::from(["cancel", "hello", "invoke"]));
    assert_eq!(directions, BTreeSet::from([false, true]));
    Ok(())
}

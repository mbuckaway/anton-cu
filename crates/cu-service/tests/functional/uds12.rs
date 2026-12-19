// SPDX-License-Identifier: LicenseRef-Proprietary

//! `uds12`: the hello reply, the release methods and the negotiated capabilities.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::support::{Service, artifact, hello_request, merged, read_value, send_value};

const OBSERVATION_TEXT: &str = "8421F7FB-16EA-4E68-81F9-ED13EFBE45A1";

/// The capability that the artifact records as a policy string.
const APPROVAL_KEY: &str = "requires_approval_token";

/// Read the 0.7.10 hello capture.
fn capture() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/kimicu-0.7.10/uds/hello-0.7.10.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

/// The artifact's `debug_tap` position in `methodsInEnumOrder` (DEC-1).
const DEBUG_TAP_ENUM_INDEX: usize = 17;

/// The artifact's `methodsInEnumOrder` length.
const ARTIFACT_METHOD_COUNT: usize = 21;

/// Return the artifact method names for the active `debug-tap` feature state.
fn expected_methods(artifact: &Value) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    let methods = artifact["methodsInEnumOrder"]
        .as_array()
        .ok_or_else(|| io::Error::other("methodsInEnumOrder"))?;
    if methods.len() != ARTIFACT_METHOD_COUNT {
        return Err(io::Error::other(format!(
            "methodsInEnumOrder has {} names, expected {ARTIFACT_METHOD_COUNT}",
            methods.len()
        ))
        .into());
    }
    if methods.get(DEBUG_TAP_ENUM_INDEX).and_then(Value::as_str) != Some("debug_tap") {
        return Err(io::Error::other("methodsInEnumOrder index 17 is not debug_tap").into());
    }
    if cfg!(feature = "debug-tap") {
        return Ok(methods.clone());
    }
    let mut release = methods.clone();
    release.remove(DEBUG_TAP_ENUM_INDEX);
    Ok(release)
}

/// Build the expected capability map from the artifact.
///
/// The artifact records `requires_approval_token` as a policy string; the
/// target's default policy supplies `true` (D-25/RD-25). The source capture
/// recorded `false`.
fn expected_capabilities(
    wire: &Map<String, Value>,
    requires_approval_token: bool,
) -> Result<Map<String, Value>, Box<dyn std::error::Error>> {
    let mut expected = Map::new();
    for (key, value) in wire {
        if key.as_str() == APPROVAL_KEY {
            continue;
        }
        let boolean = value
            .as_bool()
            .ok_or_else(|| io::Error::other(format!("wireCapabilities.{key} is not a boolean")))?;
        expected.insert(key.clone(), Value::Bool(boolean));
    }
    expected.insert(
        APPROVAL_KEY.to_owned(),
        Value::Bool(requires_approval_token),
    );
    Ok(expected)
}

#[test]
fn uds12_hello_reply_and_capabilities() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let service = Service::start()?;
    let token = service.token()?;
    let artifact = artifact()?;
    let capture = capture()?;
    let wire = artifact["wireCapabilities"]
        .as_object()
        .ok_or_else(|| io::Error::other("wireCapabilities"))?;
    let observed = capture["reply"]["capabilities"]
        .as_object()
        .ok_or_else(|| io::Error::other("reply.capabilities"))?;
    let wire_keys: BTreeSet<&str> = wire.keys().map(String::as_str).collect();
    let observed_keys: BTreeSet<&str> = observed.keys().map(String::as_str).collect();
    let expected = expected_capabilities(wire, true)?;
    let expected_identity =
        cu_core::uds::handshake::file_sha256(Path::new(env!("CARGO_BIN_EXE_anton-cu")))
            .ok_or_else(|| io::Error::other("cannot hash the service binary"))?;
    let mut stream = service.connect()?;
    let request = merged(
        hello_request("hello-uds12", &token),
        json!({"observation_context": OBSERVATION_TEXT}),
    );

    // Act
    send_value(&mut stream, &request)?;
    let reply = read_value(&mut stream)?;

    // Assert
    assert_eq!(wire.len(), 14);
    assert_eq!(observed_keys, wire_keys);
    assert_eq!(observed[APPROVAL_KEY], json!(false));
    assert_eq!(
        reply["capabilities"]["requires_approval_token"],
        json!(true)
    );
    assert_eq!(reply["capabilities"]["moves_real_pointer"], json!(false));
    assert_eq!(
        reply["capabilities"]["supports_audio_recording"],
        json!(false)
    );
    assert_eq!(reply["capabilities"]["supports_app_policy"], json!(false));
    assert_eq!(reply["id"], json!("hello-uds12"));
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply["protocol"], json!("ANTON-CU-UDS-1"));
    assert_eq!(reply["version"], json!(1));
    assert_eq!(reply["runtime_version"], json!(env!("CARGO_PKG_VERSION")));
    assert_eq!(reply["observation_context"], json!(OBSERVATION_TEXT));
    let session_id = reply["session_id"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("hello has no session_id"))?;
    assert_eq!(session_id.len(), 36);
    assert!(cu_core::uds::is_uuid(session_id), "session_id is a UUID");
    let expected_methods = expected_methods(&artifact)?;
    assert_eq!(
        reply["methods"].as_array().map(Vec::len),
        Some(expected_methods.len())
    );
    assert_eq!(reply["methods"], Value::Array(expected_methods));
    let identity = reply["service_identity"]
        .as_str()
        .ok_or_else(|| io::Error::other("hello has no service_identity"))?;
    assert_eq!(identity.len(), 64);
    assert!(identity.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_eq!(identity, expected_identity);
    assert_eq!(reply["capabilities"], Value::Object(expected));
    Ok(())
}

#[test]
fn test_uds12_hello_mints_observation_context_when_absent() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let service = Service::start()?;
    let token = service.token()?;
    let mut stream = service.connect()?;

    // Act
    send_value(&mut stream, &hello_request("hello-minted", &token))?;
    let reply = read_value(&mut stream)?;

    // Assert
    let context = reply["observation_context"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("hello has no observation_context"))?;
    assert_eq!(context.len(), 36);
    assert!(cu_core::uds::is_uuid(context), "the context is a UUID");
    let session_id = reply["session_id"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("hello has no session_id"))?;
    assert_ne!(session_id, context, "the session id and context differ");
    Ok(())
}

#[test]
fn test_uds12_hello_echoes_a_numeric_id() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let service = Service::start()?;
    let token = service.token()?;
    let mut stream = service.connect()?;
    let request = merged(hello_request("ignored", &token), json!({"id": 12}));
    let numeric: Value = serde_json::from_str("12")?;

    // Act
    send_value(&mut stream, &request)?;
    let reply: Value = read_value(&mut stream)?;

    // Assert
    assert_eq!(reply["id"], numeric);
    assert_eq!(reply["ok"], json!(true));
    Ok(())
}

#[test]
fn test_uds12_hello_accepts_a_blank_client_name() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let service = Service::start()?;
    let token = service.token()?;
    let mut stream = service.connect()?;
    let request = merged(
        hello_request("hello-blank-client", &token),
        json!({"client_name": " \t\n "}),
    );

    // Act
    send_value(&mut stream, &request)?;
    let reply = read_value(&mut stream)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply.get("client_name"), None);
    Ok(())
}

#[test]
fn test_uds12_hello_accepts_a_trimmed_client_name() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let service = Service::start()?;
    let token = service.token()?;
    let mut stream = service.connect()?;
    let request = merged(
        hello_request("hello-trimmed-client", &token),
        json!({"client_name": "  anton-cli \n"}),
    );

    // Act
    send_value(&mut stream, &request)?;
    let reply = read_value(&mut stream)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply.get("client_name"), None);
    Ok(())
}

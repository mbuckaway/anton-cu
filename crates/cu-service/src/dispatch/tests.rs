// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the handshake, the invoke admission and `list_apps`.

use std::collections::{BTreeSet, VecDeque};
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use cu_core::clock::{Clock, MockClock};
use cu_core::platform::{
    AppEntry, AppId, AppLabel, MockProcessAndWindows, PlatformError, PlatformWindow,
    ProcessAndWindows, SupplementalWindow,
};
use cu_core::test_platform::TestPlatform;
use cu_core::tools::registry::methods;
use cu_core::uds::approval::{ApprovalPolicy, ApprovalSecret};
use cu_core::uds::menu::{ERROR_FINISH_CELL, ERROR_OWNER_UNAVAILABLE, SharedMenuOwners};
use cu_macos::codesign::PeerTier;
use serde_json::{Map, Value, json};

use super::{METHODS, Outcome, PROTOCOL, Session, capabilities, handle_with_state};
use crate::handlers::{EngineState, HandlerPlatform};
use crate::server::ServerInfo;
use cu_service::recording::RecordingCoordinator;

const TOKEN_TEXT: &str = "01234567-89ab-cdef-0123-456789abcdef";
const APPROVAL_TEXT: &str = "fedcba98-7654-3210-fedc-ba9876543210";
const OBSERVATION_TEXT: &str = "8421F7FB-16EA-4E68-81F9-ED13EFBE45A1";
const SERVICE_IDENTITY_TEXT: &str =
    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn handle(session: &mut Session, body: &[u8], apps: &impl HandlerPlatform) -> Outcome {
    let mut state = EngineState::default();
    handle_with_state(session, body, apps, &mut state)
}

fn token() -> [u8; 36] {
    TOKEN_TEXT.as_bytes().try_into().unwrap_or([0_u8; 36])
}

fn approval_secret() -> ApprovalSecret {
    ApprovalSecret::from_bytes(*b"fedcba98-7654-3210-fedc-ba9876543210")
}

fn session() -> Session {
    Session::new(&token(), &ServerInfo::default()).with_approval_secret(approval_secret())
}

fn server_info_with_identity(identity: Option<&str>) -> ServerInfo {
    ServerInfo {
        runtime_version: "test-runtime",
        service_identity: identity.map(str::to_owned),
    }
}

/// The capability that the artifact records as a policy string.
const APPROVAL_KEY: &str = "requires_approval_token";

fn artifact() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../artifacts/kimicu-uds-protocol.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn capture() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/kimicu-0.7.10/uds/hello-0.7.10.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn artifact_methods(artifact: &Value) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    let items = artifact["methodsInEnumOrder"]
        .as_array()
        .ok_or_else(|| io::Error::other("methodsInEnumOrder"))?;
    Ok(items.clone())
}

fn release_methods(artifact: &Value) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    Ok(artifact_methods(artifact)?
        .into_iter()
        .filter(|name| name.as_str() != Some("debug_tap"))
        .collect())
}

fn method_values(names: &[&str]) -> Vec<Value> {
    names.iter().map(|name| json!(name)).collect()
}

/// Build the expected capability map from the artifact and the capture.
///
/// The artifact records `requires_approval_token` as a policy string, so the
/// capture supplies that one boolean.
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

fn parse(outcome: &Outcome) -> Result<Value, Box<dyn std::error::Error>> {
    let body = outcome
        .reply
        .as_ref()
        .ok_or_else(|| io::Error::other("the outcome has no reply"))?;
    Ok(serde_json::from_slice(body)?)
}

fn merged(base: Value, extra: Value) -> Value {
    let mut base = base;
    let patch = extra.as_object().cloned().unwrap_or_default();
    if let Some(object) = base.as_object_mut() {
        object.extend(patch);
    }
    base
}

fn hello_value(extra: Value) -> Value {
    merged(
        json!({
            "type": "hello",
            "id": "hello-1",
            "protocol": PROTOCOL,
            "versions": [1],
            "token": TOKEN_TEXT,
        }),
        extra,
    )
}

fn hello_body(extra: Value) -> Vec<u8> {
    serde_json::to_vec(&hello_value(extra)).unwrap_or_default()
}

fn without(value: Value, key: &str) -> Value {
    let mut value = value;
    if let Some(object) = value.as_object_mut() {
        object.remove(key);
    }
    value
}

fn body_of(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).unwrap_or_default()
}

fn authenticate(mut session: Session) -> Result<Session, Box<dyn std::error::Error>> {
    let outcome = handle(
        &mut session,
        &hello_body(json!({})),
        &MockProcessAndWindows::new(),
    );
    let reply = parse(&outcome)?;
    assert_eq!(reply["ok"], json!(true));
    Ok(session)
}

fn authenticated() -> Result<Session, Box<dyn std::error::Error>> {
    authenticate(session())
}

fn invoke_value(session: &Session, extra: Value) -> Value {
    merged(
        json!({
            "type": "invoke",
            "id": 7,
            "request_id": "req-1",
            "session_id": session.session_id(),
            "method": "list_apps",
            "approval_token": APPROVAL_TEXT,
            "arguments": {},
            "deadline_ms": 1000,
        }),
        extra,
    )
}

fn entry() -> AppEntry {
    AppEntry::new("Ada", "com.example.ada", 42)
}

fn list_apps_reply(
    session: &mut Session,
    extra: Value,
    apps: &MockProcessAndWindows,
) -> Result<Value, Box<dyn std::error::Error>> {
    let body = body_of(&invoke_value(session, extra));
    let outcome = handle(session, &body, apps);
    parse(&outcome)
}

fn hello_failure(extra: Value) -> Result<(Value, bool), Box<dyn std::error::Error>> {
    let mut session = session();
    let outcome = handle(
        &mut session,
        &hello_body(extra),
        &MockProcessAndWindows::new(),
    );
    Ok((parse(&outcome)?, outcome.close))
}

#[test]
fn test_dispatch_release_methods_omit_debug_tap_in_enum_order()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let artifact = artifact()?;
    let expected = release_methods(&artifact)?;

    // Act
    let actual = method_values(methods(false));

    // Assert
    assert_eq!(methods(false).len(), 20);
    assert_eq!(Value::Array(actual), Value::Array(expected));
    Ok(())
}

#[test]
fn test_dispatch_debug_tap_methods_include_the_21_names_in_enum_order()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let artifact = artifact()?;
    let expected = artifact_methods(&artifact)?;

    // Act
    let actual = method_values(methods(true));

    // Assert
    assert_eq!(methods(true).len(), 21);
    assert_eq!(Value::Array(actual), Value::Array(expected));
    Ok(())
}

#[test]
fn test_dispatch_active_methods_follow_the_availability_predicate()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();

    // Act
    let outcome = handle(
        &mut session,
        &hello_body(json!({})),
        &MockProcessAndWindows::new(),
    );
    let reply = parse(&outcome)?;
    let active = METHODS;

    // Assert
    if cfg!(feature = "debug-tap") {
        assert_eq!(active.len(), 21);
        assert!(active.contains(&"debug_tap"));
        assert_eq!(active, methods(true));
        assert!(
            reply["methods"]
                .as_array()
                .is_some_and(|names| names.contains(&json!("debug_tap"))),
            "the hello reply advertises debug_tap when the feature is on"
        );
    } else {
        assert_eq!(active.len(), 20);
        assert!(!active.contains(&"debug_tap"));
        assert_eq!(active, methods(false));
        assert!(
            reply["methods"]
                .as_array()
                .is_some_and(|names| !names.contains(&json!("debug_tap"))),
            "the hello reply omits debug_tap by default"
        );
    }
    Ok(())
}

#[test]
fn test_dispatch_default_methods_omit_debug_tap() {
    // Act
    let active = METHODS;

    // Assert
    if cfg!(feature = "debug-tap") {
        assert_eq!(active.len(), 21);
        assert_eq!(active, methods(true));
        assert!(active.contains(&"debug_tap"));
    } else {
        assert_eq!(active.len(), 20);
        assert_eq!(active, methods(false));
        assert!(!active.contains(&"debug_tap"));
    }
}

#[test]
fn test_dispatch_capabilities_match_artifact_keys_and_values()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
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

    // Act
    let value = serde_json::to_value(capabilities(true))?;

    // Assert
    assert_eq!(observed_keys, wire_keys);
    assert_eq!(observed[APPROVAL_KEY], json!(false));
    assert_eq!(value, Value::Object(expected));
    Ok(())
}

#[test]
fn test_dispatch_capabilities_requires_approval_token_follows_policy() {
    // Act
    let enabled = capabilities(true);
    let disabled = capabilities(false);

    // Assert
    assert!(enabled.requires_approval_token);
    assert!(!disabled.requires_approval_token);
}

#[test]
fn test_dispatch_capabilities_fix_the_three_always_false_keys() {
    // Act
    let enabled = capabilities(true);
    let disabled = capabilities(false);

    // Assert
    assert!(!enabled.moves_real_pointer);
    assert!(!enabled.supports_audio_recording);
    assert!(!enabled.supports_app_policy);
    assert!(!disabled.moves_real_pointer);
    assert!(!disabled.supports_audio_recording);
    assert!(!disabled.supports_app_policy);
}

#[test]
fn test_dispatch_hello_reply_requires_approval_token_defaults_true()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();

    // Act
    let outcome = handle(
        &mut session,
        &hello_body(json!({})),
        &MockProcessAndWindows::new(),
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(
        reply["capabilities"]["requires_approval_token"],
        json!(true)
    );
    Ok(())
}

#[test]
fn test_dispatch_hello_reply_requires_approval_token_follows_disabled_policy()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session().with_approval_policy(ApprovalPolicy::new(false));

    // Act
    let outcome = handle(
        &mut session,
        &hello_body(json!({})),
        &MockProcessAndWindows::new(),
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(
        reply["capabilities"]["requires_approval_token"],
        json!(false)
    );
    Ok(())
}

#[test]
fn test_dispatch_hello_reply_never_contains_the_approval_secret()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();

    // Act
    let outcome = handle(
        &mut session,
        &hello_body(json!({})),
        &MockProcessAndWindows::new(),
    );
    let body = outcome
        .reply
        .ok_or_else(|| io::Error::other("hello has no reply"))?;
    let text = String::from_utf8(body)?;

    // Assert
    assert!(!text.contains(APPROVAL_TEXT));
    assert!(text.contains("\"requires_approval_token\":true"));
    Ok(())
}

#[test]
fn test_dispatch_session_debug_redacts_the_approval_secret() {
    // Act
    let text = format!("{:?}", session());

    // Assert
    assert!(text.contains("<redacted>"));
    assert!(!text.contains(APPROVAL_TEXT));
}

#[test]
fn test_dispatch_hello_reply_shape() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let artifact = artifact()?;
    let wire = artifact["wireCapabilities"]
        .as_object()
        .ok_or_else(|| io::Error::other("wireCapabilities"))?;
    let mut session = session();

    // Act
    let outcome = handle(
        &mut session,
        &hello_body(json!({})),
        &MockProcessAndWindows::new(),
    );
    let reply = parse(&outcome)?;

    // Assert
    assert!(
        !outcome.close,
        "a successful hello keeps the connection open"
    );
    assert_eq!(reply["id"], json!("hello-1"));
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply["protocol"], json!(PROTOCOL));
    assert_eq!(reply["version"], json!(1));
    assert_eq!(reply["runtime_version"], json!(env!("CARGO_PKG_VERSION")));
    assert_eq!(reply["session_id"].as_str().map(str::len), Some(36));
    assert_eq!(
        reply["observation_context"].as_str().map(str::len),
        Some(36)
    );
    let expected_methods = if cfg!(feature = "debug-tap") {
        artifact_methods(&artifact)?
    } else {
        release_methods(&artifact)?
    };
    assert_eq!(reply["methods"], Value::Array(expected_methods));
    assert_eq!(
        reply["methods"].as_array().map(Vec::len),
        Some(if cfg!(feature = "debug-tap") { 21 } else { 20 })
    );
    assert_eq!(
        reply["capabilities"].as_object().map(Map::len),
        Some(wire.len())
    );
    assert!(session.is_authenticated(), "the gate admits the session");
    Ok(())
}

#[test]
fn test_dispatch_hello_reply_includes_injected_service_identity()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let info = server_info_with_identity(Some(SERVICE_IDENTITY_TEXT));
    let mut session = Session::new(&token(), &info);

    // Act
    let outcome = handle(
        &mut session,
        &hello_body(json!({})),
        &MockProcessAndWindows::new(),
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["service_identity"], json!(SERVICE_IDENTITY_TEXT));
    assert_eq!(reply["runtime_version"], json!("test-runtime"));
    Ok(())
}

#[test]
fn test_dispatch_hello_reply_omits_absent_service_identity()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let info = server_info_with_identity(None);
    let mut session = Session::new(&token(), &info);

    // Act
    let outcome = handle(
        &mut session,
        &hello_body(json!({})),
        &MockProcessAndWindows::new(),
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply.get("service_identity"), None);
    assert_eq!(reply["ok"], json!(true));
    Ok(())
}

#[test]
fn test_dispatch_hello_reply_service_identity_is_the_server_binary_digest()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let info = ServerInfo::default();
    let expected = info
        .service_identity
        .clone()
        .ok_or_else(|| io::Error::other("no service identity"))?;
    let mut session = Session::new(&token(), &info);

    // Act
    let outcome = handle(
        &mut session,
        &hello_body(json!({})),
        &MockProcessAndWindows::new(),
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(expected.len(), 64);
    assert!(expected.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_eq!(reply["service_identity"], json!(expected));
    Ok(())
}

#[test]
fn test_session_new_client_name_is_unknown() {
    // Act
    let session = session();

    // Assert
    assert_eq!(session.client_name.as_str(), "unknown");
}

#[test]
fn test_dispatch_hello_absent_client_name_normalizes_to_unknown()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();

    // Act
    let outcome = handle(
        &mut session,
        &hello_body(json!({})),
        &MockProcessAndWindows::new(),
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(session.client_name.as_str(), "unknown");
    assert_eq!(reply["ok"], json!(true));
    Ok(())
}

#[test]
fn test_dispatch_hello_blank_client_name_normalizes_to_unknown()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();
    let body = hello_body(json!({"client_name": " \t\n "}));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(session.client_name.as_str(), "unknown");
    assert_eq!(reply["ok"], json!(true));
    Ok(())
}

#[test]
fn test_dispatch_hello_trims_client_name() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();
    let body = hello_body(json!({"client_name": "  Anton Client \n"}));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(session.client_name.as_str(), "Anton Client");
    assert_eq!(reply["ok"], json!(true));
    Ok(())
}

#[test]
fn test_dispatch_hello_non_string_client_name_normalizes_to_unknown()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();
    let body = hello_body(json!({"client_name": 7}));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(session.client_name.as_str(), "unknown");
    assert_eq!(reply["ok"], json!(true));
    Ok(())
}

#[test]
fn test_dispatch_hello_does_not_echo_client_name() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();
    let body = hello_body(json!({"client_name": "Ada"}));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply.get("client_name"), None);
    Ok(())
}

#[test]
fn test_dispatch_hello_without_id_returns_null_id() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let body = body_of(&without(hello_value(json!({})), "id"));
    let mut session = session();

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["id"], Value::Null);
    assert_eq!(reply["ok"], json!(true));
    Ok(())
}

#[test]
fn test_dispatch_hello_echoes_supplied_observation_context()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();
    let body = hello_body(json!({"observation_context": OBSERVATION_TEXT}));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["observation_context"], json!(OBSERVATION_TEXT));
    assert_eq!(session.observation_context(), OBSERVATION_TEXT);
    Ok(())
}

#[test]
fn test_dispatch_hello_accepts_a_supplied_recording_task_id()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let body = hello_body(json!({"recording_task_id": OBSERVATION_TEXT}));
    let mut session = session();

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert!(session.is_authenticated(), "the session is authenticated");
    assert_eq!(session.actions.task_id(), Some(OBSERVATION_TEXT));
    assert_eq!(session.core.recording_task_id(), Some(OBSERVATION_TEXT));
    Ok(())
}

#[test]
fn test_dispatch_hello_wrong_protocol_returns_the_oracle_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    // Act
    let (reply, closed) = hello_failure(json!({"protocol": "KimiCU-UDS-1"}))?;

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(
        reply["error"],
        json!("invalid runtime protocol, version, or token")
    );
    assert!(closed, "a failed gate closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_hello_missing_protocol_returns_the_oracle_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();
    let body = body_of(&without(hello_value(json!({})), "protocol"));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(
        reply["error"],
        json!("invalid runtime protocol, version, or token")
    );
    assert!(outcome.close, "a failed gate closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_hello_wrong_version_returns_the_oracle_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    // Act
    let (reply, closed) = hello_failure(json!({"versions": [2]}))?;

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(
        reply["error"],
        json!("invalid runtime protocol, version, or token")
    );
    assert!(closed, "a failed gate closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_hello_empty_versions_returns_the_oracle_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    // Act
    let (reply, closed) = hello_failure(json!({"versions": []}))?;

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(
        reply["error"],
        json!("invalid runtime protocol, version, or token")
    );
    assert!(closed, "a failed gate closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_hello_versions_not_an_array_returns_the_oracle_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    // Act
    let (reply, closed) = hello_failure(json!({"versions": 1}))?;

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(
        reply["error"],
        json!("invalid runtime protocol, version, or token")
    );
    assert!(closed, "a failed gate closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_hello_wrong_token_returns_the_oracle_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    // Act
    let (reply, closed) = hello_failure(json!({"token": "not-the-token"}))?;

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(
        reply["error"],
        json!("invalid runtime protocol, version, or token")
    );
    assert!(closed, "a failed gate closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_hello_missing_versions_returns_the_oracle_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();
    let body = body_of(&without(hello_value(json!({})), "versions"));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(
        reply["error"],
        json!("invalid runtime protocol, version, or token")
    );
    assert!(outcome.close, "a failed gate closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_hello_version_list_containing_one_admits_the_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();

    // Act
    let outcome = handle(
        &mut session,
        &hello_body(json!({"versions": [2, 3, 1]})),
        &MockProcessAndWindows::new(),
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert!(
        session.is_authenticated(),
        "the version gate admits the session"
    );
    Ok(())
}

#[test]
fn test_dispatch_hello_missing_token_returns_the_oracle_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();
    let body = body_of(&without(hello_value(json!({})), "token"));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(
        reply["error"],
        json!("invalid runtime protocol, version, or token")
    );
    assert!(outcome.close, "a failed gate closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_hello_two_invalid_fields_returns_the_first_gates_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    // Act
    let (reply, closed) = hello_failure(json!({
        "protocol": "KimiCU-UDS-1",
        "observation_context": "not-a-uuid",
    }))?;

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(
        reply["error"],
        json!("invalid runtime protocol, version, or token")
    );
    assert!(closed, "the first gate closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_hello_bad_observation_context_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Act
    let (reply, closed) = hello_failure(json!({"observation_context": "not-a-uuid"}))?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("observation_context must be a UUID"));
    assert!(closed, "a failed gate closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_hello_numeric_observation_context_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Act
    let (reply, closed) = hello_failure(json!({"observation_context": 7}))?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("observation_context must be a UUID"));
    assert!(closed, "a failed gate closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_hello_bad_recording_task_id_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Act
    let (reply, closed) = hello_failure(json!({"recording_task_id": "not-a-uuid"}))?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("recording_task_id must be a UUID"));
    assert!(closed, "a failed gate closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_hello_twice_returns_invalid_request_and_closes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;

    // Act
    let outcome = handle(
        &mut session,
        &hello_body(json!({})),
        &MockProcessAndWindows::new(),
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("hello is accepted only once"));
    assert!(outcome.close, "a second hello closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_malformed_body_closes_without_reply() {
    // Arrange
    let mut session = session();

    // Act
    let outcome = handle(&mut session, b"not json", &MockProcessAndWindows::new());

    // Assert
    assert_eq!(outcome.reply, None);
    assert!(outcome.close);
}

#[test]
fn test_dispatch_non_object_body_closes_without_reply() {
    // Arrange
    let mut session = session();

    // Act
    let outcome = handle(&mut session, b"[]", &MockProcessAndWindows::new());

    // Assert
    assert_eq!(outcome.reply, None);
    assert!(outcome.close);
}

#[test]
fn test_dispatch_missing_type_closes_without_reply() {
    // Arrange
    let mut session = session();

    // Act
    let outcome = handle(&mut session, br#"{"id":1}"#, &MockProcessAndWindows::new());

    // Assert
    assert_eq!(outcome.reply, None);
    assert!(outcome.close);
}

#[test]
fn test_dispatch_unknown_type_returns_invalid_request_and_closes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();

    // Act
    let outcome = handle(
        &mut session,
        br#"{"type":"bogus","id":3}"#,
        &MockProcessAndWindows::new(),
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["id"], json!(3));
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(
        reply["error"],
        json!("hello, matching session_id, and supported method required")
    );
    assert!(outcome.close, "an unknown type closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_pre_auth_invoke_returns_unauthorized_and_closes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();
    let body = body_of(&invoke_value(&session, json!({})));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(reply["error"], json!("hello required"));
    assert!(outcome.close, "a pre-auth non-hello closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_post_auth_cancel_returns_request_not_found()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;

    // Act
    let outcome = handle(
        &mut session,
        br#"{"type":"cancel","id":1}"#,
        &MockProcessAndWindows::new(),
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("request_not_found"));
    assert_eq!(reply["error"], json!("request is not in flight"));
    assert_eq!(outcome.diagnostics, Vec::<String>::new());
    assert!(!outcome.close, "a cancel miss keeps the session");
    Ok(())
}

#[test]
fn test_dispatch_invoke_empty_request_id_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(&session, json!({"request_id": ""})));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(
        reply["error"],
        json!("request_id must be a non-empty string")
    );
    Ok(())
}

#[test]
fn test_dispatch_invoke_missing_request_id_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&without(invoke_value(&session, json!({})), "request_id"));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(
        reply["error"],
        json!("request_id must be a non-empty string")
    );
    Ok(())
}

#[test]
fn test_dispatch_invoke_wrong_session_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(&session, json!({"session_id": "other"})));
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps().never();

    // Act
    let outcome = handle(&mut session, &body, &apps);
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("session_id does not match"));
    Ok(())
}

#[test]
fn test_dispatch_invoke_unknown_method_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(&session, json!({"method": "bogus"})));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("unsupported method"));
    Ok(())
}

#[test]
fn test_dispatch_invoke_duplicate_request_returns_duplicate_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    assert!(session.reserve("req-1"), "the request id is free");
    let body = body_of(&invoke_value(&session, json!({})));
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps().never();

    // Act
    let outcome = handle(&mut session, &body, &apps);
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("duplicate_request"));
    assert_eq!(reply["error"], json!("request_id is already in flight"));
    Ok(())
}

#[test]
fn test_dispatch_invoke_absent_deadline_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&without(invoke_value(&session, json!({})), "deadline_ms"));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(
        reply["error"],
        json!("deadline_ms must be a positive integer")
    );
    Ok(())
}

#[test]
fn test_dispatch_invoke_zero_deadline_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(&session, json!({"deadline_ms": 0})));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(
        reply["error"],
        json!("deadline_ms must be a positive integer")
    );
    Ok(())
}

#[test]
fn test_dispatch_invoke_negative_deadline_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(&session, json!({"deadline_ms": -5})));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(
        reply["error"],
        json!("deadline_ms must be a positive integer")
    );
    Ok(())
}

#[test]
fn test_dispatch_invoke_string_deadline_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(&session, json!({"deadline_ms": "1000"})));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(
        reply["error"],
        json!("deadline_ms must be a positive integer")
    );
    Ok(())
}

#[test]
fn test_dispatch_invoke_arguments_not_object_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(&session, json!({"arguments": []})));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("arguments must be an object"));
    Ok(())
}

#[test]
fn test_dispatch_control_panel_open_ignores_malformed_arguments_and_deadline()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let value = without(
        invoke_value(
            &session,
            json!({
                "method": "control_panel.open",
                "arguments": "not-an-object",
            }),
        ),
        "deadline_ms",
    );
    let body = body_of(&value);

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());

    // Assert
    assert_eq!(
        outcome.reply,
        Some(cu_core::tools::control_panel::OK_REPLY.to_vec())
    );
    assert!(!outcome.close, "the pseudo-tool reply keeps the session");
    Ok(())
}

#[test]
fn test_dispatch_control_panel_open_bu_ignores_absent_arguments_and_deadline()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let value = without(
        without(
            invoke_value(&session, json!({"method": "control_panel.open_bu"})),
            "arguments",
        ),
        "deadline_ms",
    );
    let body = body_of(&value);

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());

    // Assert
    assert_eq!(
        outcome.reply,
        Some(cu_core::tools::control_panel::OK_REPLY.to_vec())
    );
    assert!(!outcome.close, "the pseudo-tool reply keeps the session");
    Ok(())
}

#[test]
fn test_dispatch_control_panel_open_foreign_session_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(
        &session,
        json!({
            "session_id": "foreign-session",
            "method": "control_panel.open",
        }),
    ));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("session_id does not match"));
    Ok(())
}

#[test]
fn test_dispatch_control_panel_open_missing_session_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&without(
        invoke_value(&session, json!({"method": "control_panel.open"})),
        "session_id",
    ));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("session_id does not match"));
    Ok(())
}

#[test]
fn test_dispatch_control_panel_open_empty_request_id_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(
        &session,
        json!({
            "request_id": "",
            "method": "control_panel.open",
        }),
    ));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(
        reply["error"],
        json!("request_id must be a non-empty string")
    );
    Ok(())
}

#[test]
fn test_dispatch_control_panel_open_duplicate_request_returns_duplicate_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    assert!(session.reserve("req-1"), "the request id is free");
    let body = body_of(&invoke_value(
        &session,
        json!({"method": "control_panel.open"}),
    ));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("duplicate_request"));
    assert_eq!(reply["error"], json!("request_id is already in flight"));
    Ok(())
}

#[test]
fn test_dispatch_control_panel_open_duplicate_request_keeps_the_reservation()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    assert!(session.reserve("req-1"), "the request id is free");
    let pseudo_body = body_of(&invoke_value(
        &session,
        json!({"method": "control_panel.open"}),
    ));
    let follow_up = body_of(&invoke_value(&session, json!({})));
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps().never();

    // Act
    let pseudo = handle(&mut session, &pseudo_body, &MockProcessAndWindows::new());
    let follow = handle(&mut session, &follow_up, &apps);
    let pseudo_reply = parse(&pseudo)?;
    let follow_reply = parse(&follow)?;

    // Assert
    assert_eq!(pseudo_reply["error_code"], json!("duplicate_request"));
    assert_eq!(follow_reply["error_code"], json!("duplicate_request"));
    Ok(())
}

#[test]
fn test_dispatch_control_panel_open_releases_the_request_id()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let pseudo_body = body_of(&invoke_value(
        &session,
        json!({"method": "control_panel.open"}),
    ));
    let follow_up = body_of(&invoke_value(&session, json!({})));
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(false))
        .times(1)
        .returning(|_| Ok(vec![entry()]));

    // Act
    let pseudo = handle(&mut session, &pseudo_body, &MockProcessAndWindows::new());
    let follow = handle(&mut session, &follow_up, &apps);
    let follow_reply = parse(&follow)?;

    // Assert
    assert_eq!(
        pseudo.reply,
        Some(cu_core::tools::control_panel::OK_REPLY.to_vec())
    );
    assert_eq!(follow_reply["ok"], json!(true));
    Ok(())
}

#[test]
fn test_dispatch_drag_paths_without_args_returns_bad_args_envelope()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(&session, json!({"method": "drag_paths"})));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error"], json!("bad args"));
    assert_eq!(
        reply["value"],
        json!({
            "ok": false,
            "error": "bad args",
            "results": [],
            "delivered": 0,
            "total": 0,
            "ms": 0,
        })
    );
    assert!(!outcome.close, "a handler refusal keeps the session");
    Ok(())
}

#[test]
fn test_dispatch_drag_paths_handler_releases_the_request_id()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let refused = body_of(&invoke_value(&session, json!({"method": "drag_paths"})));
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(false))
        .times(1)
        .returning(|_| Ok(vec![entry()]));

    // Act
    let second_body = body_of(&invoke_value(&session, json!({})));
    let first = handle(&mut session, &refused, &apps);
    let second = handle(&mut session, &second_body, &apps);
    let first_reply = parse(&first)?;
    let second_reply = parse(&second)?;

    // Assert
    assert_eq!(first_reply["ok"], json!(false));
    assert_eq!(first_reply["error"], json!("bad args"));
    assert_eq!(second_reply["ok"], json!(true));
    Ok(())
}

#[test]
fn test_dispatch_invoke_echoes_request_and_session_ids() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let session_id = session.session_id().to_owned();
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(false))
        .times(1)
        .returning(|_| Ok(vec![entry()]));
    let body = body_of(&invoke_value(&session, json!({"id": 7})));

    // Act
    let outcome = handle(&mut session, &body, &apps);
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["id"], json!(7));
    assert_eq!(reply["request_id"], json!("req-1"));
    assert_eq!(reply["session_id"], json!(session_id));
    assert_eq!(reply["ok"], json!(true));
    Ok(())
}

#[test]
fn test_dispatch_list_apps_returns_the_typed_value() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(false))
        .times(1)
        .returning(|_| Ok(vec![entry()]));

    // Act
    let reply = list_apps_reply(&mut session, json!({}), &apps)?;

    // Assert
    assert_eq!(reply["value"]["ok"], json!(true));
    assert_eq!(reply["value"]["apps"][0]["name"], json!("Ada"));
    assert_eq!(
        reply["value"]["apps"][0]["bundle_id"],
        json!("com.example.ada")
    );
    assert_eq!(reply["value"]["apps"][0]["pid"], json!(42));
    assert_eq!(reply["value"]["apps"][0]["is_running"], json!(true));
    Ok(())
}

#[test]
fn test_dispatch_list_apps_running_only_true_passes_the_flag()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(vec![entry()]));

    // Act
    let reply = list_apps_reply(
        &mut session,
        json!({"arguments": {"running_only": true}}),
        &apps,
    )?;

    // Assert
    assert_eq!(reply["value"]["apps"][0]["is_running"], json!(true));
    Ok(())
}

#[test]
fn test_dispatch_list_apps_bad_args_returns_the_pinned_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps().never();

    // Act
    let reply = list_apps_reply(
        &mut session,
        json!({"arguments": {"running_only": "yes"}}),
        &apps,
    )?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(
        reply["error"],
        json!("bad args: running_only must be a boolean")
    );
    assert_eq!(reply["value"]["ok"], json!(false));
    assert_eq!(reply["value"]["apps"], json!([]));
    assert_eq!(
        reply["value"]["error"],
        json!("bad args: running_only must be a boolean")
    );
    Ok(())
}

#[test]
fn test_dispatch_list_apps_platform_error_returns_the_value()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(false))
        .times(1)
        .returning(|_| Err(PlatformError::Unavailable));

    // Act
    let reply = list_apps_reply(&mut session, json!({}), &apps)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error"], json!("platform service unavailable"));
    assert_eq!(reply["value"]["apps"], json!([]));
    Ok(())
}

#[test]
fn test_dispatch_list_apps_envelopes_match_the_contract() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let mut session = authenticated()?;
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(false))
        .times(1)
        .returning(|_| Ok(vec![entry()]));

    // Act
    let success = list_apps_reply(&mut session, json!({}), &apps)?;
    let failure = list_apps_reply(
        &mut session,
        json!({"arguments": {"running_only": 1}}),
        &apps,
    )?;

    // Assert
    let success_keys: BTreeSet<&str> = success["value"]
        .as_object()
        .ok_or_else(|| io::Error::other("no success value"))?
        .keys()
        .map(String::as_str)
        .collect();
    let failure_keys: BTreeSet<&str> = failure["value"]
        .as_object()
        .ok_or_else(|| io::Error::other("no failure value"))?
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(success_keys, BTreeSet::from(["apps", "ok"]));
    assert_eq!(failure_keys, BTreeSet::from(["apps", "error", "ok"]));
    assert_eq!(
        failure["value"],
        json!({
            "ok": false,
            "apps": [],
            "error": "bad args: running_only must be a boolean",
        })
    );
    Ok(())
}

#[test]
fn test_dispatch_session_reserve_rejects_a_duplicate() {
    // Arrange
    let mut session = session();

    // Act
    let first = session.reserve("req-1");
    let second = session.reserve("req-1");
    session.release("req-1");
    let third = session.reserve("req-1");

    // Assert
    assert!(first, "the first reservation succeeds");
    assert!(!second, "the duplicate reservation fails");
    assert!(third, "a released id can be reserved again");
}

#[test]
fn test_dispatch_protocol_error_exposes_code_message_and_display() {
    // Arrange
    let error = super::ProtocolError::invalid_request("bad value");

    // Act
    let code = error.code();
    let message = error.message();
    let display = error.to_string();

    // Assert
    assert_eq!(code, "invalid_request");
    assert_eq!(message, "bad value");
    assert_eq!(display, "invalid_request: bad value");
}

#[test]
fn test_dispatch_encode_returns_the_typed_refusal() {
    // Arrange
    let value = std::collections::HashMap::from([((1_u8, 2_u8), 3_u8)]);

    // Act
    let result = super::encode(&value);

    // Assert
    assert_eq!(
        result,
        Err(super::ProtocolError::invalid_request(
            "response could not be encoded"
        ))
    );
}

#[test]
fn test_dispatch_pre_auth_cancel_returns_unauthorized_and_closes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();
    let body = br#"{"type":"cancel","id":1}"#;

    // Act
    let outcome = handle(&mut session, body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(reply["error"], json!("hello required"));
    assert!(outcome.close, "a pre-auth cancel closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_invoke_session_id_not_string_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(&session, json!({"session_id": 5})));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("session_id does not match"));
    Ok(())
}

#[test]
fn test_dispatch_invoke_method_not_string_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(&session, json!({"method": 5})));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("unsupported method"));
    Ok(())
}

#[test]
fn test_dispatch_invoke_absent_arguments_uses_an_empty_object()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(false))
        .times(1)
        .returning(|_| Ok(vec![entry()]));
    let body = body_of(&without(invoke_value(&session, json!({})), "arguments"));

    // Act
    let outcome = handle(&mut session, &body, &apps);
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(
        reply["value"]["apps"][0]["bundle_id"],
        json!("com.example.ada")
    );
    Ok(())
}

/// Return the refusal text expected for a `debug_tap` invoke in this feature state.
fn expected_debug_tap_invoke_error() -> &'static str {
    if cu_core::tools::debug_tap::available() {
        "pid or app required"
    } else {
        "unknown tool: debug_tap"
    }
}

#[test]
fn test_dispatch_invoke_debug_tap_feature_off_returns_unknown_tool()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(&session, json!({"method": "debug_tap"})));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error"], json!(expected_debug_tap_invoke_error()));
    assert_eq!(
        reply["value"]["error"],
        json!(expected_debug_tap_invoke_error())
    );
    Ok(())
}

#[test]
fn test_dispatch_invoke_debug_tap_when_unavailable_returns_the_contract_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(&session, json!({"method": "debug_tap"})));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error"], json!(expected_debug_tap_invoke_error()));
    assert_eq!(
        reply["value"]["error"],
        json!(expected_debug_tap_invoke_error())
    );
    assert_eq!(reply["error_code"], Value::Null);
    Ok(())
}

#[test]
fn test_session_debug_redacts_the_token() {
    let text = format!("{:?}", session());
    assert!(
        text.contains("<redacted>"),
        "debug output must mark the token: {text}"
    );
    assert!(
        !text.contains(TOKEN_TEXT),
        "debug output must not contain the token: {text}"
    );
}

#[test]
fn test_dispatch_pre_auth_admin_returns_unauthorized_and_closes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();

    // Act
    let outcome = handle(
        &mut session,
        br#"{"type":"admin","id":7,"op":"preview.get"}"#,
        &MockProcessAndWindows::new(),
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(reply["error"], json!("hello required"));
    assert!(outcome.close);
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_preview_get_and_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = EngineState {
        peer_tier: PeerTier::Admin,
        ..Default::default()
    };
    state.preview.start_session("s1");
    assert!(state.preview.put_frame("s1", vec![0xFF, 0xD8, 1]));
    let body = body_of(&json!({
        "type": "admin",
        "id": 9,
        "admin_version": 1,
        "op": "preview.get",
        "session_id": session.session_id(),
        "args": {"session_id": "s1"},
    }));

    // Act
    let outcome = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply["value"]["state"], json!("live"));
    assert_eq!(
        reply["value"]["frame_base64"],
        json!(cu_core::attachment::encode_base64(&[0xFF, 0xD8, 1]))
    );

    state.peer_tier = PeerTier::Tool;
    let refused = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let refused_reply = parse(&refused)?;
    assert_eq!(refused_reply["ok"], json!(false));
    assert_eq!(refused_reply["error_code"], json!("unauthorized"));
    assert_eq!(
        refused_reply["error"],
        json!("admin requests require an admin-tier peer")
    );
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_tool_tier_refuses_unknown_op()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let mut clock = MockClock::new();
    clock.expect_now().times(0).returning(|| Duration::ZERO);
    let coordinator = RecordingCoordinator::new(root.path().join("recordings"), Arc::new(clock));
    let mut session = authenticated()?;
    let mut state = EngineState::default().with_recording(Some(coordinator));
    let body = body_of(&json!({
        "type": "admin",
        "id": 18,
        "admin_version": 1,
        "op": "bogus",
        "session_id": session.session_id(),
    }));
    let start_body = admin_request_body(
        &session,
        31,
        "recording.start",
        json!({"args": {"consent": true}}),
    );
    let stop_body = admin_request_body(
        &session,
        32,
        "recording.stop",
        json!({"args": {"session_id": "s1"}}),
    );
    let discard_body = admin_request_body(
        &session,
        33,
        "recording.discard",
        json!({"args": {"session_id": "s1", "confirm": true}}),
    );
    let status_body = admin_request_body(&session, 34, "recording.status", json!({}));

    // Act
    let outcome = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;
    let start_outcome = handle_with_state(
        &mut session,
        &start_body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let start_reply = parse(&start_outcome)?;
    let stop_outcome = handle_with_state(
        &mut session,
        &stop_body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let stop_reply = parse(&stop_outcome)?;
    let discard_outcome = handle_with_state(
        &mut session,
        &discard_body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let discard_reply = parse(&discard_outcome)?;
    let status_outcome = handle_with_state(
        &mut session,
        &status_body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let status_reply = parse(&status_outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(
        reply["error"],
        json!("admin requests require an admin-tier peer")
    );
    assert_eq!(start_reply["error_code"], json!("unauthorized"));
    assert_eq!(stop_reply["error_code"], json!("unauthorized"));
    assert_eq!(discard_reply["error_code"], json!("unauthorized"));
    assert_eq!(status_reply["error_code"], json!("unauthorized"));
    assert!(!root.path().join("recordings").exists());
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_recording_start_uses_engine_coordinator()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(3)
        .returning(|| Duration::from_millis(9000));
    let coordinator = RecordingCoordinator::new(root.path().join("recordings"), Arc::new(clock));
    let mut session = authenticated()?;
    let mut state = admin_state().with_recording(Some(coordinator.clone()));
    let start_body = admin_request_body(
        &session,
        30,
        "recording.start",
        json!({"args": {"consent": true}}),
    );
    let status_body = admin_request_body(&session, 31, "recording.status", json!({}));

    // Act
    let outcome = handle_with_state(
        &mut session,
        &start_body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;
    let status_outcome = handle_with_state(
        &mut session,
        &status_body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let status_reply = parse(&status_outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply["value"]["ok"], json!(true));
    assert_eq!(reply["value"]["started_at_ms"], json!(9000));
    let session_id = reply["value"]["session_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("no session_id"))?
        .to_owned();
    assert_eq!(status_reply["value"]["state"], json!("recording"));
    assert_eq!(status_reply["value"]["session_id"], json!(session_id));
    assert_eq!(
        coordinator.status().session_id.as_deref(),
        Some(session_id.as_str())
    );
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_unsupported_op_returns_failure()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = EngineState {
        peer_tier: PeerTier::Admin,
        ..Default::default()
    };
    let body = body_of(&json!({
        "type": "admin",
        "id": 11,
        "admin_version": 1,
        "op": "bogus",
        "session_id": session.session_id(),
    }));

    // Act
    let outcome = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error"], json!("unsupported admin op"));
    assert_eq!(reply["error_code"], json!("invalid_request"));
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_non_string_args_session_id_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = EngineState {
        peer_tier: PeerTier::Admin,
        ..Default::default()
    };
    state.preview.start_session("latest");
    assert!(state.preview.put_frame("latest", vec![0xFF, 0xD8, 2]));
    let body = body_of(&json!({
        "type": "admin",
        "id": 19,
        "admin_version": 1,
        "op": "preview.get",
        "session_id": session.session_id(),
        "args": {"session_id": 7},
    }));

    // Act
    let outcome = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("args.session_id must be a string"));
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_missing_version_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = EngineState::default();

    // Act
    let outcome = handle_with_state(
        &mut session,
        br#"{"type":"admin","id":12,"op":"preview.get"}"#,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("admin_version must be 1"));
    assert!(
        !outcome.close,
        "a missing admin version keeps the connection"
    );
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_unsupported_version_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = EngineState::default();

    // Act
    let outcome = handle_with_state(
        &mut session,
        br#"{"type":"admin","id":13,"admin_version":2,"op":"preview.get"}"#,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("admin_version must be 1"));
    assert!(
        !outcome.close,
        "an unsupported admin version does not close"
    );
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_preview_get_reads_args_session_id()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = EngineState {
        peer_tier: PeerTier::Admin,
        ..Default::default()
    };
    state.preview.start_session("top");
    assert!(state.preview.put_frame("top", vec![0xFF, 0xD8, 1]));
    state.preview.start_session("args");
    assert!(state.preview.put_frame("args", vec![0xFF, 0xD8, 2]));
    let body = body_of(&json!({
        "type": "admin",
        "id": 14,
        "admin_version": 1,
        "op": "preview.get",
        "session_id": session.session_id(),
        "args": {"session_id": "args"},
    }));

    // Act
    let outcome = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply["value"]["state"], json!("live"));
    assert_eq!(
        reply["value"]["frame_base64"],
        json!(cu_core::attachment::encode_base64(&[0xFF, 0xD8, 2]))
    );
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_preview_get_without_args_ignores_top_level_session_id()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = EngineState {
        peer_tier: PeerTier::Admin,
        ..Default::default()
    };
    let authenticated_session = session.session_id().to_owned();
    state.preview.start_session(&authenticated_session);
    assert!(
        state
            .preview
            .put_frame(&authenticated_session, vec![0xFF, 0xD8, 1])
    );
    state.preview.start_session("latest");
    assert!(state.preview.put_frame("latest", vec![0xFF, 0xD8, 2]));
    let body = body_of(&json!({
        "type": "admin",
        "id": 15,
        "admin_version": 1,
        "op": "preview.get",
        "session_id": authenticated_session,
        "args": {},
    }));

    // Act
    let outcome = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply["value"]["state"], json!("live"));
    assert_eq!(
        reply["value"]["frame_base64"],
        json!(cu_core::attachment::encode_base64(&[0xFF, 0xD8, 2]))
    );
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_session_id_mismatch_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = EngineState {
        peer_tier: PeerTier::Admin,
        ..Default::default()
    };
    let body = body_of(&json!({
        "type": "admin",
        "id": 16,
        "admin_version": 1,
        "op": "preview.get",
        "session_id": "not-the-session",
        "args": {},
    }));

    // Act
    let outcome = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("session_id does not match"));
    assert!(!outcome.close);
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_missing_session_id_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = EngineState {
        peer_tier: PeerTier::Admin,
        ..Default::default()
    };
    let body = body_of(&json!({
        "type": "admin",
        "id": 17,
        "admin_version": 1,
        "op": "preview.get",
    }));

    // Act
    let outcome = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("session_id does not match"));
    assert!(!outcome.close);
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_oversize_reply_returns_oversize_fallback()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = EngineState {
        peer_tier: PeerTier::Admin,
        ..Default::default()
    };
    state.preview.start_session("s1");
    let huge = vec![0xAA; 7_000_000];
    let mut frame = vec![0xFF, 0xD8];
    frame.extend_from_slice(&huge);
    assert!(state.preview.put_frame("s1", frame));
    let body = body_of(&json!({
        "type": "admin",
        "id": 16,
        "admin_version": 1,
        "op": "preview.get",
        "session_id": session.session_id(),
        "args": {"session_id": "s1"},
    }));

    // Act
    let outcome = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert!(
        !outcome.close,
        "the fallback reply still fits the frame cap"
    );
    assert_eq!(reply["id"], json!(16));
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(
        reply["error_code"],
        json!(concat!("response_", "too_large"))
    );
    assert_eq!(
        reply["error"],
        json!(
            "runtime response exceeds the frame limit; no result payload was delivered. The tool may already have executed. Re-observe read-only with mode:'ax', offset:0 for get_app_state, or use a smaller rect/ax_filter; request mode:'image' separately if a screenshot is needed. Do not blindly repeat an action."
        )
    );
    Ok(())
}

#[test]
fn test_admin_message_oversize_fallback_that_still_exceeds_limit_closes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let session = authenticated()?;
    let state = EngineState {
        peer_tier: PeerTier::Admin,
        ..Default::default()
    };
    state.preview.start_session("s1");
    let mut object = Map::new();
    object.insert("admin_version".to_owned(), json!(1));
    object.insert("op".to_owned(), json!("preview.get"));
    object.insert("session_id".to_owned(), json!(session.session_id()));
    let id = cu_core::uds::json::RpcId::String("x".repeat(cu_core::uds::frame::MAX_BODY));

    // Act
    let outcome = super::admin_message(
        &session,
        &object,
        &id,
        &MockProcessAndWindows::new(),
        &state,
    );

    // Assert
    assert_eq!(outcome.reply, None);
    assert!(outcome.close);
    Ok(())
}

#[test]
fn test_dispatch_result_outcome_closes_when_envelope_exceeds_max_body() {
    // Arrange
    let request = super::InvokeRequest {
        request_id: "r".repeat(cu_core::uds::frame::MAX_BODY),
        method: "list_apps".to_owned(),
        arguments: Map::new(),
        deadline_ms: 1000,
    };
    let value = json!({"ok": true});

    // Act
    let outcome = super::result_outcome(
        &cu_core::uds::json::RpcId::Null,
        &request,
        "session-1",
        value,
    );

    // Assert
    assert_eq!(outcome.reply, None);
    assert!(outcome.close);
}

mod lifecycle_platform {
    use super::*;

    mockall::mock! {
        pub Platform {}
        impl ProcessAndWindows for Platform {
            fn running_apps(&self) -> Result<Vec<AppId>, PlatformError>;
            fn list_apps(&self, running_only: bool) -> Result<Vec<AppEntry>, PlatformError>;
            fn windows(&self) -> Result<Vec<PlatformWindow>, PlatformError>;
            fn supplemental_windows(
                &self,
                pid: i32,
                timeout_seconds: f32,
            ) -> Result<Vec<SupplementalWindow>, PlatformError>;
            fn app_label(&self, pid: i32) -> Option<AppLabel>;
            fn launch_app(
                &self,
                app: &str,
                timeout: Duration,
            ) -> Result<Option<i32>, PlatformError>;
            fn frontmost_pid(&self) -> Option<i32>;
            fn activate_application(
                &self,
                pid: i32,
                window_id: Option<u32>,
            ) -> Result<(), PlatformError>;
        }
        impl HandlerPlatform for Platform {
            fn clock<'a>(&'a self) -> Option<&'a dyn Clock>;
        }
    }
}

use lifecycle_platform::MockPlatform as LifecyclePlatform;

static LIFECYCLE_CLOCK: OnceLock<MockClock> = OnceLock::new();

fn lifecycle_clock() -> &'static MockClock {
    LIFECYCLE_CLOCK.get_or_init(|| {
        let mut clock = MockClock::new();
        let ticks: Arc<Mutex<VecDeque<Duration>>> = Arc::new(Mutex::new(VecDeque::from([
            Duration::ZERO,
            Duration::from_millis(500),
        ])));
        clock.expect_now().times(2).returning(move || {
            let mut guard = match ticks.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.pop_front().unwrap_or(Duration::from_millis(500))
        });
        clock
    })
}

#[test]
fn test_dispatch_cancel_in_flight_request_replies_cancelled_with_one_line()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    session
        .pending_mut()
        .register_request("req-cancel", "list_apps");
    let body = body_of(&json!({
        "type": "cancel",
        "id": 8,
        "request_id": "req-cancel",
        "session_id": session.session_id(),
    }));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["id"], json!(8));
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["request_id"], json!("req-cancel"));
    assert_eq!(reply["session_id"], json!(session.session_id()));
    assert_eq!(reply["error_code"], json!("cancelled"));
    assert_eq!(reply["error"], json!("runtime request cancelled"));
    assert_eq!(outcome.diagnostics.len(), 1);
    assert_eq!(outcome.diagnostics[0].matches('\n').count(), 1);
    let line: Value = serde_json::from_str(&outcome.diagnostics[0])?;
    assert_eq!(line["request_id"], json!("req-cancel"));
    assert_eq!(line["method"], json!("list_apps"));
    assert_eq!(line["error_code"], json!("cancelled"));
    assert!(!session.pending_mut().is_in_flight("req-cancel"));
    assert_eq!(
        session.pending_mut().cancelled_reason("req-cancel"),
        Some("cancelled")
    );
    assert_eq!(
        session
            .pending_mut()
            .entry("req-cancel")
            .and_then(|entry| entry.stopped_ns()),
        Some(0)
    );
    assert!(session.pending_mut().had_interruption());
    Ok(())
}

#[test]
fn test_dispatch_invoke_deadline_expiry_replies_deadline_exceeded_once()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let _clock = lifecycle_clock();
    let mut platform = LifecyclePlatform::new();
    platform
        .expect_clock()
        .times(1)
        .returning(|| LIFECYCLE_CLOCK.get().map(|clock| clock as &dyn Clock));
    platform
        .expect_list_apps()
        .with(mockall::predicate::eq(false))
        .times(1)
        .returning(|_| Ok(vec![entry()]));
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(&session, json!({"deadline_ms": 100})));
    let mut state = EngineState::default();

    // Act
    let outcome = handle_with_state(&mut session, &body, &platform, &mut state);
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["id"], json!(7));
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["request_id"], json!("req-1"));
    assert_eq!(reply["session_id"], json!(session.session_id()));
    assert_eq!(reply["error_code"], json!("deadline_exceeded"));
    assert_eq!(
        reply["error"],
        json!("runtime request deadline exceeded; if input started, re-observe before retrying")
    );
    assert_eq!(reply["error"].as_str().map(str::len), Some(79));
    assert_eq!(outcome.diagnostics.len(), 1);
    assert_eq!(outcome.diagnostics[0].matches('\n').count(), 1);
    let line: Value = serde_json::from_str(&outcome.diagnostics[0])?;
    assert_eq!(line["request_id"], json!("req-1"));
    assert_eq!(line["method"], json!("list_apps"));
    assert_eq!(line["error_code"], json!("deadline_exceeded"));
    assert!(!session.pending_mut().is_in_flight("req-1"));
    assert_eq!(
        session.pending_mut().cancelled_reason("req-1"),
        Some("deadline_exceeded")
    );
    assert!(session.pending_mut().had_interruption());
    assert!(
        session
            .pending_mut()
            .input_session()
            .is_request_cancelled("req-1")
    );
    Ok(())
}

const MENU_OBSERVATION: &str = "8421F7FB-16EA-4E68-81F9-ED13EFBE45A1";
const MENU_OTHER_OBSERVATION: &str = "AAAAAAAA-BBBB-4CCC-8DDD-EEEEEEEEEEEE";
const MENU_RECORDING: &str = "0F0E0D0C-0B0A-4908-8706-050403020100";
const MENU_OTHER_RECORDING: &str = "11111111-2222-4333-8444-555555555555";
const MENU_UNKNOWN_TOKEN: &str =
    "01234567-89AB-4CDE-8F01-23456789ABCD01234567-89AB-4CDE-8F01-23456789ABCD";
const MENU_INVOKE_BLOCKED: &str = "owner and finished-cell connections cannot invoke tools";

fn hello_with_owners(
    session: &mut Session,
    menus: &SharedMenuOwners,
    extra: Value,
) -> Result<(Value, bool), Box<dyn std::error::Error>> {
    let mut state = EngineState::default().with_menu_owners(menus.clone());
    let outcome = handle_with_state(
        session,
        &hello_body(extra),
        &MockProcessAndWindows::new(),
        &mut state,
    );
    Ok((parse(&outcome)?, outcome.close))
}

fn handle_with_owners(
    session: &mut Session,
    menus: &SharedMenuOwners,
    value: &Value,
) -> Result<Outcome, Box<dyn std::error::Error>> {
    let mut state = EngineState::default().with_menu_owners(menus.clone());
    let outcome = handle_with_state(
        session,
        &body_of(value),
        &MockProcessAndWindows::new(),
        &mut state,
    );
    Ok(outcome)
}

fn owner_hello_extra(observation: &str, recording: &str, owner: &str) -> Value {
    json!({
        "observation_context": observation,
        "recording_task_id": recording,
        "context_menu_owner": owner,
    })
}

fn create_owner(menus: &SharedMenuOwners) -> Result<(Session, String), Box<dyn std::error::Error>> {
    let mut session = session();
    let extra = owner_hello_extra(MENU_OBSERVATION, MENU_RECORDING, "create");
    let (reply, closed) = hello_with_owners(&mut session, menus, extra)?;
    assert!(!closed, "create keeps the connection open");
    assert_eq!(reply["ok"], json!(true));
    let token = reply
        .get("context_menu_owner")
        .and_then(Value::as_str)
        .ok_or_else(|| io::Error::other("hello has no context_menu_owner"))?
        .to_owned();
    Ok((session, token))
}

fn adopt_owner(
    menus: &SharedMenuOwners,
    token: &str,
) -> Result<Session, Box<dyn std::error::Error>> {
    let mut session = session();
    let extra = owner_hello_extra(MENU_OBSERVATION, MENU_RECORDING, token);
    let (reply, closed) = hello_with_owners(&mut session, menus, extra)?;
    assert!(!closed, "adoption keeps the connection open");
    assert_eq!(reply["ok"], json!(true));
    Ok(session)
}

#[test]
fn test_dispatch_hello_create_mints_a_72_char_menu_owner_token()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let menus = SharedMenuOwners::new();
    let mut session = session();
    let extra = owner_hello_extra(MENU_OBSERVATION, MENU_RECORDING, "create");

    // Act
    let (reply, closed) = hello_with_owners(&mut session, &menus, extra)?;
    let token = reply
        .get("context_menu_owner")
        .and_then(Value::as_str)
        .unwrap_or_default();

    // Assert
    assert!(!closed);
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(token.len(), 72);
    assert_eq!(menus.len(), 1);
    assert_eq!(session.core.owned_menu_owner(), Some(token));
    Ok(())
}

#[test]
fn test_dispatch_hello_adopts_existing_owner_with_matching_task()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let menus = SharedMenuOwners::new();
    let (_owner, token) = create_owner(&menus)?;
    let mut session = session();
    let extra = owner_hello_extra(MENU_OBSERVATION, MENU_RECORDING, &token);

    // Act
    let (reply, closed) = hello_with_owners(&mut session, &menus, extra)?;

    // Assert
    assert!(!closed);
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply.get("context_menu_owner"), None);
    assert_eq!(session.core.borrowed_menu_owner(), Some(token.as_str()));
    assert_eq!(menus.len(), 1);
    Ok(())
}

#[test]
fn test_dispatch_hello_unknown_menu_owner_returns_invalid_menu_owner_and_closes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let menus = SharedMenuOwners::new();
    let mut session = session();
    let extra = owner_hello_extra(MENU_OBSERVATION, MENU_RECORDING, MENU_UNKNOWN_TOKEN);

    // Act
    let (reply, closed) = hello_with_owners(&mut session, &menus, extra)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_menu_owner"));
    assert_eq!(reply["error"], json!(ERROR_OWNER_UNAVAILABLE));
    assert!(closed);
    Ok(())
}

#[test]
fn test_dispatch_hello_malformed_menu_owner_returns_invalid_menu_owner_and_closes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let menus = SharedMenuOwners::new();
    let mut session = session();
    let extra = owner_hello_extra(MENU_OBSERVATION, MENU_RECORDING, "not-a-token");

    // Act
    let (reply, closed) = hello_with_owners(&mut session, &menus, extra)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_menu_owner"));
    assert_eq!(reply["error"], json!(ERROR_OWNER_UNAVAILABLE));
    assert!(closed);
    Ok(())
}

#[test]
fn test_dispatch_hello_non_string_menu_owner_returns_invalid_menu_owner_and_closes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let menus = SharedMenuOwners::new();
    let mut session = session();
    let extra = merged(
        hello_value(json!({})),
        json!({
            "observation_context": MENU_OBSERVATION,
            "recording_task_id": MENU_RECORDING,
            "context_menu_owner": 7,
        }),
    );

    // Act
    let mut state = EngineState::default().with_menu_owners(menus);
    let outcome = handle_with_state(
        &mut session,
        &body_of(&extra),
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_menu_owner"));
    assert!(outcome.close);
    Ok(())
}

#[test]
fn test_dispatch_hello_wrong_context_menu_owner_returns_invalid_menu_owner_and_closes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let menus = SharedMenuOwners::new();
    let (_owner, token) = create_owner(&menus)?;
    let mut session = session();
    let extra = owner_hello_extra(MENU_OTHER_OBSERVATION, MENU_RECORDING, &token);

    // Act
    let (reply, closed) = hello_with_owners(&mut session, &menus, extra)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_menu_owner"));
    assert!(closed);
    Ok(())
}

#[test]
fn test_dispatch_hello_wrong_recording_menu_owner_returns_invalid_menu_owner_and_closes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let menus = SharedMenuOwners::new();
    let (_owner, token) = create_owner(&menus)?;
    let mut session = session();
    let extra = owner_hello_extra(MENU_OBSERVATION, MENU_OTHER_RECORDING, &token);

    // Act
    let (reply, closed) = hello_with_owners(&mut session, &menus, extra)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_menu_owner"));
    assert!(closed);
    Ok(())
}

#[test]
fn test_dispatch_owner_connection_invoke_returns_blocked_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let menus = SharedMenuOwners::new();
    let (mut owner, _token) = create_owner(&menus)?;
    let body = body_of(&invoke_value(&owner, json!({})));

    // Act
    let outcome = handle(&mut owner, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!(MENU_INVOKE_BLOCKED));
    assert_eq!(MENU_INVOKE_BLOCKED.len(), 55);
    assert!(!outcome.close);
    Ok(())
}

#[test]
fn test_dispatch_owner_connection_finish_cell_returns_blocked_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let menus = SharedMenuOwners::new();
    let (mut owner, _token) = create_owner(&menus)?;

    // Act
    let outcome = handle_with_owners(&mut owner, &menus, &json!({"type": "finish_cell", "id": 3}))?;
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!(MENU_INVOKE_BLOCKED));
    Ok(())
}

#[test]
fn test_dispatch_borrowed_owner_connection_invoke_is_admitted()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let menus = SharedMenuOwners::new();
    let (_owner, token) = create_owner(&menus)?;
    let mut borrower = adopt_owner(&menus, &token)?;
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(false))
        .times(1)
        .returning(|_| Ok(vec![entry()]));
    let body = body_of(&invoke_value(&borrower, json!({})));

    // Act
    let outcome = handle(&mut borrower, &body, &apps);
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    Ok(())
}

#[test]
fn test_dispatch_finish_cell_without_owner_returns_the_exact_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&json!({"type": "finish_cell", "id": 6}));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["id"], json!(6));
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!(ERROR_FINISH_CELL));
    assert_eq!(ERROR_FINISH_CELL.len(), 64);
    assert!(!outcome.close);
    Ok(())
}

#[test]
fn test_dispatch_finish_cell_replies_id_and_ok_true_when_preserved()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let menus = SharedMenuOwners::new();
    let (_owner, token) = create_owner(&menus)?;
    let mut borrower = adopt_owner(&menus, &token)?;

    // Act
    let outcome = handle_with_owners(
        &mut borrower,
        &menus,
        &json!({
            "type": "finish_cell",
            "id": 13,
            "preserve_context_menu": true,
        }),
    )?;
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["id"], json!(13));
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply.as_object().map(Map::len), Some(2));
    assert!(borrower.core.cell_finished());
    assert!(borrower.core.preserve_context_menu());
    Ok(())
}

#[test]
fn test_dispatch_finish_cell_replies_ok_false_when_cleared()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let menus = SharedMenuOwners::new();
    let (_owner, token) = create_owner(&menus)?;
    let mut borrower = adopt_owner(&menus, &token)?;

    // Act
    let outcome = handle_with_owners(
        &mut borrower,
        &menus,
        &json!({
            "type": "finish_cell",
            "id": "finish-clear",
            "preserve_context_menu": false,
        }),
    )?;
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["id"], json!("finish-clear"));
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply.as_object().map(Map::len), Some(2));
    Ok(())
}

#[test]
fn test_dispatch_finished_cell_connection_invoke_returns_blocked_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let menus = SharedMenuOwners::new();
    let (_owner, token) = create_owner(&menus)?;
    let mut borrower = adopt_owner(&menus, &token)?;
    let _finished = handle_with_owners(
        &mut borrower,
        &menus,
        &json!({"type": "finish_cell", "id": 1, "preserve_context_menu": true}),
    )?;
    let body = body_of(&invoke_value(&borrower, json!({})));

    // Act
    let outcome = handle(&mut borrower, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!(MENU_INVOKE_BLOCKED));
    Ok(())
}

#[test]
fn test_dispatch_invoke_list_apps_requires_no_approval_token()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(false))
        .times(1)
        .returning(|_| Ok(vec![entry()]));
    let body = body_of(&without(
        invoke_value(&session, json!({})),
        "approval_token",
    ));

    // Act
    let outcome = handle(&mut session, &body, &apps);
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(
        reply["value"]["apps"][0]["bundle_id"],
        json!("com.example.ada")
    );
    Ok(())
}

#[test]
fn test_dispatch_invoke_get_app_state_requires_no_approval_token()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&without(
        invoke_value(&session, json!({"method": "get_app_state"})),
        "approval_token",
    ));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_ne!(reply["error_code"], json!("approval_required"));
    assert!(reply.get("value").is_some());
    Ok(())
}

#[test]
fn test_dispatch_invoke_get_window_state_without_token_returns_approval_required()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&without(
        invoke_value(&session, json!({"method": "get_window_state"})),
        "approval_token",
    ));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("approval_required"));
    assert_eq!(
        reply["error"],
        json!("approval_token is invalid or missing")
    );
    assert_eq!(reply["error"].as_str().map(str::len), Some(36));
    assert!(
        !outcome.close,
        "an approval refusal keeps the connection open"
    );
    Ok(())
}

#[test]
fn test_dispatch_invoke_list_windows_without_token_returns_approval_required()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&without(
        invoke_value(&session, json!({"method": "list_windows"})),
        "approval_token",
    ));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("approval_required"));
    assert_eq!(
        reply["error"],
        json!("approval_token is invalid or missing")
    );
    Ok(())
}

#[test]
fn test_dispatch_invoke_get_window_state_with_wrong_token_returns_approval_required()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(
        &session,
        json!({
            "method": "get_window_state",
            "approval_token": "00000000-0000-4000-8000-000000000000",
        }),
    ));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("approval_required"));
    Ok(())
}

#[test]
fn test_dispatch_invoke_runtime_token_is_not_the_approval_secret()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(
        &session,
        json!({
            "method": "get_window_state",
            "approval_token": TOKEN_TEXT,
        }),
    ));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("approval_required"));
    Ok(())
}

#[test]
fn test_dispatch_invoke_wrong_length_approval_token_is_not_echoed()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(
        &session,
        json!({
            "method": "get_window_state",
            "approval_token": "short-token",
        }),
    ));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;
    let text = reply.to_string();

    // Assert
    assert_eq!(reply["error_code"], json!("approval_required"));
    assert!(!text.contains("short-token"));
    assert!(!text.contains(APPROVAL_TEXT));
    assert!(!text.contains(TOKEN_TEXT));
    Ok(())
}

#[test]
fn test_dispatch_invoke_get_window_state_with_approval_secret_is_admitted()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(
        &session,
        json!({"method": "get_window_state"}),
    ));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_ne!(reply["error_code"], json!("approval_required"));
    assert!(reply.get("value").is_some());
    Ok(())
}

#[test]
fn test_dispatch_invoke_with_policy_disabled_allows_get_window_state_without_token()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticate(session().with_approval_policy(ApprovalPolicy::new(false)))?;
    let body = body_of(&without(
        invoke_value(&session, json!({"method": "get_window_state"})),
        "approval_token",
    ));

    // Act
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_ne!(reply["error_code"], json!("approval_required"));
    assert!(reply.get("value").is_some());
    Ok(())
}

fn admin_state() -> EngineState {
    EngineState {
        peer_tier: PeerTier::Admin,
        ..Default::default()
    }
}

fn admin_request_body(session: &Session, id: u64, op: &str, extra: Value) -> Vec<u8> {
    let value = merged(
        json!({
            "type": "admin",
            "id": id,
            "admin_version": 1,
            "op": op,
            "session_id": session.session_id(),
            "args": {},
        }),
        extra,
    );
    body_of(&value)
}

#[test]
fn test_dispatch_authenticated_admin_status_get_reports_platform_permissions()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = admin_state();
    let body = admin_request_body(&session, 21, "status.get", json!({}));
    let apps = TestPlatform::new();

    // Act
    let outcome = handle_with_state(&mut session, &body, &apps, &mut state);
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply["value"]["ok"], json!(true));
    assert_eq!(
        reply["value"]["runtime_version"],
        json!(env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(reply["value"]["status"], json!("disabled"));
    assert_eq!(
        reply["value"]["permissions"],
        json!({
            "state": "available",
            "accessibility": true,
            "screen_recording": true,
            "input_monitoring": "not_required",
            "full_disk_access": "unknown",
        })
    );
    assert_eq!(
        reply["value"]["desktop_access"],
        json!({"state": "unknown"})
    );
    assert_eq!(reply["value"]["agents"], json!({"state": "unknown"}));
    assert_eq!(reply["value"]["recording"], json!({"state": "idle"}));
    assert_eq!(reply["value"]["update"], json!({"state": "unknown"}));
    assert!(!outcome.close);
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_status_get_without_permission_seam_reports_unavailable()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = admin_state();
    let body = admin_request_body(&session, 22, "status.get", json!({}));
    let apps = MockProcessAndWindows::new();

    // Act
    let outcome = handle_with_state(&mut session, &body, &apps, &mut state);
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(
        reply["value"]["permissions"],
        json!({"state": "unavailable"})
    );
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_unlanded_op_returns_typed_unavailable()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = admin_state();
    let body = admin_request_body(
        &session,
        23,
        "recording.start",
        json!({"args": {"consent": true}}),
    );

    // Act
    let outcome = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["value"]["ok"], json!(false));
    assert_eq!(reply["value"]["op"], json!("recording.start"));
    assert_eq!(reply["value"]["state"], json!("unavailable"));
    assert_eq!(reply["value"]["reason"], json!("not_implemented"));
    assert_eq!(reply.get("error_code"), None);
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_settings_without_state_root_returns_typed_unavailable()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = admin_state();
    let body = admin_request_body(&session, 24, "settings.get", json!({}));

    // Act
    let outcome = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["value"]["op"], json!("settings.get"));
    assert_eq!(reply["value"]["state"], json!("unavailable"));
    assert_eq!(reply["value"]["reason"], json!("not_implemented"));
    assert_eq!(reply.get("error_code"), None);
    assert_eq!(
        reply.get("error"),
        Some(&json!("settings.get is not implemented in this runtime"))
    );
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_tool_tier_refuses_status_get_without_args()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = EngineState::default();
    let body = body_of(&json!({
        "type": "admin",
        "id": 25,
        "admin_version": 1,
        "op": "status.get",
        "session_id": session.session_id(),
    }));

    // Act
    let outcome = handle_with_state(&mut session, &body, &TestPlatform::new(), &mut state);
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(
        reply["error"],
        json!("admin requests require an admin-tier peer")
    );
    assert!(!outcome.close);
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_tool_tier_refuses_preview_get_before_args_validation()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = EngineState::default();
    let body = admin_request_body(
        &session,
        26,
        "preview.get",
        json!({"args": {"session_id": 7}}),
    );

    // Act
    let outcome = handle_with_state(&mut session, &body, &TestPlatform::new(), &mut state);
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(
        reply["error"],
        json!("admin requests require an admin-tier peer")
    );
    Ok(())
}

#[test]
fn test_dispatch_authenticated_admin_tool_tier_refuses_settings_op()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = EngineState::default();
    let body = admin_request_body(&session, 27, "settings.get", json!({}));

    // Act
    let outcome = handle_with_state(&mut session, &body, &TestPlatform::new(), &mut state);
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(
        reply["error"],
        json!("admin requests require an admin-tier peer")
    );
    Ok(())
}

#[test]
fn test_dispatch_admin_status_get_reports_shared_watchdog_status()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let shared = cu_service::watchdog::SharedWatchdogStatus::new(
        cu_service::watchdog::WatchdogStatus::Rebinding,
    );
    let mut state = EngineState {
        peer_tier: PeerTier::Admin,
        ..Default::default()
    }
    .with_watchdog(Some(shared));
    let body = admin_request_body(&session, 28, "status.get", json!({}));

    // Act
    let outcome = handle_with_state(&mut session, &body, &TestPlatform::new(), &mut state);
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply["value"]["status"], json!("rebinding"));
    Ok(())
}

fn desktop_access_root_state(root: &Path) -> EngineState {
    EngineState::default().with_state_root(root.to_path_buf())
}

fn write_desktop_access_file(root: &Path, enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
    let path = root.join(cu_core::access::DESKTOP_ACCESS_FILE);
    cu_core::access::atomic_write_json(
        &path,
        &cu_core::access::DesktopAccessFile {
            version: cu_core::access::DESKTOP_ACCESS_VERSION,
            enabled,
            updated_at: 1,
        },
    )?;
    Ok(())
}

#[test]
fn test_dispatch_desktop_access_gate_refuses_desktop_tool_when_disabled()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let mut session = authenticated()?;
    let mut state = desktop_access_root_state(root.path());
    write_desktop_access_file(root.path(), false)?;
    let body = body_of(&invoke_value(&session, json!({"method": "click"})));

    // Act
    let outcome = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(
        reply,
        json!({
            "id": 7,
            "ok": false,
            "error_code": "desktop_access_denied",
            "error": "desktop access is off; turn it on in Computer apps and try again",
        })
    );
    assert!(!outcome.close);
    Ok(())
}

#[test]
fn test_dispatch_desktop_access_gate_releases_request_id_on_denial()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let mut session = authenticated()?;
    let mut state = desktop_access_root_state(root.path());
    write_desktop_access_file(root.path(), false)?;
    let body = body_of(&invoke_value(&session, json!({"method": "click"})));

    // Act
    let first = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let first_reply = parse(&first)?;
    let second = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let second_reply = parse(&second)?;

    // Assert
    assert_eq!(first_reply["error_code"], json!("desktop_access_denied"));
    assert_eq!(second_reply["error_code"], json!("desktop_access_denied"));
    assert_eq!(second_reply["ok"], json!(false));
    Ok(())
}

#[test]
fn test_dispatch_desktop_access_gate_allows_observation_tool_when_disabled()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let mut session = authenticated()?;
    let mut state = desktop_access_root_state(root.path());
    write_desktop_access_file(root.path(), false)?;
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(false))
        .times(1)
        .returning(|_| Ok(vec![entry()]));
    let body = body_of(&invoke_value(&session, json!({"method": "list_apps"})));

    // Act
    let outcome = handle_with_state(&mut session, &body, &apps, &mut state);
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply.get("error_code"), None);
    assert_eq!(reply["value"]["apps"][0]["name"], json!("Ada"));
    Ok(())
}

#[test]
fn test_dispatch_desktop_access_gate_allows_desktop_tool_when_enabled()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let mut session = authenticated()?;
    let mut state = desktop_access_root_state(root.path());
    write_desktop_access_file(root.path(), true)?;
    let body = body_of(&invoke_value(&session, json!({"method": "click"})));

    // Act
    let outcome = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply.get("error_code"), None);
    assert_eq!(reply["id"], json!(7));
    assert!(matches!(reply.get("value"), Some(Value::Object(_))));
    Ok(())
}

#[test]
fn test_dispatch_desktop_access_gate_allows_desktop_tool_when_file_absent()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let mut session = authenticated()?;
    let mut state = desktop_access_root_state(root.path());
    let body = body_of(&invoke_value(&session, json!({"method": "click"})));

    // Act
    let outcome = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply.get("error_code"), None);
    assert_eq!(reply["id"], json!(7));
    assert!(matches!(reply.get("value"), Some(Value::Object(_))));
    Ok(())
}

#[test]
fn test_dispatch_desktop_access_gate_refuses_desktop_tool_on_malformed_file()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let mut session = authenticated()?;
    let mut state = desktop_access_root_state(root.path());
    std::fs::write(
        root.path().join(cu_core::access::DESKTOP_ACCESS_FILE),
        b"{not json",
    )?;
    let body = body_of(&invoke_value(&session, json!({"method": "click"})));

    // Act
    let outcome = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("desktop_access_denied"));
    assert_eq!(reply["ok"], json!(false));
    Ok(())
}

#[test]
fn test_dispatch_desktop_access_gate_without_state_root_allows_desktop_tool()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = EngineState::default();
    let body = body_of(&invoke_value(&session, json!({"method": "click"})));

    // Act
    let outcome = handle_with_state(
        &mut session,
        &body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply.get("error_code"), None);
    assert_eq!(reply["id"], json!(7));
    assert!(matches!(reply.get("value"), Some(Value::Object(_))));
    Ok(())
}

#[test]
fn test_dispatch_admin_desktop_access_set_persists_for_the_gate()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let mut session = authenticated()?;
    let mut state = admin_state().with_state_root(root.path().to_path_buf());
    let set_body = admin_request_body(
        &session,
        29,
        "desktop_access.set",
        json!({"args": {"enabled": false}}),
    );

    // Act
    let set_outcome = handle_with_state(
        &mut session,
        &set_body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let set_reply = parse(&set_outcome)?;
    let status_body = admin_request_body(&session, 30, "status.get", json!({}));
    let status_outcome = handle_with_state(
        &mut session,
        &status_body,
        &MockProcessAndWindows::new(),
        &mut state,
    );
    let status_reply = parse(&status_outcome)?;

    // Assert
    assert_eq!(set_reply["ok"], json!(true));
    assert_eq!(set_reply["value"], json!({"ok": true, "enabled": false}));
    assert_eq!(
        status_reply["value"]["desktop_access"],
        json!({"state": "available", "enabled": false})
    );
    Ok(())
}

const OTHER_TASK_TEXT: &str = "0F0E0D0C-0B0A-4908-8706-050403020100";

fn list_apps_apps(times: usize) -> MockProcessAndWindows {
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(false))
        .times(times)
        .returning(|_| Ok(vec![entry()]));
    apps
}

fn authenticated_with_recording_task(task_id: &str) -> Result<Session, Box<dyn std::error::Error>> {
    let mut session = session();
    let body = hello_body(json!({"recording_task_id": task_id}));
    let outcome = handle(&mut session, &body, &MockProcessAndWindows::new());
    let reply = parse(&outcome)?;
    assert_eq!(reply["ok"], json!(true));
    Ok(session)
}

fn live_recording_state(
    temp: &tempfile::TempDir,
) -> Result<(EngineState, String), Box<dyn std::error::Error>> {
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(100));
    let coordinator = RecordingCoordinator::new(temp.path().join("recordings"), Arc::new(clock));
    let started = coordinator.start(cu_core::record::ConsentDecision::Granted, false)?;
    Ok((
        EngineState::default().with_recording(Some(coordinator)),
        started.session_id,
    ))
}

fn journal_lines(root: &Path, session_id: &str) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    let path = root
        .join("recordings")
        .join(session_id)
        .join("actions.jsonl");
    let text = std::fs::read_to_string(path)?;
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| -> Result<Value, Box<dyn std::error::Error>> {
            Ok(serde_json::from_str(line)?)
        })
        .collect()
}

#[test]
fn test_dispatch_invoke_records_attributed_action_and_repeat_returns_cache()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let (mut state, session_id) = live_recording_state(&temp)?;
    let mut session = authenticated_with_recording_task(OBSERVATION_TEXT)?;
    let apps = list_apps_apps(1);
    let body = body_of(&invoke_value(&session, json!({})));

    // Act
    let first = handle_with_state(&mut session, &body, &apps, &mut state);
    let first_reply = parse(&first)?;
    let second = handle_with_state(&mut session, &body, &apps, &mut state);
    let second_reply = parse(&second)?;
    let lines = journal_lines(temp.path(), &session_id)?;

    // Assert
    assert_eq!(first_reply["ok"], json!(true));
    assert_eq!(second_reply, first_reply);
    assert_eq!(session.actions.task_id(), Some(OBSERVATION_TEXT));
    let accepted: Vec<&Value> = lines
        .iter()
        .filter(|line| line["phase"] == json!("accepted"))
        .collect();
    assert_eq!(accepted.len(), 1);
    assert_eq!(accepted[0]["action_id"], json!("req-1"));
    assert_eq!(accepted[0]["task_id"], json!(OBSERVATION_TEXT));
    let started: Vec<&Value> = lines
        .iter()
        .filter(|line| line["phase"] == json!("started"))
        .collect();
    assert_eq!(started.len(), 1);
    assert_eq!(started[0]["task_id"], json!(OBSERVATION_TEXT));
    let finished: Vec<&Value> = lines
        .iter()
        .filter(|line| line["phase"] == json!("finished"))
        .collect();
    assert_eq!(finished.len(), 1);
    assert_eq!(finished[0]["task_id"], json!(OBSERVATION_TEXT));
    Ok(())
}

#[test]
fn test_dispatch_invoke_per_call_context_overrides_task_id()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let (mut state, session_id) = live_recording_state(&temp)?;
    let mut session = authenticated_with_recording_task(OBSERVATION_TEXT)?;
    let apps = list_apps_apps(1);
    let body = body_of(&invoke_value(
        &session,
        json!({"context": {"recording_task_id": OTHER_TASK_TEXT}}),
    ));

    // Act
    let outcome = handle_with_state(&mut session, &body, &apps, &mut state);
    let reply = parse(&outcome)?;
    let lines = journal_lines(temp.path(), &session_id)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    let accepted = lines
        .iter()
        .find(|line| line["phase"] == json!("accepted"))
        .ok_or_else(|| io::Error::other("accepted row"))?;
    assert_eq!(accepted["task_id"], json!(OTHER_TASK_TEXT));
    assert_eq!(accepted["client_task_id"], json!(OBSERVATION_TEXT));
    Ok(())
}

#[test]
fn test_dispatch_invoke_bad_context_task_id_returns_invalid_request_and_releases()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = EngineState::default();
    let apps = list_apps_apps(1);
    let bad = body_of(&invoke_value(
        &session,
        json!({"context": {"recording_task_id": "not-a-uuid"}}),
    ));

    // Act
    let outcome = handle_with_state(&mut session, &bad, &apps, &mut state);
    let reply = parse(&outcome)?;
    let retry = body_of(&invoke_value(&session, json!({})));
    let retry_outcome = handle_with_state(&mut session, &retry, &apps, &mut state);
    let retry_reply = parse(&retry_outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("recording_task_id must be a UUID"));
    assert_eq!(retry_reply["ok"], json!(true));
    Ok(())
}

#[test]
fn test_dispatch_invoke_non_object_context_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut state = EngineState::default();
    let apps = list_apps_apps(0);
    let body = body_of(&invoke_value(&session, json!({"context": 7})));

    // Act
    let outcome = handle_with_state(&mut session, &body, &apps, &mut state);
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("context must be an object"));
    Ok(())
}

#[test]
fn test_dispatch_invoke_without_task_id_does_not_cache_receipt()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let (mut state, session_id) = live_recording_state(&temp)?;
    let mut session = authenticated()?;
    let apps = list_apps_apps(2);
    let body = body_of(&invoke_value(&session, json!({})));

    // Act
    let first = handle_with_state(&mut session, &body, &apps, &mut state);
    let first_reply = parse(&first)?;
    let second = handle_with_state(&mut session, &body, &apps, &mut state);
    let second_reply = parse(&second)?;
    let lines = journal_lines(temp.path(), &session_id)?;

    // Assert
    assert_eq!(first_reply["ok"], json!(true));
    assert_eq!(second_reply["ok"], json!(true));
    assert_eq!(session.actions.cached_receipt("req-1"), None);
    let accepted: Vec<&Value> = lines
        .iter()
        .filter(|line| line["phase"] == json!("accepted"))
        .collect();
    assert_eq!(accepted.len(), 2);
    assert_eq!(accepted[0].get("task_id"), None);
    Ok(())
}

#[test]
fn test_dispatch_invoke_journal_write_failure_does_not_block_tool_call()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let (mut state, session_id) = live_recording_state(&temp)?;
    std::fs::remove_dir_all(temp.path().join("recordings").join(session_id))?;
    let mut session = authenticated_with_recording_task(OBSERVATION_TEXT)?;
    let apps = list_apps_apps(1);
    let body = body_of(&invoke_value(&session, json!({})));

    // Act
    let outcome = handle_with_state(&mut session, &body, &apps, &mut state);
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert!(reply.get("value").is_some());
    Ok(())
}

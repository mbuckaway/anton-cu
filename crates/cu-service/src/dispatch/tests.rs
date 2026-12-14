// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the handshake, the invoke admission and `list_apps`.

use std::collections::BTreeSet;
use std::io;

use cu_core::platform::{AppEntry, MockAppLister, PlatformError};
use serde_json::{Map, Value, json};

use super::{METHODS, Outcome, PROTOCOL, Session, capabilities, handle};
use crate::server::ServerInfo;

const TOKEN_TEXT: &str = "01234567-89ab-cdef-0123-456789abcdef";
const OBSERVATION_TEXT: &str = "8421F7FB-16EA-4E68-81F9-ED13EFBE45A1";

fn token() -> [u8; 36] {
    TOKEN_TEXT.as_bytes().try_into().unwrap_or([0_u8; 36])
}

fn session() -> Session {
    Session::new(&token(), &ServerInfo::default())
}

fn artifact() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../artifacts/kimicu-uds-protocol.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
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

fn authenticated() -> Result<Session, Box<dyn std::error::Error>> {
    let mut session = session();
    let outcome = handle(&mut session, &hello_body(json!({})), &MockAppLister::new());
    let reply = parse(&outcome)?;
    assert_eq!(reply["ok"], json!(true));
    Ok(session)
}

fn invoke_value(session: &Session, extra: Value) -> Value {
    merged(
        json!({
            "type": "invoke",
            "id": 7,
            "request_id": "req-1",
            "session_id": session.session_id(),
            "method": "list_apps",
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
    apps: &MockAppLister,
) -> Result<Value, Box<dyn std::error::Error>> {
    let body = body_of(&invoke_value(session, extra));
    let outcome = handle(session, &body, apps);
    parse(&outcome)
}

fn hello_failure(extra: Value) -> Result<(Value, bool), Box<dyn std::error::Error>> {
    let mut session = session();
    let outcome = handle(&mut session, &hello_body(extra), &MockAppLister::new());
    Ok((parse(&outcome)?, outcome.close))
}

#[test]
fn test_dispatch_methods_match_artifact_in_enum_order() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let artifact = artifact()?;
    let expected = artifact["methodsInEnumOrder"]
        .as_array()
        .ok_or_else(|| io::Error::other("methodsInEnumOrder"))?
        .clone();

    // Act
    let actual: Vec<Value> = METHODS.iter().map(|name| json!(name)).collect();

    // Assert
    assert_eq!(METHODS.len(), 21);
    assert_eq!(Value::Array(actual), Value::Array(expected));
    Ok(())
}

#[test]
fn test_dispatch_capabilities_match_artifact_keys_and_values()
-> Result<(), Box<dyn std::error::Error>> {
    // Act
    let value = serde_json::to_value(capabilities())?;

    // Assert
    assert_eq!(value.as_object().map(Map::len), Some(14));
    assert_eq!(value["state_diff"], json!(true));
    assert_eq!(value["attachments"], json!(true));
    assert_eq!(value["moves_real_pointer"], json!(false));
    assert_eq!(value["observation_contexts"], json!(true));
    assert_eq!(value["snapshot_binding"], json!(true));
    assert_eq!(value["foreground_fallback_supported"], json!(true));
    assert_eq!(value["supports_cancellation"], json!(true));
    assert_eq!(value["requires_approval_token"], json!(false));
    assert_eq!(value["supports_audio_recording"], json!(false));
    assert_eq!(value["supports_window_objects"], json!(true));
    assert_eq!(value["supports_app_policy"], json!(false));
    assert_eq!(value["supports_plain_text_paste"], json!(true));
    assert_eq!(value["supports_rich_paste"], json!(true));
    assert_eq!(value["context_menu_handoff"], json!(true));
    Ok(())
}

#[test]
fn test_dispatch_hello_reply_shape() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let artifact = artifact()?;
    let mut session = session();

    // Act
    let outcome = handle(&mut session, &hello_body(json!({})), &MockAppLister::new());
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
    assert_eq!(reply["methods"], artifact["methodsInEnumOrder"]);
    assert_eq!(reply["capabilities"].as_object().map(Map::len), Some(14));
    assert!(session.is_authenticated(), "the gate admits the session");
    Ok(())
}

#[test]
fn test_dispatch_hello_without_id_returns_null_id() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let body = body_of(&without(hello_value(json!({})), "id"));
    let mut session = session();

    // Act
    let outcome = handle(&mut session, &body, &MockAppLister::new());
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
    let outcome = handle(&mut session, &body, &MockAppLister::new());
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
    let outcome = handle(&mut session, &body, &MockAppLister::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert!(session.is_authenticated(), "the session is authenticated");
    Ok(())
}

#[test]
fn test_dispatch_hello_wrong_protocol_returns_unauthorized()
-> Result<(), Box<dyn std::error::Error>> {
    // Act
    let (reply, closed) = hello_failure(json!({"protocol": "KimiCU-UDS-1"}))?;

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert!(closed, "a failed gate closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_hello_missing_protocol_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();
    let body = body_of(&without(hello_value(json!({})), "protocol"));

    // Act
    let outcome = handle(&mut session, &body, &MockAppLister::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert!(outcome.close, "a failed gate closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_hello_wrong_version_returns_unauthorized() -> Result<(), Box<dyn std::error::Error>>
{
    // Act
    let (reply, closed) = hello_failure(json!({"versions": [2]}))?;

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert!(closed, "a failed gate closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_hello_versions_not_an_array_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Act
    let (reply, closed) = hello_failure(json!({"versions": 1}))?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert!(closed, "a failed gate closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_hello_wrong_token_returns_unauthorized() -> Result<(), Box<dyn std::error::Error>>
{
    // Act
    let (reply, closed) = hello_failure(json!({"token": "not-the-token"}))?;

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert!(closed, "a failed gate closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_hello_missing_token_returns_unauthorized() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let mut session = session();
    let body = body_of(&without(hello_value(json!({})), "token"));

    // Act
    let outcome = handle(&mut session, &body, &MockAppLister::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert!(outcome.close, "a failed gate closes the connection");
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
    let outcome = handle(&mut session, &hello_body(json!({})), &MockAppLister::new());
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
    let outcome = handle(&mut session, b"not json", &MockAppLister::new());

    // Assert
    assert_eq!(outcome.reply, None);
    assert!(outcome.close);
}

#[test]
fn test_dispatch_non_object_body_closes_without_reply() {
    // Arrange
    let mut session = session();

    // Act
    let outcome = handle(&mut session, b"[]", &MockAppLister::new());

    // Assert
    assert_eq!(outcome.reply, None);
    assert!(outcome.close);
}

#[test]
fn test_dispatch_missing_type_closes_without_reply() {
    // Arrange
    let mut session = session();

    // Act
    let outcome = handle(&mut session, br#"{"id":1}"#, &MockAppLister::new());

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
        br#"{"type":"admin","id":3}"#,
        &MockAppLister::new(),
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
    let outcome = handle(&mut session, &body, &MockAppLister::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(reply["error"], json!("hello required"));
    assert!(outcome.close, "a pre-auth non-hello closes the connection");
    Ok(())
}

#[test]
fn test_dispatch_post_auth_cancel_returns_invalid_request() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let mut session = authenticated()?;

    // Act
    let outcome = handle(
        &mut session,
        br#"{"type":"cancel","id":1}"#,
        &MockAppLister::new(),
    );
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(
        reply["error"],
        json!("message type not implemented in Anton-CU RE1: cancel")
    );
    assert!(
        !outcome.close,
        "an unimplemented message type keeps the session"
    );
    Ok(())
}

#[test]
fn test_dispatch_invoke_empty_request_id_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(&session, json!({"request_id": ""})));

    // Act
    let outcome = handle(&mut session, &body, &MockAppLister::new());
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
    let outcome = handle(&mut session, &body, &MockAppLister::new());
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
    let mut apps = MockAppLister::new();
    apps.expect_list_apps().times(0);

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
    let outcome = handle(&mut session, &body, &MockAppLister::new());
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
    let mut apps = MockAppLister::new();
    apps.expect_list_apps().times(0);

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
    let outcome = handle(&mut session, &body, &MockAppLister::new());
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
    let outcome = handle(&mut session, &body, &MockAppLister::new());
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
    let outcome = handle(&mut session, &body, &MockAppLister::new());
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
    let outcome = handle(&mut session, &body, &MockAppLister::new());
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
    let outcome = handle(&mut session, &body, &MockAppLister::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(reply["error"], json!("arguments must be an object"));
    Ok(())
}

#[test]
fn test_dispatch_unimplemented_tool_returns_exact_message() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let mut session = authenticated()?;
    let body = body_of(&invoke_value(&session, json!({"method": "click"})));

    // Act
    let outcome = handle(&mut session, &body, &MockAppLister::new());
    let reply = parse(&outcome)?;

    // Assert
    assert_eq!(reply["error_code"], json!("invalid_request"));
    assert_eq!(
        reply["error"],
        json!("tool not implemented in Anton-CU RE1: click")
    );
    assert!(!outcome.close, "an unimplemented tool keeps the session");
    Ok(())
}

#[test]
fn test_dispatch_unimplemented_tool_releases_the_request_id()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let refused = body_of(&invoke_value(&session, json!({"method": "click"})));
    let mut apps = MockAppLister::new();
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
    assert_eq!(
        first_reply["error"],
        json!("tool not implemented in Anton-CU RE1: click")
    );
    assert_eq!(second_reply["ok"], json!(true));
    Ok(())
}

#[test]
fn test_dispatch_invoke_echoes_request_and_session_ids() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let session_id = session.session_id().to_owned();
    let mut apps = MockAppLister::new();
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
fn sch01_list_apps() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut apps = MockAppLister::new();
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
    let mut apps = MockAppLister::new();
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
    let mut apps = MockAppLister::new();
    apps.expect_list_apps().times(0);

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
    let mut apps = MockAppLister::new();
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
fn res03_list_envelopes() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = authenticated()?;
    let mut apps = MockAppLister::new();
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
fn test_dispatch_pre_auth_cancel_returns_unauthorized_and_closes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut session = session();
    let body = br#"{"type":"cancel","id":1}"#;

    // Act
    let outcome = handle(&mut session, body, &MockAppLister::new());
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
    let outcome = handle(&mut session, &body, &MockAppLister::new());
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
    let outcome = handle(&mut session, &body, &MockAppLister::new());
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
    let mut apps = MockAppLister::new();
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

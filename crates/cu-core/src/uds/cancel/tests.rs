// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `cancel` message handler.

use std::time::Duration;

use serde_json::{Map, Number, Value, json};

use super::{CancelOutcome, ERROR_CANCELLED, ERROR_NOT_IN_FLIGHT, REASON_CANCELLED, cancel};
use crate::clock::MockClock;
use crate::uds::dispatch::ProtocolError;
use crate::uds::invoke::{Session, admit};
use crate::uds::json::RpcId;

const SESSION_ID: &str = "session-cancel";

fn authenticated() -> Session {
    let mut session = Session::new();
    session.authenticate(SESSION_ID.to_owned());
    session
}

fn object_of(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

fn admitted() -> Result<(Session, String), ProtocolError> {
    let mut session = authenticated();
    let object = object_of(json!({
        "type": "invoke",
        "id": 1,
        "request_id": "req-1",
        "session_id": SESSION_ID,
        "method": "list_apps",
        "arguments": {},
        "deadline_ms": 1000,
    }));
    let request = admit(&mut session, &object)?;
    Ok((session, request.request_id))
}

fn clock_at(millis: u64) -> MockClock {
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(millis));
    clock
}

fn clock_unused() -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    clock
}

fn cancel_object(request_id: Value, session_id: Value) -> Map<String, Value> {
    object_of(json!({
        "type": "cancel",
        "id": 7,
        "request_id": request_id,
        "session_id": session_id,
    }))
}

fn keys_of(value: &Value) -> Vec<String> {
    let mut names: Vec<String> = value
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default();
    names.sort();
    names
}

fn cancelled_parts(
    outcome: CancelOutcome,
) -> Result<(Value, Value, String), Box<dyn std::error::Error>> {
    match outcome {
        CancelOutcome::Cancelled {
            reply,
            interruption,
        } => {
            let reply: Value = serde_json::from_slice(&reply)?;
            let line: Value = serde_json::from_str(&interruption)?;
            Ok((reply, line, interruption))
        }
        CancelOutcome::NotFound(error) => Err(format!("expected cancelled, got {error:?}").into()),
    }
}

#[test]
fn test_cancel_unknown_request_returns_request_not_found() {
    // Arrange
    let mut session = authenticated();
    let clock = clock_unused();
    let object = cancel_object(json!("missing"), json!(SESSION_ID));

    // Act
    let outcome = cancel(&mut session, &RpcId::Null, &object, &clock);

    // Assert
    assert_eq!(
        outcome,
        CancelOutcome::NotFound(ProtocolError::request_not_found(ERROR_NOT_IN_FLIGHT))
    );
    assert_eq!(ERROR_NOT_IN_FLIGHT, "request is not in flight");
    assert_eq!(ERROR_NOT_IN_FLIGHT.len(), 24);
}

#[test]
fn test_cancel_error_code_and_message_match_the_not_found_contract() {
    // Arrange
    let error = ProtocolError::request_not_found(ERROR_NOT_IN_FLIGHT);

    // Assert
    assert_eq!(error.code(), "request_not_found");
    assert_eq!(error.message(), "request is not in flight");
}

#[test]
fn test_cancel_missing_request_id_returns_request_not_found() {
    // Arrange
    let mut session = authenticated();
    let clock = clock_unused();
    let object = object_of(json!({"type": "cancel", "id": 7, "session_id": SESSION_ID}));

    // Act
    let outcome = cancel(&mut session, &RpcId::Null, &object, &clock);

    // Assert
    assert_eq!(
        outcome,
        CancelOutcome::NotFound(ProtocolError::request_not_found(ERROR_NOT_IN_FLIGHT))
    );
}

#[test]
fn test_cancel_empty_request_id_returns_request_not_found() {
    // Arrange
    let mut session = authenticated();
    let clock = clock_unused();
    let object = cancel_object(json!(""), json!(SESSION_ID));

    // Act
    let outcome = cancel(&mut session, &RpcId::Null, &object, &clock);

    // Assert
    assert_eq!(
        outcome,
        CancelOutcome::NotFound(ProtocolError::request_not_found(ERROR_NOT_IN_FLIGHT))
    );
}

#[test]
fn test_cancel_non_string_request_id_returns_request_not_found() {
    // Arrange
    let mut session = authenticated();
    let clock = clock_unused();
    let object = cancel_object(json!(5), json!(SESSION_ID));

    // Act
    let outcome = cancel(&mut session, &RpcId::Null, &object, &clock);

    // Assert
    assert_eq!(
        outcome,
        CancelOutcome::NotFound(ProtocolError::request_not_found(ERROR_NOT_IN_FLIGHT))
    );
}

#[test]
fn test_cancel_missing_session_id_returns_request_not_found() {
    // Arrange
    let mut session = authenticated();
    let clock = clock_unused();
    let object = object_of(json!({"type": "cancel", "id": 7, "request_id": "req-1"}));

    // Act
    let outcome = cancel(&mut session, &RpcId::Null, &object, &clock);

    // Assert
    assert_eq!(
        outcome,
        CancelOutcome::NotFound(ProtocolError::request_not_found(ERROR_NOT_IN_FLIGHT))
    );
}

#[test]
fn test_cancel_mismatched_session_id_returns_request_not_found()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (mut session, request_id) = admitted()?;
    let clock = clock_unused();
    let object = cancel_object(json!(request_id), json!("other-session"));

    // Act
    let outcome = cancel(&mut session, &RpcId::Null, &object, &clock);

    // Assert
    assert_eq!(
        outcome,
        CancelOutcome::NotFound(ProtocolError::request_not_found(ERROR_NOT_IN_FLIGHT))
    );
    assert!(session.pending().is_in_flight("req-1"));
    Ok(())
}

#[test]
fn test_cancel_matching_in_flight_request_replies_cancelled()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (mut session, request_id) = admitted()?;
    let clock = clock_at(1234);
    let object = cancel_object(json!(request_id), json!(SESSION_ID));
    let id = RpcId::Number(Number::from(7));

    // Act
    let outcome = cancel(&mut session, &id, &object, &clock);

    // Assert
    let (reply, line, raw) = cancelled_parts(outcome)?;
    assert_eq!(
        keys_of(&reply),
        vec![
            "error".to_owned(),
            "error_code".to_owned(),
            "id".to_owned(),
            "ok".to_owned(),
            "request_id".to_owned(),
            "session_id".to_owned(),
        ]
    );
    assert_eq!(reply["id"], json!(7));
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["request_id"], json!("req-1"));
    assert_eq!(reply["session_id"], json!(SESSION_ID));
    assert_eq!(reply["error_code"], json!("cancelled"));
    assert_eq!(reply["error"], json!("runtime request cancelled"));
    assert_eq!(ERROR_CANCELLED, "runtime request cancelled");
    assert_eq!(ERROR_CANCELLED.len(), 25);
    assert_eq!(keys_of(&line).len(), 8);
    assert_eq!(line["request_id"], json!("req-1"));
    assert_eq!(line["method"], json!("list_apps"));
    assert_eq!(line["error_code"], json!("cancelled"));
    assert_eq!(line["error_code"], json!(REASON_CANCELLED));
    assert_eq!(line["stage"], json!("queue"));
    assert_eq!(line["queue_ms"], json!(0));
    assert_eq!(line["permission_ms"], json!(0));
    assert_eq!(line["ax_ms"], json!(0));
    assert_eq!(line["capture_ms"], json!(0));
    assert_eq!(raw.matches('\n').count(), 1);
    Ok(())
}

#[test]
fn test_cancel_marks_the_entry_cancelled_completed_and_stopped()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (mut session, request_id) = admitted()?;
    let clock = clock_at(1234);
    let object = cancel_object(json!(request_id), json!(SESSION_ID));

    // Act
    let outcome = cancel(&mut session, &RpcId::Null, &object, &clock);

    // Assert
    let _ = cancelled_parts(outcome)?;
    assert_eq!(session.pending().len(), 1);
    assert!(session.pending().contains("req-1"));
    assert!(!session.pending().is_in_flight("req-1"));
    assert_eq!(
        session.pending().cancelled_reason("req-1"),
        Some("cancelled")
    );
    assert_eq!(
        session
            .pending()
            .entry("req-1")
            .and_then(|entry| entry.stopped_ns()),
        Some(Duration::from_millis(1234).as_nanos())
    );
    assert!(session.pending().had_interruption());
    assert!(
        session
            .pending()
            .input_session()
            .is_request_cancelled("req-1")
    );
    Ok(())
}

#[test]
fn test_cancel_preserves_string_and_null_rpc_ids() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (mut string_session, request_id) = admitted()?;
    let mut null_session = authenticated();
    let invoke = object_of(json!({
        "type": "invoke",
        "request_id": "req-null",
        "session_id": SESSION_ID,
        "method": "list_apps",
        "arguments": {},
        "deadline_ms": 1000,
    }));
    let _request = admit(&mut null_session, &invoke)?;
    let string_clock = clock_at(10);
    let null_clock = clock_at(20);

    // Act
    let string_outcome = cancel(
        &mut string_session,
        &RpcId::String("rpc-str".to_owned()),
        &cancel_object(json!(request_id), json!(SESSION_ID)),
        &string_clock,
    );
    let null_outcome = cancel(
        &mut null_session,
        &RpcId::Null,
        &cancel_object(json!("req-null"), json!(SESSION_ID)),
        &null_clock,
    );

    // Assert
    let (string_reply, _, _) = cancelled_parts(string_outcome)?;
    let (null_reply, _, _) = cancelled_parts(null_outcome)?;
    assert_eq!(string_reply["id"], json!("rpc-str"));
    assert_eq!(null_reply.get("id"), Some(&Value::Null));
    Ok(())
}

#[test]
fn test_cancel_second_call_on_completed_request_returns_request_not_found()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (mut session, request_id) = admitted()?;
    let first_clock = clock_at(1234);
    let second_clock = clock_unused();
    let object = cancel_object(json!(request_id), json!(SESSION_ID));
    let _first = cancel(&mut session, &RpcId::Null, &object, &first_clock);

    // Act
    let second = cancel(&mut session, &RpcId::Null, &object, &second_clock);

    // Assert
    assert_eq!(
        second,
        CancelOutcome::NotFound(ProtocolError::request_not_found(ERROR_NOT_IN_FLIGHT))
    );
    assert_eq!(
        session
            .pending()
            .entry("req-1")
            .and_then(|entry| entry.stopped_ns()),
        Some(Duration::from_millis(1234).as_nanos())
    );
    Ok(())
}

#[test]
fn test_cancel_after_handler_completed_returns_request_not_found()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (mut session, _) = admitted()?;
    let clock = clock_unused();
    let object = cancel_object(json!("req-1"), json!(SESSION_ID));
    session.release("req-1");

    // Act
    let outcome = cancel(&mut session, &RpcId::Null, &object, &clock);

    // Assert
    assert_eq!(
        outcome,
        CancelOutcome::NotFound(ProtocolError::request_not_found(ERROR_NOT_IN_FLIGHT))
    );
    Ok(())
}

#[test]
fn test_cancel_unknown_leaves_the_registry_untouched() {
    // Arrange
    let mut session = authenticated();
    let clock = clock_unused();

    // Act
    let outcome = cancel(
        &mut session,
        &RpcId::Null,
        &cancel_object(json!("missing"), json!(SESSION_ID)),
        &clock,
    );

    // Assert
    assert_eq!(
        outcome,
        CancelOutcome::NotFound(ProtocolError::request_not_found(ERROR_NOT_IN_FLIGHT))
    );
    assert_eq!(session.pending().len(), 0);
    assert!(!session.pending().had_interruption());
    assert!(!session.pending().input_session().is_closed());
}

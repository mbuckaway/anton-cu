// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the deadline timer and the first-wins completion latch.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Map, Number, Value, json};

use super::{
    Deadline, DeadlineOutcome, ERROR_CODE_DEADLINE_EXCEEDED, ERROR_DEADLINE_EXCEEDED,
    ERROR_DEADLINE_EXCEEDED_LEN, REASON_DEADLINE_EXCEEDED, complete,
};
use crate::clock::MockClock;
use crate::uds::diagnostics::Diagnostics;
use crate::uds::invoke::InvokeRequest;
use crate::uds::json::RpcId;
use crate::uds::pending::Pending;

const SESSION_ID: &str = "session-deadline";

fn request(request_id: &str, method: &str, deadline_ms: i64) -> InvokeRequest {
    InvokeRequest {
        request_id: request_id.to_owned(),
        method: method.to_owned(),
        arguments: Map::new(),
        deadline_ms,
    }
}

fn pending_with(request: &InvokeRequest) -> Pending {
    let mut pending = Pending::new();
    pending.register_request(&request.request_id, &request.method);
    pending
}

fn clock_at(millis: u64) -> MockClock {
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(millis));
    clock
}

fn clock_sequence(values: Vec<u64>) -> MockClock {
    let ticks: Arc<Mutex<VecDeque<Duration>>> = Arc::new(Mutex::new(
        values.into_iter().map(Duration::from_millis).collect(),
    ));
    let calls = values_len(&ticks);
    let mut clock = MockClock::new();
    clock.expect_now().times(calls).returning(move || {
        let mut guard = match ticks.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.pop_front().unwrap_or(Duration::MAX)
    });
    clock
}

fn values_len(ticks: &Arc<Mutex<VecDeque<Duration>>>) -> usize {
    match ticks.lock() {
        Ok(guard) => guard.len(),
        Err(poisoned) => poisoned.into_inner().len(),
    }
}

fn keys_of(value: &Value) -> Vec<String> {
    let mut names: Vec<String> = value
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default();
    names.sort();
    names
}

fn expired_parts(
    outcome: DeadlineOutcome,
) -> Result<(Value, Value, String), Box<dyn std::error::Error>> {
    match outcome {
        DeadlineOutcome::Expired {
            reply,
            interruption,
        } => {
            let reply: Value = serde_json::from_slice(&reply)?;
            let line: Value = serde_json::from_str(&interruption)?;
            Ok((reply, line, interruption))
        }
        other => Err(format!("expected expired, got {other:?}").into()),
    }
}

#[test]
fn test_deadline_constants_are_exact() {
    assert_eq!(ERROR_CODE_DEADLINE_EXCEEDED, "deadline_exceeded");
    assert_eq!(ERROR_CODE_DEADLINE_EXCEEDED.len(), 17);
    assert_eq!(
        ERROR_DEADLINE_EXCEEDED,
        "runtime request deadline exceeded; if input started, re-observe before retrying"
    );
    assert_eq!(ERROR_DEADLINE_EXCEEDED.len(), ERROR_DEADLINE_EXCEEDED_LEN);
    assert_eq!(ERROR_DEADLINE_EXCEEDED_LEN, 79);
    assert_eq!(REASON_DEADLINE_EXCEEDED, "deadline_exceeded");
}

#[test]
fn test_deadline_start_one_millisecond_expires_at_one_millisecond() {
    // Arrange
    let now = Duration::from_millis(500);

    // Act
    let deadline = Deadline::start(now, 1);

    // Assert
    assert_eq!(deadline.started(), now);
    assert_eq!(deadline.expires(), Some(Duration::from_millis(501)));
}

#[test]
fn test_deadline_start_max_integer_from_zero_does_not_overflow() {
    // Act
    let deadline = Deadline::start(Duration::ZERO, i64::MAX);

    // Assert
    assert_eq!(
        deadline.expires(),
        Some(Duration::from_millis(u64::try_from(i64::MAX).unwrap_or(0)))
    );
}

#[test]
fn test_deadline_start_zero_has_no_timer() {
    // Act
    let deadline = Deadline::start(Duration::from_millis(10), 0);

    // Assert
    assert_eq!(deadline.expires(), None);
    assert!(!deadline.is_expired(Duration::MAX));
}

#[test]
fn test_deadline_start_negative_has_no_timer() {
    // Act
    let negative = Deadline::start(Duration::ZERO, -1);
    let minimum = Deadline::start(Duration::ZERO, i64::MIN);

    // Assert
    assert_eq!(negative.expires(), None);
    assert_eq!(minimum.expires(), None);
}

#[test]
fn test_deadline_start_checked_add_overflow_has_no_timer() {
    // Act
    let deadline = Deadline::start(Duration::MAX, 1);

    // Assert
    assert_eq!(deadline.expires(), None);
    assert!(!deadline.is_expired(Duration::MAX));
}

#[test]
fn test_deadline_is_expired_at_the_boundary_values() {
    // Arrange
    let deadline = Deadline::start(Duration::from_millis(100), 50);

    // Act
    let before = deadline.is_expired(Duration::from_millis(149));
    let at = deadline.is_expired(Duration::from_millis(150));
    let after = deadline.is_expired(Duration::from_millis(151));

    // Assert
    assert!(!before);
    assert!(at);
    assert!(after);
}

#[test]
fn test_deadline_expired_reads_the_injected_clock() {
    // Arrange
    let deadline = Deadline::start(Duration::from_millis(100), 50);
    let clock = clock_at(150);

    // Act
    let expired = deadline.expired(&clock);

    // Assert
    assert!(expired);
}

#[test]
fn test_deadline_complete_before_expiry_returns_not_expired_and_keeps_the_latch()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let request = request("req-1", "list_apps", 50);
    let mut pending = pending_with(&request);
    let deadline = Deadline::start(Duration::from_millis(100), request.deadline_ms);
    let clock = clock_at(149);

    // Act
    let outcome = complete(
        &mut pending,
        &RpcId::Number(Number::from(7)),
        &request,
        SESSION_ID,
        &deadline,
        &clock,
    );

    // Assert
    assert_eq!(outcome, DeadlineOutcome::NotExpired);
    assert!(pending.is_in_flight("req-1"));
    assert!(!pending.had_interruption());
    assert_eq!(pending.cancelled_reason("req-1"), None);
    Ok(())
}

#[test]
fn test_deadline_complete_at_expiry_replies_six_keys_and_the_79_byte_text()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let request = request("req-1", "list_apps", 50);
    let mut pending = pending_with(&request);
    let deadline = Deadline::start(Duration::from_millis(100), request.deadline_ms);
    let clock = clock_at(150);
    let id = RpcId::Number(Number::from(7));

    // Act
    let outcome = complete(&mut pending, &id, &request, SESSION_ID, &deadline, &clock);

    // Assert
    let (reply, line, raw) = expired_parts(outcome)?;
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
    assert_eq!(reply["error_code"], json!("deadline_exceeded"));
    assert_eq!(reply["error"], json!(ERROR_DEADLINE_EXCEEDED));
    assert_eq!(reply["error"].as_str().map(str::len), Some(79));
    assert_eq!(keys_of(&line).len(), 8);
    assert_eq!(line["request_id"], json!("req-1"));
    assert_eq!(line["method"], json!("list_apps"));
    assert_eq!(line["error_code"], json!("deadline_exceeded"));
    assert_eq!(line["stage"], json!("queue"));
    assert_eq!(line["queue_ms"], json!(0));
    assert_eq!(line["permission_ms"], json!(0));
    assert_eq!(line["ax_ms"], json!(0));
    assert_eq!(line["capture_ms"], json!(0));
    assert_eq!(raw.matches('\n').count(), 1);
    Ok(())
}

#[test]
fn test_deadline_complete_sets_the_latch_flags_and_stop_stamp_before_io()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let request = request("req-1", "list_apps", 50);
    let mut pending = pending_with(&request);
    let deadline = Deadline::start(Duration::from_millis(100), request.deadline_ms);
    let clock = clock_at(150);

    // Act
    let outcome = complete(
        &mut pending,
        &RpcId::Null,
        &request,
        SESSION_ID,
        &deadline,
        &clock,
    );

    // Assert
    let _ = expired_parts(outcome)?;
    assert_eq!(pending.len(), 1);
    assert!(pending.contains("req-1"));
    assert!(!pending.is_in_flight("req-1"));
    assert_eq!(
        pending.entry("req-1").map(|entry| entry.completed()),
        Some(true)
    );
    assert_eq!(pending.cancelled_reason("req-1"), Some("deadline_exceeded"));
    assert_eq!(
        pending.entry("req-1").and_then(|entry| entry.stopped_ns()),
        Some(Duration::from_millis(150).as_nanos())
    );
    assert!(pending.had_interruption());
    assert!(pending.input_session().is_request_cancelled("req-1"));
    Ok(())
}

#[test]
fn test_deadline_complete_preserves_string_and_null_rpc_ids()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let request = request("req-str", "list_apps", 10);
    let mut string_pending = pending_with(&request);
    let mut null_pending = pending_with(&request);
    let deadline = Deadline::start(Duration::ZERO, 10);
    let string_clock = clock_at(10);
    let null_clock = clock_at(10);

    // Act
    let string_outcome = complete(
        &mut string_pending,
        &RpcId::String("rpc-str".to_owned()),
        &request,
        SESSION_ID,
        &deadline,
        &string_clock,
    );
    let null_outcome = complete(
        &mut null_pending,
        &RpcId::Null,
        &request,
        SESSION_ID,
        &deadline,
        &null_clock,
    );

    // Assert
    let (string_reply, _, _) = expired_parts(string_outcome)?;
    let (null_reply, _, _) = expired_parts(null_outcome)?;
    assert_eq!(string_reply["id"], json!("rpc-str"));
    assert_eq!(null_reply.get("id"), Some(&Value::Null));
    Ok(())
}

#[test]
fn test_deadline_complete_twice_fires_once_and_keeps_the_first_stop_stamp()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let request = request("req-1", "list_apps", 50);
    let mut pending = pending_with(&request);
    let deadline = Deadline::start(Duration::from_millis(100), 50);
    let clock = clock_sequence(vec![150, 900]);
    let first = complete(
        &mut pending,
        &RpcId::Null,
        &request,
        SESSION_ID,
        &deadline,
        &clock,
    );
    let _ = expired_parts(first)?;

    // Act
    let second = complete(
        &mut pending,
        &RpcId::Null,
        &request,
        SESSION_ID,
        &deadline,
        &clock,
    );

    // Assert
    assert_eq!(second, DeadlineOutcome::AlreadyCompleted);
    assert_eq!(
        pending.entry("req-1").and_then(|entry| entry.stopped_ns()),
        Some(Duration::from_millis(150).as_nanos())
    );
    assert_eq!(pending.len(), 1);
    Ok(())
}

#[test]
fn test_deadline_complete_after_a_handler_reply_returns_already_completed()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let request = request("req-1", "list_apps", 50);
    let mut pending = pending_with(&request);
    let deadline = Deadline::start(Duration::from_millis(100), 50);
    let clock = clock_at(150);
    assert!(pending.try_complete("req-1"));

    // Act
    let outcome = complete(
        &mut pending,
        &RpcId::Null,
        &request,
        SESSION_ID,
        &deadline,
        &clock,
    );

    // Assert
    assert_eq!(outcome, DeadlineOutcome::AlreadyCompleted);
    assert!(!pending.had_interruption());
    assert_eq!(pending.cancelled_reason("req-1"), None);
    Ok(())
}

#[test]
fn test_deadline_late_handler_result_is_dropped_after_expiry()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let request = request("req-1", "list_apps", 50);
    let mut pending = pending_with(&request);
    let deadline = Deadline::start(Duration::from_millis(100), 50);
    let clock = clock_at(150);
    let outcome = complete(
        &mut pending,
        &RpcId::Null,
        &request,
        SESSION_ID,
        &deadline,
        &clock,
    );
    let _ = expired_parts(outcome)?;

    // Act
    let claimed = pending.try_complete("req-1");

    // Assert
    assert!(!claimed);
    Ok(())
}

#[test]
fn test_deadline_complete_after_cancel_returns_already_completed()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let request = request("req-1", "list_apps", 50);
    let mut pending = pending_with(&request);
    let _cancelled = pending.interrupt("req-1", "cancelled", Duration::from_millis(120));
    let deadline = Deadline::start(Duration::ZERO, 50);
    let clock = clock_at(150);

    // Act
    let outcome = complete(
        &mut pending,
        &RpcId::Null,
        &request,
        SESSION_ID,
        &deadline,
        &clock,
    );

    // Assert
    assert_eq!(outcome, DeadlineOutcome::AlreadyCompleted);
    assert_eq!(
        pending.entry("req-1").and_then(|entry| entry.stopped_ns()),
        Some(Duration::from_millis(120).as_nanos())
    );
    assert_eq!(pending.cancelled_reason("req-1"), Some("cancelled"));
    Ok(())
}

#[test]
fn test_deadline_complete_unknown_request_returns_already_completed() {
    // Arrange
    let request = request("req-missing", "list_apps", 50);
    let mut pending = Pending::new();
    let deadline = Deadline::start(Duration::ZERO, 50);
    let clock = clock_at(150);

    // Act
    let outcome = complete(
        &mut pending,
        &RpcId::Null,
        &request,
        SESSION_ID,
        &deadline,
        &clock,
    );

    // Assert
    assert_eq!(outcome, DeadlineOutcome::AlreadyCompleted);
}

#[test]
fn test_deadline_complete_uses_the_default_diagnostics_snapshot()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let request = request("req-1", "list_apps", 50);
    let mut pending = pending_with(&request);
    let deadline = Deadline::start(Duration::ZERO, 50);
    let clock = clock_at(50);

    // Act
    let outcome = complete(
        &mut pending,
        &RpcId::Null,
        &request,
        SESSION_ID,
        &deadline,
        &clock,
    );

    // Assert
    let (_, line, _) = expired_parts(outcome)?;
    assert_eq!(
        line,
        json!({
            "request_id": "req-1",
            "method": "list_apps",
            "error_code": "deadline_exceeded",
            "stage": "queue",
            "queue_ms": 0,
            "permission_ms": 0,
            "ax_ms": 0,
            "capture_ms": 0,
        })
    );
    assert_eq!(Diagnostics::default().stage, "queue");
    Ok(())
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the invoke admission gate order.

use std::cell::RefCell;

use serde_json::{Map, Value, json};

use super::{
    InvokeRequest, Session, admit, admit_with, check_deadline, check_session_id,
    is_supported_method, method_tag, read_request_id,
};
use crate::tools::registry::UNKNOWN_TOOL_SENTINEL;
use crate::uds::dispatch::{
    ERROR_APPROVAL, ERROR_ARGUMENTS, ERROR_DEADLINE, ERROR_DUPLICATE, ERROR_METHOD,
    ERROR_REQUEST_ID, ERROR_SESSION, ProtocolError,
};

const SESSION_ID: &str = "session-1";

fn authenticated() -> Session {
    let mut session = Session::new();
    session.authenticate(SESSION_ID.to_owned());
    session
}

fn merged(base: Value, extra: Value) -> Value {
    let mut base = base;
    let patch = extra.as_object().cloned().unwrap_or_default();
    if let Some(object) = base.as_object_mut() {
        object.extend(patch);
    }
    base
}

fn without(mut value: Value, key: &str) -> Value {
    if let Some(object) = value.as_object_mut() {
        object.remove(key);
    }
    value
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

fn object_of(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

fn request(session: &Session, extra: Value) -> Map<String, Value> {
    object_of(invoke_value(session, extra))
}

#[test]
fn test_invoke_session_new_is_unauthenticated() {
    // Act
    let session = Session::new();

    // Assert
    assert!(!session.is_authenticated());
    assert_eq!(session.session_id(), "");
    assert_eq!(session.pending().len(), 0);
}

#[test]
fn test_invoke_session_authenticate_sets_flag_and_id() {
    // Arrange
    let mut session = Session::new();

    // Act
    session.authenticate(SESSION_ID.to_owned());

    // Assert
    assert!(session.is_authenticated());
    assert_eq!(session.session_id(), SESSION_ID);
}

#[test]
fn test_invoke_session_reserve_rejects_duplicate_and_release_reuses() {
    // Arrange
    let mut session = authenticated();

    // Act
    let first = session.reserve("req-1");
    let second = session.reserve("req-1");
    session.release("req-1");
    let third = session.reserve("req-1");

    // Assert
    assert!(first);
    assert!(!second);
    assert!(third);
}

#[test]
fn test_invoke_method_tag_maps_list_apps_to_tag_zero() {
    // Act
    let tag = method_tag("list_apps");

    // Assert
    assert_eq!(tag, 0);
    assert!(is_supported_method("list_apps"));
}

#[test]
fn test_invoke_method_tag_maps_last_method_to_tag_twenty() {
    // Act
    let tag = method_tag("unsubscribe_system_state");

    // Assert
    assert_eq!(tag, 20);
}

#[test]
fn test_invoke_method_tag_returns_sentinel_for_unknown_method() {
    // Act
    let tag = method_tag("bogus");

    // Assert
    assert_eq!(tag, UNKNOWN_TOOL_SENTINEL);
    assert_eq!(tag, 0x15);
    assert!(!is_supported_method("bogus"));
}

#[test]
fn test_invoke_method_tag_maps_debug_tap_to_tag_seventeen() {
    // Act
    let tag = method_tag("debug_tap");

    // Assert
    assert_eq!(tag, 17);
    assert!(is_supported_method("debug_tap"));
}

#[test]
fn test_invoke_read_request_id_returns_the_string() {
    // Arrange
    let object = object_of(json!({"request_id": "req-9"}));

    // Act
    let result = read_request_id(&object);

    // Assert
    assert_eq!(result, Ok("req-9".to_owned()));
}

#[test]
fn test_invoke_read_request_id_rejects_empty_string() {
    // Arrange
    let object = object_of(json!({"request_id": ""}));

    // Act
    let result = read_request_id(&object);

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_REQUEST_ID))
    );
}

#[test]
fn test_invoke_read_request_id_rejects_missing_field() {
    // Arrange
    let object = object_of(json!({}));

    // Act
    let result = read_request_id(&object);

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_REQUEST_ID))
    );
}

#[test]
fn test_invoke_read_request_id_rejects_non_string_field() {
    // Arrange
    let object = object_of(json!({"request_id": 5}));

    // Act
    let result = read_request_id(&object);

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_REQUEST_ID))
    );
}

#[test]
fn test_invoke_check_session_id_accepts_the_matching_session() {
    // Arrange
    let object = object_of(json!({"session_id": SESSION_ID}));

    // Act
    let result = check_session_id(SESSION_ID, &object);

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn test_invoke_check_session_id_rejects_a_mismatched_session() {
    // Arrange
    let object = object_of(json!({"session_id": "other"}));

    // Act
    let result = check_session_id(SESSION_ID, &object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_SESSION)));
}

#[test]
fn test_invoke_check_session_id_rejects_an_empty_or_missing_session() {
    // Arrange
    let object = object_of(json!({"session_id": ""}));

    // Act
    let result = check_session_id(SESSION_ID, &object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_SESSION)));
}

#[test]
fn test_invoke_check_session_id_rejects_a_non_string_session() {
    // Arrange
    let object = object_of(json!({"session_id": 5}));

    // Act
    let result = check_session_id(SESSION_ID, &object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_SESSION)));
}

#[test]
fn test_invoke_check_deadline_accepts_one_millisecond() {
    // Arrange
    let object = object_of(json!({"deadline_ms": 1}));

    // Act
    let result = check_deadline(&object);

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn test_invoke_check_deadline_accepts_the_max_integer() {
    // Arrange
    let object = object_of(json!({"deadline_ms": i64::MAX}));

    // Act
    let result = check_deadline(&object);

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn test_invoke_check_deadline_rejects_zero() {
    // Arrange
    let object = object_of(json!({"deadline_ms": 0}));

    // Act
    let result = check_deadline(&object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_DEADLINE)));
}

#[test]
fn test_invoke_check_deadline_rejects_minus_one() {
    // Arrange
    let object = object_of(json!({"deadline_ms": -1}));

    // Act
    let result = check_deadline(&object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_DEADLINE)));
}

#[test]
fn test_invoke_check_deadline_rejects_the_min_integer() {
    // Arrange
    let object = object_of(json!({"deadline_ms": i64::MIN}));

    // Act
    let result = check_deadline(&object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_DEADLINE)));
}

#[test]
fn test_invoke_check_deadline_rejects_a_missing_field() {
    // Arrange
    let object = object_of(json!({}));

    // Act
    let result = check_deadline(&object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_DEADLINE)));
}

#[test]
fn test_invoke_check_deadline_rejects_a_string() {
    // Arrange
    let object = object_of(json!({"deadline_ms": "1000"}));

    // Act
    let result = check_deadline(&object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_DEADLINE)));
}

#[test]
fn test_invoke_check_deadline_rejects_a_float() {
    // Arrange
    let object = object_of(json!({"deadline_ms": 1.5}));

    // Act
    let result = check_deadline(&object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_DEADLINE)));
}

#[test]
fn test_invoke_admit_valid_request_returns_the_request_and_registers_pending() {
    // Arrange
    let mut session = authenticated();
    let object = request(&session, json!({"arguments": {"running_only": true}}));

    // Act
    let result = admit(&mut session, &object);

    // Assert
    assert_eq!(
        result,
        Ok(InvokeRequest {
            request_id: "req-1".to_owned(),
            method: "list_apps".to_owned(),
            arguments: object_of(json!({"running_only": true})),
            deadline_ms: 1000,
        })
    );
    assert!(session.pending().is_in_flight("req-1"));
}

#[test]
fn test_invoke_admit_records_the_method_on_the_pending_entry() {
    // Arrange
    let mut session = authenticated();
    let object = request(&session, json!({"method": "get_app_state"}));

    // Act
    let result = admit(&mut session, &object);

    // Assert
    assert_eq!(
        result
            .as_ref()
            .map(|request| (request.request_id.as_str(), request.method.as_str())),
        Ok(("req-1", "get_app_state"))
    );
    assert_eq!(
        session.pending().entry("req-1").map(|entry| entry.method()),
        Some("get_app_state")
    );
}

#[test]
fn test_invoke_admit_absent_arguments_defaults_to_empty_object() {
    // Arrange
    let mut session = authenticated();
    let object = object_of(without(invoke_value(&session, json!({})), "arguments"));

    // Act
    let result = admit(&mut session, &object);

    // Assert
    assert_eq!(result.map(|request| request.arguments), Ok(Map::new()));
}

#[test]
fn test_invoke_admit_empty_request_id_returns_invalid_request() {
    // Arrange
    let mut session = authenticated();
    let object = request(&session, json!({"request_id": ""}));

    // Act
    let result = admit(&mut session, &object);

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_REQUEST_ID))
    );
}

#[test]
fn test_invoke_admit_wrong_session_returns_invalid_request() {
    // Arrange
    let mut session = authenticated();
    let object = request(&session, json!({"session_id": "other"}));

    // Act
    let result = admit(&mut session, &object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_SESSION)));
}

#[test]
fn test_invoke_admit_unknown_method_returns_invalid_request() {
    // Arrange
    let mut session = authenticated();
    let object = request(&session, json!({"method": "bogus"}));

    // Act
    let result = admit(&mut session, &object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_METHOD)));
}

#[test]
fn test_invoke_admit_non_string_method_returns_invalid_request() {
    // Arrange
    let mut session = authenticated();
    let object = request(&session, json!({"method": 5}));

    // Act
    let result = admit(&mut session, &object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_METHOD)));
}

#[test]
fn test_invoke_admit_missing_method_returns_invalid_request() {
    // Arrange
    let mut session = authenticated();
    let object = object_of(without(invoke_value(&session, json!({})), "method"));

    // Act
    let result = admit(&mut session, &object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_METHOD)));
}

#[test]
fn test_invoke_admit_duplicate_request_returns_duplicate_request() {
    // Arrange
    let mut session = authenticated();
    session.reserve("req-1");
    let object = request(&session, json!({}));

    // Act
    let result = admit(&mut session, &object);

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::duplicate_request(ERROR_DUPLICATE))
    );
    assert_eq!(ERROR_DUPLICATE.len(), 31);
}

#[test]
fn test_invoke_admit_completed_entry_can_be_reused() {
    // Arrange
    let mut session = authenticated();
    session.reserve("req-1");
    session.release("req-1");
    let object = request(&session, json!({}));

    // Act
    let result = admit(&mut session, &object);

    // Assert
    assert_eq!(
        result,
        Ok(InvokeRequest {
            request_id: "req-1".to_owned(),
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: 1000,
        })
    );
    assert!(session.pending().is_in_flight("req-1"));
}

#[test]
fn test_invoke_admit_approval_rejection_returns_approval_required() {
    // Arrange
    let mut session = authenticated();
    let object = request(&session, json!({}));

    // Act
    let result = admit_with(&mut session, &object, |_, _| {
        Err(ProtocolError::approval_required(ERROR_APPROVAL))
    });

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::approval_required(ERROR_APPROVAL))
    );
    assert_eq!(ERROR_APPROVAL.len(), 36);
}

#[test]
fn test_invoke_admit_passes_method_and_token_to_the_approval_gate() {
    // Arrange
    let mut session = authenticated();
    let object = request(
        &session,
        json!({"method": "get_app_state", "approval_token": "approval-token"}),
    );
    let seen = RefCell::new((String::new(), None::<String>));

    // Act
    let result = admit_with(&mut session, &object, |method, token| {
        *seen.borrow_mut() = (method.to_owned(), token.map(str::to_owned));
        Ok(())
    });

    // Assert
    assert_eq!(
        result,
        Ok(InvokeRequest {
            request_id: "req-1".to_owned(),
            method: "get_app_state".to_owned(),
            arguments: Map::new(),
            deadline_ms: 1000,
        })
    );
    assert_eq!(
        seen.into_inner(),
        (
            "get_app_state".to_owned(),
            Some("approval-token".to_owned())
        )
    );
}

#[test]
fn test_invoke_admit_passes_no_token_when_absent() {
    // Arrange
    let mut session = authenticated();
    let object = request(&session, json!({}));
    let seen = RefCell::new(None::<String>);

    // Act
    let result = admit_with(&mut session, &object, |_, token| {
        *seen.borrow_mut() = token.map(str::to_owned);
        Ok(())
    });

    // Assert
    assert_eq!(
        result,
        Ok(InvokeRequest {
            request_id: "req-1".to_owned(),
            method: "list_apps".to_owned(),
            arguments: Map::new(),
            deadline_ms: 1000,
        })
    );
    assert_eq!(seen.into_inner(), None);
}

#[test]
fn test_invoke_gate_order_request_id_wins_over_session() {
    // Arrange
    let mut session = authenticated();
    let object = request(
        &session,
        json!({"request_id": "", "session_id": "other", "method": "bogus"}),
    );

    // Act
    let result = admit(&mut session, &object);

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_REQUEST_ID))
    );
}

#[test]
fn test_invoke_gate_order_session_wins_over_method() {
    // Arrange
    let mut session = authenticated();
    let object = request(
        &session,
        json!({"session_id": "other", "method": "bogus", "deadline_ms": 0}),
    );

    // Act
    let result = admit(&mut session, &object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_SESSION)));
}

#[test]
fn test_invoke_gate_order_method_wins_over_duplicate() {
    // Arrange
    let mut session = authenticated();
    session.reserve("req-1");
    let object = request(&session, json!({"method": "bogus", "deadline_ms": 0}));

    // Act
    let result = admit(&mut session, &object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_METHOD)));
}

#[test]
fn test_invoke_gate_order_duplicate_wins_over_approval() {
    // Arrange
    let mut session = authenticated();
    session.reserve("req-1");
    let object = request(&session, json!({"deadline_ms": 0, "arguments": []}));

    // Act
    let result = admit_with(&mut session, &object, |_, _| {
        Err(ProtocolError::approval_required(ERROR_APPROVAL))
    });

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::duplicate_request(ERROR_DUPLICATE))
    );
}

#[test]
fn test_invoke_gate_order_approval_wins_over_deadline() {
    // Arrange
    let mut session = authenticated();
    let object = request(&session, json!({"deadline_ms": 0, "arguments": []}));

    // Act
    let result = admit_with(&mut session, &object, |_, _| {
        Err(ProtocolError::approval_required(ERROR_APPROVAL))
    });

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::approval_required(ERROR_APPROVAL))
    );
}

#[test]
fn test_invoke_gate_order_deadline_wins_over_arguments() {
    // Arrange
    let mut session = authenticated();
    let object = request(&session, json!({"deadline_ms": 0, "arguments": []}));

    // Act
    let result = admit(&mut session, &object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_DEADLINE)));
}

#[test]
fn test_invoke_admit_arguments_not_object_returns_invalid_request() {
    // Arrange
    let mut session = authenticated();
    let object = request(&session, json!({"arguments": []}));

    // Act
    let result = admit(&mut session, &object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_ARGUMENTS)));
}

#[test]
fn test_invoke_admit_deadline_error_leaves_no_pending_entry() {
    // Arrange
    let mut session = authenticated();
    let object = request(&session, json!({"deadline_ms": 0}));

    // Act
    let result = admit(&mut session, &object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_DEADLINE)));
    assert_eq!(session.pending().len(), 0);
}

#[test]
fn test_invoke_admit_arguments_error_leaves_no_pending_entry() {
    // Arrange
    let mut session = authenticated();
    let object = request(&session, json!({"arguments": []}));

    // Act
    let result = admit(&mut session, &object);

    // Assert
    assert_eq!(result, Err(ProtocolError::invalid_request(ERROR_ARGUMENTS)));
    assert_eq!(session.pending().len(), 0);
}

#[test]
fn test_invoke_session_recording_task_id_round_trips() {
    // Arrange
    let mut session = Session::new();

    // Act
    session.set_recording_task_id(Some("task-1".to_owned()));

    // Assert
    assert_eq!(session.recording_task_id(), Some("task-1"));
}

#[test]
fn test_invoke_session_take_owned_menu_owner_moves_the_token_out() {
    // Arrange
    let mut session = Session::new();
    session.set_owned_menu_owner("token-1".to_owned());

    // Act
    let taken = session.take_owned_menu_owner();

    // Assert
    assert_eq!(taken.as_deref(), Some("token-1"));
    assert_eq!(session.owned_menu_owner(), None);
}

#[test]
fn test_invoke_session_borrowed_menu_owner_round_trips() {
    // Arrange
    let mut session = Session::new();

    // Act
    session.set_borrowed_menu_owner("token-2".to_owned());

    // Assert
    assert_eq!(session.borrowed_menu_owner(), Some("token-2"));
}

#[test]
fn test_invoke_session_owned_menu_owner_blocks_invoke() {
    // Arrange
    let mut session = Session::new();
    session.set_owned_menu_owner("token-1".to_owned());

    // Act
    let blocked = session.owner_blocked_from_invoke();

    // Assert
    assert!(blocked);
}

#[test]
fn test_invoke_session_borrowed_menu_owner_allows_invoke() {
    // Arrange
    let mut session = Session::new();
    session.set_borrowed_menu_owner("token-2".to_owned());

    // Act
    let blocked = session.owner_blocked_from_invoke();

    // Assert
    assert!(!blocked);
}

#[test]
fn test_invoke_session_finished_cell_blocks_invoke() {
    // Arrange
    let mut session = Session::new();
    session.mark_cell_finished(true);

    // Act
    let blocked = session.owner_blocked_from_invoke();

    // Assert
    assert!(blocked);
}

#[test]
fn test_invoke_session_fresh_session_allows_invoke() {
    // Arrange
    let session = Session::new();

    // Act
    let blocked = session.owner_blocked_from_invoke();

    // Assert
    assert!(!blocked);
}

#[test]
fn test_invoke_session_mark_cell_finished_records_preserve() {
    // Arrange
    let mut session = Session::new();

    // Act
    session.mark_cell_finished(true);

    // Assert
    assert!(session.cell_finished());
    assert!(session.preserve_context_menu());
}

#[test]
fn test_invoke_session_mark_cell_finished_records_cleared_menu() {
    // Arrange
    let mut session = Session::new();

    // Act
    session.mark_cell_finished(false);

    // Assert
    assert!(session.cell_finished());
    assert!(!session.preserve_context_menu());
}

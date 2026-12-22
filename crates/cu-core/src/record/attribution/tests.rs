// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for task attribution and scoped receipts (RT84).

use serde_json::json;

use super::{RecordedActionClient, ScopedReceipt, expected_session_matches};

const TASK_A: &str = "44444444-4444-4444-8444-444444444444";
const TASK_B: &str = "66666666-6666-4666-8666-666666666666";
const SESSION_A: &str = "77777777-7777-4777-8777-777777777777";
const SESSION_B: &str = "88888888-8888-4888-8888-888888888888";

#[test]
fn test_attribution_new_with_task_returns_task_id() {
    // Arrange
    let client = RecordedActionClient::new(Some(TASK_A.to_owned()));

    // Act
    let task_id = client.task_id();

    // Assert
    assert_eq!(task_id, Some(TASK_A));
    assert_eq!(client.suppressed_event_count(), 0);
    assert!(client.scoped_receipts.is_empty());
}

#[test]
fn test_attribution_new_without_task_returns_none() {
    // Arrange
    let client = RecordedActionClient::new(None);

    // Act
    let task_id = client.task_id();

    // Assert
    assert_eq!(task_id, None);
}

#[test]
fn test_attribution_set_task_id_replaces_binding() {
    // Arrange
    let mut client = RecordedActionClient::new(None);

    // Act
    client.set_task_id(Some(TASK_A.to_owned()));

    // Assert
    assert_eq!(client.task_id(), Some(TASK_A));
}

#[test]
fn test_attribution_effective_task_id_prefers_per_call_context() {
    // Arrange
    let client = RecordedActionClient::new(Some(TASK_A.to_owned()));

    // Act
    let effective = client.effective_task_id(Some(TASK_B));

    // Assert
    assert_eq!(effective, Some(TASK_B));
}

#[test]
fn test_attribution_effective_task_id_falls_back_to_binding() {
    // Arrange
    let client = RecordedActionClient::new(Some(TASK_A.to_owned()));

    // Act
    let effective = client.effective_task_id(None);

    // Assert
    assert_eq!(effective, Some(TASK_A));
}

#[test]
fn test_attribution_effective_task_id_without_context_or_binding_returns_none() {
    // Arrange
    let client = RecordedActionClient::new(None);

    // Act
    let effective = client.effective_task_id(None);

    // Assert
    assert_eq!(effective, None);
}

#[test]
fn test_attribution_cached_receipt_missing_returns_none() {
    // Arrange
    let client = RecordedActionClient::new(None);

    // Act
    let receipt = client.cached_receipt("req-1");

    // Assert
    assert_eq!(receipt, None);
}

#[test]
fn test_attribution_cache_receipt_round_trips_for_repeat_request() {
    // Arrange
    let mut client = RecordedActionClient::new(Some(TASK_A.to_owned()));
    let value = json!({"ok": true});

    // Act
    client.cache_receipt("req-1", Some(TASK_A), value.clone());
    let receipt = client.cached_receipt("req-1");

    // Assert
    assert_eq!(
        receipt,
        Some(&ScopedReceipt {
            request_id: "req-1".to_owned(),
            task_id: Some(TASK_A.to_owned()),
            value,
        })
    );
    assert_eq!(client.scoped_receipts.len(), 1);
}

#[test]
fn test_attribution_cache_receipt_same_request_replaces_prior_receipt() {
    // Arrange
    let mut client = RecordedActionClient::new(Some(TASK_A.to_owned()));
    client.cache_receipt("req-1", Some(TASK_A), json!({"ok": false}));

    // Act
    client.cache_receipt("req-1", Some(TASK_B), json!({"ok": true}));

    // Assert
    assert_eq!(client.scoped_receipts.len(), 1);
    assert_eq!(
        client
            .cached_receipt("req-1")
            .map(|receipt| receipt.value.clone()),
        Some(json!({"ok": true}))
    );
}

#[test]
fn test_attribution_accept_expected_session_mismatch_drops_and_counts() {
    // Arrange
    let mut client = RecordedActionClient::new(Some(TASK_A.to_owned()));

    // Act
    let accepted = client.accept_expected_session(SESSION_A, Some(SESSION_B));

    // Assert
    assert!(!accepted);
    assert_eq!(client.suppressed_event_count(), 1);
}

#[test]
fn test_attribution_accept_expected_session_match_accepts() {
    // Arrange
    let mut client = RecordedActionClient::new(None);

    // Act
    let accepted = client.accept_expected_session(SESSION_A, Some(SESSION_A));

    // Assert
    assert!(accepted);
    assert_eq!(client.suppressed_event_count(), 0);
}

#[test]
fn test_attribution_accept_expected_session_absent_accepts() {
    // Arrange
    let mut client = RecordedActionClient::new(None);

    // Act
    let accepted = client.accept_expected_session(SESSION_A, None);

    // Assert
    assert!(accepted);
    assert_eq!(client.suppressed_event_count(), 0);
}

#[test]
fn test_attribution_expected_session_matches_branches() {
    // Act
    let absent = expected_session_matches(SESSION_A, None);
    let matched = expected_session_matches(SESSION_A, Some(SESSION_A));
    let mismatched = expected_session_matches(SESSION_A, Some(SESSION_B));

    // Assert
    assert!(absent);
    assert!(matched);
    assert!(!mismatched);
}

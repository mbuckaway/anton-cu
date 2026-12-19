// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the pending-request registry.

use std::time::Duration;

use serde_json::json;

use super::{
    DISCONNECTED_REASON, InputSession, Interruption, Pending, PendingEntry, REASON_CANCELLED,
};
use crate::clock::MockClock;
use crate::uds::diagnostics::Diagnostics;

fn clock_at(millis: u64) -> MockClock {
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(millis));
    clock
}

#[test]
fn test_pending_new_is_empty() {
    // Act
    let pending = Pending::new();

    // Assert
    assert_eq!((pending.is_empty(), pending.len()), (true, 0));
    assert!(!pending.had_interruption());
    assert!(!pending.input_session().is_closed());
    assert_eq!(pending.input_session().cancelled_requests().len(), 0);
}

#[test]
fn test_pending_register_adds_an_in_flight_entry() {
    // Arrange
    let mut pending = Pending::new();

    // Act
    pending.register("req-1");

    // Assert
    assert!(pending.contains("req-1"));
    assert!(pending.is_in_flight("req-1"));
    assert_eq!(pending.len(), 1);
    assert_eq!(
        pending
            .entry("req-1")
            .map(|entry| (entry.request_id(), entry.completed())),
        Some(("req-1", false))
    );
    assert_eq!(pending.cancelled_reason("req-1"), None);
}

#[test]
fn test_pending_register_request_stores_the_method() {
    // Arrange
    let mut pending = Pending::new();

    // Act
    pending.register_request("req-1", "list_apps");

    // Assert
    assert_eq!(
        pending.entry("req-1").map(PendingEntry::method),
        Some("list_apps")
    );
    assert_eq!(
        pending
            .entry("req-1")
            .map(PendingEntry::diagnostics)
            .cloned(),
        Some(Diagnostics::default())
    );
    assert_eq!(
        pending.entry("req-1").and_then(PendingEntry::stopped_ns),
        None
    );
}

#[test]
fn test_pending_register_defaults_the_method_to_empty() {
    // Arrange
    let mut pending = Pending::new();

    // Act
    pending.register("req-1");

    // Assert
    assert_eq!(pending.entry("req-1").map(PendingEntry::method), Some(""));
}

#[test]
fn test_pending_register_replaces_a_completed_entry() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-1");
    pending.complete("req-1");

    // Act
    pending.register("req-1");

    // Assert
    assert!(pending.is_in_flight("req-1"));
    assert_eq!(pending.cancelled_reason("req-1"), None);
    assert_eq!(pending.len(), 1);
}

#[test]
fn test_pending_is_in_flight_returns_false_for_unknown_id() {
    // Arrange
    let pending = Pending::new();

    // Act
    let in_flight = pending.is_in_flight("missing");

    // Assert
    assert!(!in_flight);
}

#[test]
fn test_pending_complete_unknown_returns_false() {
    // Arrange
    let mut pending = Pending::new();

    // Act
    let completed = pending.complete("missing");

    // Assert
    assert!(!completed);
    assert_eq!(pending.len(), 0);
}

#[test]
fn test_pending_complete_known_marks_completed_and_keeps_the_entry() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-1");

    // Act
    let completed = pending.complete("req-1");

    // Assert
    assert!(completed);
    assert_eq!(pending.len(), 1);
    assert!(pending.contains("req-1"));
    assert!(!pending.is_in_flight("req-1"));
    assert_eq!(
        pending.entry("req-1").map(PendingEntry::completed),
        Some(true)
    );
}

#[test]
fn test_pending_complete_twice_does_not_reset_the_entry() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-1");
    pending.complete("req-1");

    // Act
    let second = pending.complete("req-1");

    // Assert
    assert!(second);
    assert_eq!(
        pending.entry("req-1").map(PendingEntry::completed),
        Some(true)
    );
    assert_eq!(pending.len(), 1);
}

#[test]
fn test_pending_entry_reports_cancellation_state() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-1");

    // Act
    pending.cancel_all();

    // Assert
    let entry = pending.entry("req-1");
    assert_eq!(entry.map(PendingEntry::is_cancelled), Some(true));
    assert_eq!(
        entry.and_then(PendingEntry::cancelled_reason),
        Some(DISCONNECTED_REASON)
    );
}

#[test]
fn test_pending_entry_accessor_returns_none_for_unknown_id() {
    // Arrange
    let pending = Pending::new();

    // Act
    let entry = pending.entry("missing");

    // Assert
    assert_eq!(entry, None);
}

#[test]
fn test_pending_cancel_all_marks_in_flight_disconnected_and_keeps_entries() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-a");
    pending.register("req-b");

    // Act
    let cancelled = pending.cancel_all();

    // Assert
    assert_eq!(cancelled, vec!["req-a".to_owned(), "req-b".to_owned()]);
    assert_eq!(pending.len(), 2);
    assert_eq!(pending.cancelled_reason("req-a"), Some("disconnected"));
    assert_eq!(pending.cancelled_reason("req-b"), Some("disconnected"));
    assert_eq!(DISCONNECTED_REASON, "disconnected");
}

#[test]
fn test_pending_cancel_all_skips_completed_entries() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-done");
    pending.register("req-live");
    pending.complete("req-done");

    // Act
    let cancelled = pending.cancel_all();

    // Assert
    assert_eq!(cancelled, vec!["req-live".to_owned()]);
    assert_eq!(pending.cancelled_reason("req-done"), None);
    assert_eq!(
        pending.entry("req-done").map(PendingEntry::completed),
        Some(true)
    );
    assert_eq!(pending.len(), 2);
}

#[test]
fn test_pending_cancel_all_is_idempotent() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-a");
    pending.cancel_all();

    // Act
    let second = pending.cancel_all();

    // Assert
    assert_eq!(second, Vec::<String>::new());
    assert_eq!(pending.cancelled_reason("req-a"), Some("disconnected"));
    assert_eq!(pending.len(), 1);
}

#[test]
fn test_pending_cancel_all_entries_returns_one_interruption_per_live_request() {
    // Arrange
    let mut pending = Pending::new();
    pending.register_request("req-a", "list_apps");
    pending.register_request("req-done", "get_app_state");
    pending.complete("req-done");

    // Act
    let interruptions = pending.cancel_all_entries();

    // Assert
    assert_eq!(
        interruptions,
        vec![Interruption {
            request_id: "req-a".to_owned(),
            method: "list_apps".to_owned(),
            reason: DISCONNECTED_REASON,
            diagnostics: Diagnostics::default(),
        }]
    );
    assert_eq!(pending.len(), 2);
    assert_eq!(pending.cancelled_reason("req-a"), Some("disconnected"));
    assert_eq!(pending.cancelled_reason("req-done"), None);
    assert!(!pending.had_interruption());
}

#[test]
fn test_pending_interrupt_marks_cancelled_completed_and_stopped() {
    // Arrange
    let mut pending = Pending::new();
    pending.register_request("req-1", "list_apps");

    // Act
    let interruption = pending.interrupt("req-1", REASON_CANCELLED, Duration::from_millis(123));

    // Assert
    assert_eq!(
        interruption,
        Some(Interruption {
            request_id: "req-1".to_owned(),
            method: "list_apps".to_owned(),
            reason: "cancelled",
            diagnostics: Diagnostics::default(),
        })
    );
    assert_eq!(pending.len(), 1);
    assert!(!pending.is_in_flight("req-1"));
    assert_eq!(
        pending.entry("req-1").map(PendingEntry::completed),
        Some(true)
    );
    assert_eq!(pending.cancelled_reason("req-1"), Some("cancelled"));
    assert_eq!(
        pending.entry("req-1").and_then(PendingEntry::stopped_ns),
        Some(Duration::from_millis(123).as_nanos())
    );
    assert!(pending.had_interruption());
    assert!(pending.input_session().is_request_cancelled("req-1"));
}

#[test]
fn test_pending_interrupt_unknown_returns_none() {
    // Arrange
    let mut pending = Pending::new();

    // Act
    let interruption = pending.interrupt("missing", REASON_CANCELLED, Duration::from_millis(1));

    // Assert
    assert_eq!(interruption, None);
    assert!(!pending.had_interruption());
    assert_eq!(pending.len(), 0);
}

#[test]
fn test_pending_interrupt_completed_returns_none() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-1");
    pending.complete("req-1");

    // Act
    let interruption = pending.interrupt("req-1", REASON_CANCELLED, Duration::from_millis(1));

    // Assert
    assert_eq!(interruption, None);
    assert!(!pending.had_interruption());
    assert_eq!(pending.cancelled_reason("req-1"), None);
}

#[test]
fn test_pending_interrupt_twice_keeps_the_first_stop_stamp() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-1");
    let first = pending.interrupt("req-1", REASON_CANCELLED, Duration::from_millis(10));
    assert_eq!(
        first
            .as_ref()
            .map(|interruption| interruption.request_id.as_str()),
        Some("req-1")
    );

    // Act
    let second = pending.interrupt("req-1", "deadline_exceeded", Duration::from_millis(99));

    // Assert
    assert_eq!(second, None);
    assert_eq!(pending.cancelled_reason("req-1"), Some("cancelled"));
    assert_eq!(
        pending.entry("req-1").and_then(PendingEntry::stopped_ns),
        Some(Duration::from_millis(10).as_nanos())
    );
}

#[test]
fn test_pending_interrupt_after_disconnect_returns_none() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-1");
    pending.cancel_all();

    // Act
    let interruption = pending.interrupt("req-1", REASON_CANCELLED, Duration::from_millis(5));

    // Assert
    assert_eq!(interruption, None);
    assert_eq!(pending.cancelled_reason("req-1"), Some("disconnected"));
    assert_eq!(
        pending.entry("req-1").and_then(PendingEntry::stopped_ns),
        None
    );
}

#[test]
fn test_pending_try_complete_claims_only_an_in_flight_entry() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-1");

    // Act
    let unknown = pending.try_complete("missing");
    let first = pending.try_complete("req-1");
    let second = pending.try_complete("req-1");

    // Assert
    assert!(!unknown);
    assert!(first);
    assert!(!second);
    assert!(!pending.is_in_flight("req-1"));
}

#[test]
fn test_pending_try_complete_rejects_a_completed_entry() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-1");
    pending.complete("req-1");

    // Act
    let claimed = pending.try_complete("req-1");

    // Assert
    assert!(!claimed);
}

#[test]
fn test_pending_try_complete_rejects_a_disconnected_entry() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-1");
    pending.cancel_all();

    // Act
    let claimed = pending.try_complete("req-1");

    // Assert
    assert!(!claimed);
    assert_eq!(
        pending.entry("req-1").map(PendingEntry::completed),
        Some(false)
    );
}

#[test]
fn test_pending_disconnect_with_clock_stamps_the_first_stop_and_skips_completed() {
    // Arrange
    let mut pending = Pending::new();
    pending.register_request("req-live", "list_apps");
    pending.register_request("req-done", "get_app_state");
    pending.complete("req-done");
    let clock = clock_at(250);

    // Act
    let interruptions = pending.disconnect_with_clock(&clock);

    // Assert
    assert_eq!(interruptions.len(), 1);
    assert_eq!(interruptions[0].request_id, "req-live");
    assert_eq!(interruptions[0].method, "list_apps");
    assert_eq!(interruptions[0].reason, "disconnected");
    assert_eq!(
        pending.entry("req-live").and_then(PendingEntry::stopped_ns),
        Some(Duration::from_millis(250).as_nanos())
    );
    assert_eq!(
        pending.entry("req-done").and_then(PendingEntry::stopped_ns),
        None
    );
    assert_eq!(pending.cancelled_reason("req-live"), Some("disconnected"));
    assert_eq!(pending.cancelled_reason("req-done"), None);
}

#[test]
fn test_pending_disconnect_with_clock_is_idempotent_and_keeps_the_stop() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-a");
    let first_clock = clock_at(250);
    let _first = pending.disconnect_with_clock(&first_clock);
    let second_clock = clock_at(900);

    // Act
    let second = pending.disconnect_with_clock(&second_clock);

    // Assert
    assert_eq!(second, Vec::<Interruption>::new());
    assert_eq!(
        pending.entry("req-a").and_then(PendingEntry::stopped_ns),
        Some(Duration::from_millis(250).as_nanos())
    );
}

#[test]
fn test_pending_interruption_line_is_the_compact_json_line() {
    // Arrange
    let interruption = Interruption {
        request_id: "req-1".to_owned(),
        method: "list_apps".to_owned(),
        reason: "disconnected",
        diagnostics: Diagnostics::default(),
    };

    // Act
    let line = interruption.line();

    // Assert
    let parsed: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
    assert_eq!(
        parsed,
        json!({
            "request_id": "req-1",
            "method": "list_apps",
            "error_code": "disconnected",
            "stage": "queue",
            "queue_ms": 0,
            "permission_ms": 0,
            "ax_ms": 0,
            "capture_ms": 0,
        })
    );
    assert_eq!(line.matches('\n').count(), 1);
}

#[test]
fn test_pending_close_input_session_is_sticky() {
    // Arrange
    let mut pending = Pending::new();

    // Act
    let first = pending.close_input_session();
    let second = pending.close_input_session();

    // Assert
    assert!(first);
    assert!(!second);
    assert!(pending.input_session().is_closed());
}

#[test]
fn test_input_session_close_is_sticky() {
    // Arrange
    let mut session = InputSession::new("input-1");

    // Act
    let first = session.close();
    let second = session.close();

    // Assert
    assert_eq!(session.id(), "input-1");
    assert!(first);
    assert!(!second);
    assert!(session.is_closed());
}

#[test]
fn test_input_session_cancel_request_is_unique_and_first_wins() {
    // Arrange
    let mut session = InputSession::new("input-1");

    // Act
    let first = session.cancel_request("req-a");
    let repeat = session.cancel_request("req-a");
    let second = session.cancel_request("req-b");

    // Assert
    assert!(first);
    assert!(!repeat);
    assert!(second);
    assert_eq!(
        session.cancelled_requests(),
        &["req-a".to_owned(), "req-b".to_owned()]
    );
    assert!(session.is_request_cancelled("req-a"));
    assert!(session.is_request_cancelled("req-b"));
    assert!(!session.is_request_cancelled("req-c"));
}

#[test]
fn test_input_session_default_is_open_with_no_cancellations() {
    // Act
    let session = InputSession::default();

    // Assert
    assert_eq!(session.id(), "");
    assert!(!session.is_closed());
    assert!(!session.is_request_cancelled("req-a"));
}

#[test]
fn test_pending_disconnect_with_clock_with_empty_registry_returns_no_lines() {
    // Arrange
    let mut pending = Pending::new();
    let clock = clock_at(10);

    // Act
    let interruptions = pending.disconnect_with_clock(&clock);

    // Assert
    assert_eq!(interruptions, Vec::<Interruption>::new());
}

#[test]
fn test_pending_clone_preserves_state() {
    // Arrange
    let mut pending = Pending::new();
    pending.register_request("req-a", "list_apps");

    // Act
    let clone = pending.clone();

    // Assert
    assert_eq!(clone, pending);
}

#[test]
fn test_pending_interrupt_with_clock_returns_none_for_unknown_without_clock() {
    // Arrange
    let mut pending = Pending::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);

    // Act
    let interruption = pending.interrupt_with_clock("missing", REASON_CANCELLED, &clock);

    // Assert
    assert_eq!(interruption, None);
    assert!(!pending.had_interruption());
}

#[test]
fn test_pending_interrupt_with_clock_returns_none_for_disconnected_without_clock() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-1");
    pending.cancel_all();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);

    // Act
    let interruption = pending.interrupt_with_clock("req-1", REASON_CANCELLED, &clock);

    // Assert
    assert_eq!(interruption, None);
    assert_eq!(pending.cancelled_reason("req-1"), Some("disconnected"));
}

#[test]
fn test_pending_interrupt_with_clock_reads_the_clock_for_a_live_entry() {
    // Arrange
    let mut pending = Pending::new();
    pending.register_request("req-1", "list_apps");
    let clock = clock_at(77);

    // Act
    let interruption = pending.interrupt_with_clock("req-1", REASON_CANCELLED, &clock);

    // Assert
    assert_eq!(
        interruption.map(|interruption| interruption.request_id),
        Some("req-1".to_owned())
    );
    assert_eq!(
        pending.entry("req-1").and_then(PendingEntry::stopped_ns),
        Some(Duration::from_millis(77).as_nanos())
    );
    assert!(pending.had_interruption());
}

#[test]
fn test_pending_has_in_flight_is_false_when_empty() {
    // Arrange
    let pending = Pending::new();

    // Act
    let in_flight = pending.has_in_flight();

    // Assert
    assert!(!in_flight);
}

#[test]
fn test_pending_has_in_flight_is_false_for_completed_entries() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-1");
    let _completed = pending.complete("req-1");

    // Act
    let in_flight = pending.has_in_flight();

    // Assert
    assert!(!in_flight);
}

#[test]
fn test_pending_has_in_flight_is_false_for_cancelled_entries() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-1");
    let _interrupted = pending.interrupt("req-1", REASON_CANCELLED, Duration::ZERO);

    // Act
    let in_flight = pending.has_in_flight();

    // Assert
    assert!(!in_flight);
}

#[test]
fn test_pending_has_in_flight_is_true_for_a_live_entry() {
    // Arrange
    let mut pending = Pending::new();
    pending.register("req-1");

    // Act
    let in_flight = pending.has_in_flight();

    // Assert
    assert!(in_flight);
}

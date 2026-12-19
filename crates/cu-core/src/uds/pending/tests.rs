// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the pending-request registry.

use super::{DISCONNECTED_REASON, Pending, PendingEntry};

#[test]
fn test_pending_new_is_empty() {
    // Act
    let pending = Pending::new();

    // Assert
    assert_eq!((pending.is_empty(), pending.len()), (true, 0));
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

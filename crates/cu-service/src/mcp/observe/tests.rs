// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the bounded observation-state tracker (RD-18).

use std::collections::HashMap;

use serde_json::json;

use super::{
    DEFAULT_MAX_ENTRIES, Decoration, Eviction, ObservationEntry, ObservationStateTracker,
    ResetOutcome, Surface, evict_oldest,
};

fn surface(name: &str) -> Surface {
    Surface::new(name)
}

fn decorate_many(tracker: &ObservationStateTracker, count: usize) -> Vec<Decoration> {
    let mut decorations = Vec::new();
    let mut index = 0;
    while index < count {
        let key = format!("surface-{index}");
        decorations.push(tracker.decorate(surface(&key), json!({"index": index})));
        index += 1;
    }
    decorations
}

fn repeated_observations(
    tracker: &ObservationStateTracker,
    observations: usize,
    surface_count: usize,
) -> u64 {
    let mut index = 0;
    while index < observations {
        let key = format!("surface-{}", index % surface_count);
        let decoration = tracker.decorate(surface(&key), json!({"observation": index}));
        let _revision = decoration.revision;
        index += 1;
    }
    tracker.next_revision()
}

#[test]
fn test_observe_tracker_reports_session_id_and_default_bound() {
    // Arrange
    let tracker = ObservationStateTracker::new("session-a");

    // Act
    let session_id = tracker.session_id();
    let max_entries = tracker.max_entries();
    let next_revision = tracker.next_revision();

    // Assert
    assert_eq!(DEFAULT_MAX_ENTRIES, 128);
    assert_eq!(session_id, "session-a");
    assert_eq!(max_entries, DEFAULT_MAX_ENTRIES);
    assert_eq!(next_revision, 0);
    assert_eq!(tracker.len(), 0);
    assert!(tracker.is_empty());
}

#[test]
fn test_observe_at_bound_keeps_all_entries_without_eviction() {
    // Arrange
    let tracker = ObservationStateTracker::new("session-a");

    // Act
    let decorations = decorate_many(&tracker, DEFAULT_MAX_ENTRIES);

    // Assert
    assert_eq!(tracker.len(), DEFAULT_MAX_ENTRIES);
    assert_eq!(decorations.len(), DEFAULT_MAX_ENTRIES);
    assert_eq!(decorations.last().map(|item| item.revision), Some(127));
    assert_eq!(
        decorations.last().and_then(|item| item.evicted.as_ref()),
        None
    );
    assert_eq!(tracker.revision(&surface("surface-0")), Some(0));
    assert_eq!(tracker.revision(&surface("surface-127")), Some(127));
    assert_eq!(tracker.next_revision(), 128);
}

#[test]
fn test_observe_one_under_bound_keeps_all_entries_without_eviction() {
    // Arrange
    let tracker = ObservationStateTracker::new("session-a");

    // Act
    let decorations = decorate_many(&tracker, DEFAULT_MAX_ENTRIES - 1);

    // Assert
    assert_eq!(tracker.len(), DEFAULT_MAX_ENTRIES - 1);
    assert_eq!(
        decorations.last().and_then(|item| item.evicted.as_ref()),
        None
    );
    assert_eq!(tracker.revision(&surface("surface-0")), Some(0));
    assert_eq!(
        tracker.get(&surface("surface-126")).map(|e| e.revision),
        Some(126)
    );
}

#[test]
fn test_observe_one_over_bound_evicts_minimum_revision_entry() {
    // Arrange
    let tracker = ObservationStateTracker::new("session-a");

    // Act
    let decorations = decorate_many(&tracker, DEFAULT_MAX_ENTRIES + 1);

    // Assert
    assert_eq!(tracker.len(), DEFAULT_MAX_ENTRIES);
    assert_eq!(
        decorations.last().and_then(|item| item.evicted.clone()),
        Some(Eviction {
            surface: surface("surface-0"),
            entry: ObservationEntry {
                revision: 0,
                value: json!({"index": 0}),
            },
        })
    );
    assert_eq!(tracker.get(&surface("surface-0")), None);
    assert_eq!(tracker.revision(&surface("surface-1")), Some(1));
    assert_eq!(tracker.revision(&surface("surface-128")), Some(128));
}

#[test]
fn test_observe_eviction_selects_minimum_revision_not_insertion_order() {
    // Arrange
    let tracker = ObservationStateTracker::with_max_entries("session-a", 3);
    let first = tracker.decorate(surface("a"), json!(1));
    let second = tracker.decorate(surface("b"), json!(2));
    let third = tracker.decorate(surface("c"), json!(3));
    let replaced = tracker.decorate(surface("a"), json!(4));

    // Act
    let added = tracker.decorate(surface("d"), json!(5));

    // Assert
    assert_eq!(first.revision, 0);
    assert_eq!(second.revision, 1);
    assert_eq!(third.revision, 2);
    assert_eq!(replaced.revision, 3);
    assert_eq!(added.revision, 4);
    assert_eq!(
        added.evicted,
        Some(Eviction {
            surface: surface("b"),
            entry: ObservationEntry {
                revision: 1,
                value: json!(2),
            },
        })
    );
    assert_eq!(tracker.get(&surface("b")), None);
    assert_eq!(tracker.revision(&surface("a")), Some(3));
    assert_eq!(tracker.len(), 3);
}

#[test]
fn test_observe_replace_existing_surface_at_bound_does_not_evict() {
    // Arrange
    let tracker = ObservationStateTracker::new("session-a");
    let _decorations = decorate_many(&tracker, DEFAULT_MAX_ENTRIES);

    // Act
    let replacement = tracker.decorate(surface("surface-0"), json!({"replaced": true}));

    // Assert
    assert_eq!(replacement.revision, 128);
    assert_eq!(replacement.evicted, None);
    assert_eq!(tracker.len(), DEFAULT_MAX_ENTRIES);
    assert_eq!(tracker.revision(&surface("surface-0")), Some(128));
    assert_eq!(tracker.revision(&surface("surface-1")), Some(1));
}

#[test]
fn test_observe_zero_max_entries_evicts_every_entry() {
    // Arrange
    let tracker = ObservationStateTracker::with_max_entries("session-a", 0);

    // Act
    let decoration = tracker.decorate(surface("surface-0"), json!(1));

    // Assert
    assert_eq!(
        decoration.evicted,
        Some(Eviction {
            surface: surface("surface-0"),
            entry: ObservationEntry {
                revision: 0,
                value: json!(1),
            },
        })
    );
    assert_eq!(tracker.len(), 0);
    assert!(tracker.is_empty());
}

#[test]
fn test_observe_custom_max_entries_bounds_entries() {
    // Arrange
    let tracker = ObservationStateTracker::with_max_entries("session-a", 2);
    let _first = tracker.decorate(surface("a"), json!(1));
    let _second = tracker.decorate(surface("b"), json!(2));

    // Act
    let third = tracker.decorate(surface("c"), json!(3));

    // Assert
    assert_eq!(tracker.len(), 2);
    assert_eq!(
        third.evicted.as_ref().map(|item| item.surface.as_str()),
        Some("a")
    );
    assert_eq!(tracker.max_entries(), 2);
}

#[test]
fn test_observe_decorate_increments_revision_and_stores_value() {
    // Arrange
    let tracker = ObservationStateTracker::new("session-a");

    // Act
    let first = tracker.decorate(surface("window"), json!({"ok": true, "n": 1}));
    let second = tracker.decorate(surface("window"), json!({"ok": true, "n": 2}));

    // Assert
    assert_eq!(
        first,
        Decoration {
            revision: 0,
            evicted: None,
        }
    );
    assert_eq!(
        second,
        Decoration {
            revision: 1,
            evicted: None,
        }
    );
    assert_eq!(tracker.next_revision(), 2);
    assert_eq!(
        tracker.get(&surface("window")),
        Some(ObservationEntry {
            revision: 1,
            value: json!({"ok": true, "n": 2}),
        })
    );
}

#[test]
fn test_observe_reset_matching_session_clears_entries() {
    // Arrange
    let tracker = ObservationStateTracker::new("session-a");
    let _first = tracker.decorate(surface("surface-0"), json!(1));
    let _second = tracker.decorate(surface("surface-1"), json!(2));

    // Act
    let outcome = tracker.reset("session-a");

    // Assert
    assert_eq!(outcome, ResetOutcome::Cleared { entries: 2 });
    assert_eq!(tracker.len(), 0);
    assert!(tracker.is_empty());
    assert_eq!(tracker.next_revision(), 2);
    assert_eq!(tracker.get(&surface("surface-0")), None);
}

#[test]
fn test_observe_reset_empty_matching_session_reports_zero() {
    // Arrange
    let tracker = ObservationStateTracker::new("session-a");

    // Act
    let outcome = tracker.reset("session-a");

    // Assert
    assert_eq!(outcome, ResetOutcome::Cleared { entries: 0 });
    assert_eq!(tracker.len(), 0);
}

#[test]
fn test_observe_reset_other_session_keeps_entries() {
    // Arrange
    let tracker = ObservationStateTracker::new("session-a");
    let _first = tracker.decorate(surface("surface-0"), json!(1));

    // Act
    let outcome = tracker.reset("session-b");

    // Assert
    assert_eq!(outcome, ResetOutcome::SessionMismatch);
    assert_eq!(tracker.len(), 1);
    assert_eq!(tracker.revision(&surface("surface-0")), Some(0));
}

#[test]
fn test_observe_repeated_observations_keep_len_bounded() {
    // Arrange
    let tracker = ObservationStateTracker::new("session-a");
    let observations = DEFAULT_MAX_ENTRIES * 4;
    let surface_count = DEFAULT_MAX_ENTRIES * 2;

    // Act
    let next_revision = repeated_observations(&tracker, observations, surface_count);

    // Assert
    assert_eq!(tracker.len(), DEFAULT_MAX_ENTRIES);
    assert_eq!(next_revision, observations as u64);
}

#[test]
fn test_observe_evict_oldest_on_empty_map_returns_none() {
    // Arrange
    let mut entries = HashMap::new();

    // Act
    let evicted = evict_oldest(&mut entries);

    // Assert
    assert_eq!(evicted, None);
    assert_eq!(entries.len(), 0);
}

#[test]
fn test_observe_surface_as_str_returns_its_key() {
    // Arrange
    let expected = surface("window:42");

    // Act
    let text = expected.as_str();
    let from_str = Surface::from("window:42");
    let from_string = Surface::from(String::from("window:42"));

    // Assert
    assert_eq!(text, "window:42");
    assert_eq!(from_str, expected);
    assert_eq!(from_string, expected);
}

#[test]
fn test_observe_tracker_is_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    // Act
    assert_send_sync::<ObservationStateTracker>();

    // Assert
    assert_eq!(DEFAULT_MAX_ENTRIES, 128);
}

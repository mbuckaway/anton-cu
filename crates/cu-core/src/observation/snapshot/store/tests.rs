// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the observed-snapshot store and action-target pinning.

use std::time::Duration;

use super::{ObservedSnapshotStore, SnapshotPublish};
use crate::observation::page::PageLease;
use crate::observation::snapshot::{ActionTarget, AxNode, AxSnapshot};

fn snapshot_with_node(pid: i32, app: &str, description: &str) -> AxSnapshot {
    AxSnapshot {
        pid,
        app: app.to_owned(),
        node_count: 1,
        nodes: vec![AxNode {
            index: 1,
            depth: 0,
            description: description.to_owned(),
        }],
        ..AxSnapshot::default()
    }
}

fn lease(id: &str) -> PageLease {
    PageLease {
        pid: 42,
        id: id.to_owned(),
        filter: String::new(),
        bundle: "com.example.app".to_owned(),
        app_selector: None,
        started_at: 5.0,
    }
}

#[test]
fn test_store_new_is_empty() {
    let store = ObservedSnapshotStore::new();

    assert_eq!(
        (
            store.entry(42),
            store.captured_at(42),
            store.snapshot(42),
            store.action_target(),
            store.page_lease(),
            store.needs_observation(42),
        ),
        (None, None, None, None, None, false)
    );
}

#[test]
fn test_store_publish_mints_uuid_and_sets_captured_at() {
    let mut store = ObservedSnapshotStore::new();
    let snapshot = snapshot_with_node(42, "com.example.app", "latest");

    let id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot.clone(),
        captured_at: Duration::from_secs(5),
    });

    let entry = store.entry(42);
    assert!(crate::uds::is_uuid(&id));
    assert_eq!(
        entry,
        Some(crate::observation::snapshot::Entry {
            snapshot,
            captured_at: Duration::from_secs(5),
            id: Some(id.clone()),
        })
    );
    assert_eq!(store.captured_at(42), Some(Duration::from_secs(5)));
}

#[test]
fn test_store_publish_clears_page_lease_and_needs_observation_flag() {
    let mut store = ObservedSnapshotStore::new();
    store.set_page_lease(Some(lease("page-1")));
    store.invalidate(42);
    let before = (store.page_lease().cloned(), store.needs_observation(42));

    let _id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot_with_node(42, "com.example.app", "fresh"),
        captured_at: Duration::from_secs(9),
    });

    let after = (store.page_lease().cloned(), store.needs_observation(42));
    assert_eq!(before.0, Some(lease("page-1")));
    assert!(before.1);
    assert_eq!(after, (None, false));
}

#[test]
fn test_store_publish_replaces_the_entry_for_one_pid_without_ttl() {
    let mut store = ObservedSnapshotStore::new();
    let first_id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot_with_node(42, "com.example.app", "first"),
        captured_at: Duration::ZERO,
    });

    let second_id = store.publish(SnapshotPublish {
        pid: 7,
        snapshot: snapshot_with_node(7, "com.other.app", "other"),
        captured_at: Duration::from_secs(1),
    });
    let updated_id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot_with_node(42, "com.example.app", "second"),
        captured_at: Duration::from_secs(3_600),
    });

    assert_ne!(first_id, second_id);
    assert_ne!(first_id, updated_id);
    assert_eq!(
        store.snapshot(42).map(|snapshot| snapshot.nodes.len()),
        Some(1)
    );
    assert_eq!(
        store
            .snapshot(42)
            .and_then(|snapshot| snapshot.nodes.first().cloned()),
        Some(AxNode {
            index: 1,
            depth: 0,
            description: "second".to_owned(),
        })
    );
    assert_eq!(store.entry(7).and_then(|entry| entry.id), Some(second_id));
}

#[test]
fn test_store_snapshot_prefers_pinned_target_when_pid_and_observed_id_match() {
    let mut store = ObservedSnapshotStore::new();
    let id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot_with_node(42, "com.example.app", "latest"),
        captured_at: Duration::ZERO,
    });
    store.set_action_target(Some(ActionTarget {
        pid: 42,
        observed_id: Some(id),
        snapshot: snapshot_with_node(42, "com.example.app", "pinned"),
    }));

    let resolved = store.snapshot(42);

    assert_eq!(
        resolved.and_then(|snapshot| snapshot.nodes.first().cloned()),
        Some(AxNode {
            index: 1,
            depth: 0,
            description: "pinned".to_owned(),
        })
    );
}

#[test]
fn test_store_snapshot_falls_back_when_target_pid_differs() {
    let mut store = ObservedSnapshotStore::new();
    let id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot_with_node(42, "com.example.app", "latest"),
        captured_at: Duration::ZERO,
    });
    store.set_action_target(Some(ActionTarget {
        pid: 7,
        observed_id: Some(id),
        snapshot: snapshot_with_node(7, "com.other.app", "pinned"),
    }));

    let resolved = store.snapshot(42);

    assert_eq!(
        resolved.and_then(|snapshot| snapshot.nodes.first().cloned()),
        Some(AxNode {
            index: 1,
            depth: 0,
            description: "latest".to_owned(),
        })
    );
}

#[test]
fn test_store_snapshot_falls_back_when_observed_id_differs() {
    let mut store = ObservedSnapshotStore::new();
    let _id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot_with_node(42, "com.example.app", "latest"),
        captured_at: Duration::ZERO,
    });
    store.set_action_target(Some(ActionTarget {
        pid: 42,
        observed_id: Some("foreign".to_owned()),
        snapshot: snapshot_with_node(42, "com.example.app", "pinned"),
    }));

    let resolved = store.snapshot(42);

    assert_eq!(
        resolved.and_then(|snapshot| snapshot.nodes.first().cloned()),
        Some(AxNode {
            index: 1,
            depth: 0,
            description: "latest".to_owned(),
        })
    );
}

#[test]
fn test_store_invalidate_removes_entry_and_matching_action_target() {
    let mut store = ObservedSnapshotStore::new();
    let _id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot_with_node(42, "com.example.app", "target"),
        captured_at: Duration::ZERO,
    });
    let _other = store.publish(SnapshotPublish {
        pid: 7,
        snapshot: snapshot_with_node(7, "com.other.app", "other"),
        captured_at: Duration::ZERO,
    });
    store.set_action_target(Some(ActionTarget {
        pid: 42,
        observed_id: None,
        snapshot: snapshot_with_node(42, "com.example.app", "pinned"),
    }));

    store.invalidate(42);

    assert_eq!(
        (
            store.entry(42),
            store.snapshot(42),
            store.action_target(),
            store.needs_observation(42),
            store.entry(7).is_some(),
        ),
        (None, None, None, true, true)
    );
}

#[test]
fn test_store_invalidate_keeps_action_target_for_other_pid() {
    let mut store = ObservedSnapshotStore::new();
    let target = ActionTarget {
        pid: 7,
        observed_id: None,
        snapshot: snapshot_with_node(7, "com.other.app", "pinned"),
    };
    store.set_action_target(Some(target.clone()));

    store.invalidate(42);

    assert_eq!(store.action_target(), Some(&target));
    assert!(store.needs_observation(42));
}

#[test]
fn test_store_invalidate_without_action_target_removes_only_the_entry() {
    let mut store = ObservedSnapshotStore::new();
    let _id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot_with_node(42, "com.example.app", "target"),
        captured_at: Duration::ZERO,
    });

    store.invalidate(42);

    assert_eq!(
        (
            store.entry(42),
            store.action_target(),
            store.needs_observation(42)
        ),
        (None, None, true)
    );
}

#[test]
fn test_store_setters_replace_state() {
    let mut store = ObservedSnapshotStore::new();
    let page = lease("page-2");
    let target = ActionTarget {
        pid: 42,
        observed_id: Some("id".to_owned()),
        snapshot: snapshot_with_node(42, "com.example.app", "pinned"),
    };

    store.set_page_lease(Some(page.clone()));
    store.set_action_target(Some(target.clone()));
    let set = (store.page_lease().cloned(), store.action_target().cloned());
    store.set_page_lease(None);
    store.set_action_target(None);

    assert_eq!(set, (Some(page), Some(target)));
    assert_eq!((store.page_lease(), store.action_target()), (None, None));
}

#[test]
fn test_store_entry_ref_and_snapshot_ref_return_borrowed_values() {
    let mut store = ObservedSnapshotStore::new();
    let id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot_with_node(42, "com.example.app", "latest"),
        captured_at: Duration::ZERO,
    });

    let entry = store.entry_ref(42);
    let snapshot = store.snapshot_ref(42);

    assert_eq!(
        entry.and_then(|value| value.id.as_deref()),
        Some(id.as_str())
    );
    assert_eq!(
        snapshot.and_then(|value| value.nodes.first().map(|node| node.description.as_str())),
        Some("latest")
    );
    assert_eq!(store.entry_ref(99), None);
    assert_eq!(store.snapshot_ref(99), None);
}

#[test]
fn test_store_snapshot_ref_prefers_matching_pinned_target() {
    let mut store = ObservedSnapshotStore::new();
    let id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot_with_node(42, "com.example.app", "latest"),
        captured_at: Duration::ZERO,
    });
    store.set_action_target(Some(ActionTarget {
        pid: 42,
        observed_id: Some(id),
        snapshot: snapshot_with_node(42, "com.example.app", "pinned"),
    }));

    let resolved = store.snapshot_ref(42);

    assert_eq!(
        resolved.and_then(|snapshot| snapshot.nodes.first().map(|node| node.description.as_str())),
        Some("pinned")
    );
}

#[test]
fn test_store_module_is_memory_only_without_filesystem_apis() {
    let source = include_str!("../store.rs");

    assert_eq!(
        (
            source.contains("std::fs"),
            source.contains("std::path"),
            source.contains("std::io"),
            source.contains("File::"),
            source.contains("OpenOptions"),
            source.contains("create_dir"),
            source.contains("read_to_string"),
            source.contains("serde"),
        ),
        (false, false, false, false, false, false, false, false)
    );
    assert!(source.contains("entries: HashMap<i32, Entry>"));
}

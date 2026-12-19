// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for binding refusal before input delivery.

use super::{
    BindingContext, BindingError, BindingFields, IndexedAction, STALE_BINDING_ERROR,
    STALE_BINDING_ERROR_LEN, deliver_indexed_action, validate_binding,
};
use crate::observation::page::PageLease;
use crate::observation::snapshot::store::{ObservedSnapshotStore, SnapshotPublish};
use crate::observation::snapshot::{ActionTarget, AxNode, AxSnapshot};
use crate::platform::{AppId, InputEvent, PlatformError};

const EVENT: InputEvent = InputEvent::click(1, 2);

fn snapshot(description: &str) -> AxSnapshot {
    AxSnapshot {
        pid: 42,
        app: "com.example.app".to_owned(),
        node_count: 2,
        primary_window_id: Some(7),
        nodes: vec![
            AxNode {
                index: 10,
                depth: 0,
                description: description.to_owned(),
            },
            AxNode {
                index: 11,
                depth: 1,
                description: "second".to_owned(),
            },
        ],
        ..AxSnapshot::default()
    }
}

fn published() -> (ObservedSnapshotStore, String) {
    let mut store = ObservedSnapshotStore::new();
    let id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot("latest"),
        captured_at: std::time::Duration::ZERO,
    });
    (store, id)
}

fn action(snapshot_id: Option<&str>) -> IndexedAction {
    IndexedAction {
        pid: 42,
        app: None,
        snapshot_id: snapshot_id.map(str::to_owned),
        index: 10,
        screenshot_id: None,
        window_id: None,
        event: EVENT,
    }
}

fn lease(pid: i32, id: &str, started_at: f64) -> PageLease {
    PageLease {
        pid,
        id: id.to_owned(),
        filter: String::new(),
        bundle: "com.example.app".to_owned(),
        app_selector: Some("Safari".to_owned()),
        started_at,
    }
}

fn refusing_input() -> crate::platform::MockInput {
    let mut input = crate::platform::MockInput::new();
    input
        .expect_post_event()
        .with(
            mockall::predicate::eq(AppId::new("com.example.app")),
            mockall::predicate::eq(EVENT),
        )
        .times(0)
        .returning(|_, _| Ok(()));
    input
}

fn accepting_input() -> crate::platform::MockInput {
    let mut input = crate::platform::MockInput::new();
    input
        .expect_post_event()
        .with(
            mockall::predicate::eq(AppId::new("com.example.app")),
            mockall::predicate::eq(EVENT),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    input
}

#[test]
fn test_binding_stale_error_is_the_exact_120_byte_string() {
    let message = BindingError::stale().to_string();

    assert_eq!(STALE_BINDING_ERROR.len(), 120);
    assert_eq!(STALE_BINDING_ERROR_LEN, 120);
    assert_eq!(BindingError::stale(), BindingError::Stale);
    assert_eq!(message, STALE_BINDING_ERROR);
    assert_eq!(
        STALE_BINDING_ERROR,
        "snapshot_id is stale or belongs to another observation context — call get_app_state with AX text before using an index"
    );
}

#[test]
fn test_binding_foreign_snapshot_id_refuses_before_delivery() {
    let (store, _id) = published();
    let input = refusing_input();
    let context = BindingContext {
        store: &store,
        lease: None,
        now: 110.0,
    };

    let result = deliver_indexed_action(&context, &action(Some("foreign")), &input);

    assert_eq!(result, Err(BindingError::Stale));
}

#[test]
fn test_binding_expired_lease_refuses_before_delivery() {
    let (store, id) = published();
    let expired = lease(42, &id, 100.0);
    let input = refusing_input();
    let context = BindingContext {
        store: &store,
        lease: Some(&expired),
        now: 160.0,
    };

    let result = deliver_indexed_action(&context, &action(Some(&id)), &input);

    assert_eq!(result, Err(BindingError::Stale));
}

#[test]
fn test_binding_valid_binding_resolves_pinned_element_and_delivers_once() {
    let (mut store, id) = published();
    store.set_action_target(Some(ActionTarget {
        pid: 42,
        observed_id: Some(id.clone()),
        snapshot: snapshot("pinned"),
    }));
    let input = accepting_input();
    let context = BindingContext {
        store: &store,
        lease: None,
        now: 110.0,
    };

    let result = deliver_indexed_action(&context, &action(Some(&id)), &input);

    assert_eq!(
        result,
        Ok(super::BoundTarget {
            pid: 42,
            snapshot_id: Some(id),
            index: 10,
            node: AxNode {
                index: 10,
                depth: 0,
                description: "pinned".to_owned(),
            },
        })
    );
}

#[test]
fn test_binding_missing_entry_refuses_before_delivery() {
    let store = ObservedSnapshotStore::new();
    let input = refusing_input();
    let context = BindingContext {
        store: &store,
        lease: None,
        now: 110.0,
    };

    let result = deliver_indexed_action(&context, &action(None), &input);

    assert_eq!(result, Err(BindingError::Stale));
}

#[test]
fn test_binding_empty_screenshot_id_is_refused() {
    let (store, id) = published();
    let input = refusing_input();
    let context = BindingContext {
        store: &store,
        lease: None,
        now: 110.0,
    };
    let mut request = action(Some(&id));
    request.screenshot_id = Some("  ".to_owned());

    let result = deliver_indexed_action(&context, &request, &input);

    assert_eq!(result, Err(BindingError::EmptyScreenshotId));
}

#[test]
fn test_binding_empty_lease_id_and_pid_mismatch_are_stale() {
    let (store, id) = published();
    let empty_lease = lease(42, "", 100.0);
    let wrong_pid = lease(7, &id, 100.0);
    let context_empty = BindingContext {
        store: &store,
        lease: Some(&empty_lease),
        now: 110.0,
    };
    let context_pid = BindingContext {
        store: &store,
        lease: Some(&wrong_pid),
        now: 110.0,
    };
    let input = refusing_input();

    let empty = deliver_indexed_action(&context_empty, &action(Some(&id)), &input);

    assert_eq!(empty, Err(BindingError::Stale));
    let input = refusing_input();
    let pid = deliver_indexed_action(&context_pid, &action(Some(&id)), &input);
    assert_eq!(pid, Err(BindingError::Stale));
}

#[test]
fn test_binding_fresh_lease_and_absent_snapshot_id_are_accepted() {
    let (store, id) = published();
    let fresh = lease(42, &id, 100.0);
    let context = BindingContext {
        store: &store,
        lease: Some(&fresh),
        now: 110.0,
    };
    let input_a = accepting_input();

    let result = deliver_indexed_action(&context, &action(None), &input_a);

    assert_eq!(
        result.map(|target| target.node.description),
        Ok("latest".to_owned())
    );
    let input_b = accepting_input();
    let empty_id = deliver_indexed_action(&context, &action(Some("")), &input_b);
    assert_eq!(
        empty_id.map(|target| target.node.description),
        Ok("latest".to_owned())
    );
}

#[test]
fn test_binding_non_empty_screenshot_id_is_accepted() {
    let (store, id) = published();
    let context = BindingContext {
        store: &store,
        lease: None,
        now: 110.0,
    };
    let request = IndexedAction {
        screenshot_id: Some("shot-1".to_owned()),
        ..action(Some(&id))
    };
    let input = accepting_input();

    let result = deliver_indexed_action(&context, &request, &input);

    assert_eq!(result.map(|target| target.pid), Ok(42));
}

#[test]
fn test_binding_lease_bundle_matches_when_snapshot_app_differs() {
    let mut store = ObservedSnapshotStore::new();
    let id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot: AxSnapshot {
            app: "com.other.app".to_owned(),
            ..snapshot("latest")
        },
        captured_at: std::time::Duration::ZERO,
    });
    let lease_value = lease(42, &id, 100.0);
    let context = BindingContext {
        store: &store,
        lease: Some(&lease_value),
        now: 110.0,
    };
    let request = IndexedAction {
        app: Some("com.example.app".to_owned()),
        ..action(Some(&id))
    };
    let mut input = crate::platform::MockInput::new();
    input
        .expect_post_event()
        .with(
            mockall::predicate::eq(AppId::new("com.other.app")),
            mockall::predicate::eq(EVENT),
        )
        .times(1)
        .returning(|_, _| Ok(()));

    let result = deliver_indexed_action(&context, &request, &input);

    assert_eq!(result.map(|target| target.pid), Ok(42));
}

#[test]
fn test_binding_app_selector_matches_snapshot_or_lease_and_rejects_other() {
    let (store, id) = published();
    let lease_value = lease(42, &id, 100.0);
    let lease_context = BindingContext {
        store: &store,
        lease: Some(&lease_value),
        now: 110.0,
    };
    let no_lease_context = BindingContext {
        store: &store,
        lease: None,
        now: 110.0,
    };
    let snapshot_match = IndexedAction {
        app: Some(" com.example.app ".to_owned()),
        ..action(Some(&id))
    };
    let selector_match = IndexedAction {
        app: Some(" Safari ".to_owned()),
        ..action(Some(&id))
    };
    let mismatch = IndexedAction {
        app: Some("Mail".to_owned()),
        ..action(Some(&id))
    };
    let empty_app = IndexedAction {
        app: Some(String::new()),
        ..action(Some(&id))
    };

    let input = accepting_input();
    let snapshot_result = deliver_indexed_action(&lease_context, &snapshot_match, &input);
    let input = accepting_input();
    let selector_result = deliver_indexed_action(&lease_context, &selector_match, &input);
    let input = refusing_input();
    let mismatch_result = deliver_indexed_action(&lease_context, &mismatch, &input);
    let input = refusing_input();
    let no_lease_mismatch = deliver_indexed_action(&no_lease_context, &selector_match, &input);
    let input = accepting_input();
    let empty_result = deliver_indexed_action(&lease_context, &empty_app, &input);

    assert_eq!(snapshot_result.map(|target| target.pid), Ok(42));
    assert_eq!(selector_result.map(|target| target.pid), Ok(42));
    assert_eq!(mismatch_result, Err(BindingError::Stale));
    assert_eq!(no_lease_mismatch, Err(BindingError::Stale));
    assert_eq!(empty_result.map(|target| target.pid), Ok(42));
}

#[test]
fn test_binding_window_binding_matches_or_refuses() {
    let (store, id) = published();
    let context = BindingContext {
        store: &store,
        lease: None,
        now: 110.0,
    };
    let matching = IndexedAction {
        window_id: Some(7),
        ..action(Some(&id))
    };
    let mismatching = IndexedAction {
        window_id: Some(99),
        ..action(Some(&id))
    };
    let input = accepting_input();
    let matched = deliver_indexed_action(&context, &matching, &input);
    let input = refusing_input();
    let mismatch = deliver_indexed_action(&context, &mismatching, &input);

    assert_eq!(matched.map(|target| target.pid), Ok(42));
    assert_eq!(mismatch, Err(BindingError::Stale));
}

#[test]
fn test_binding_index_out_of_range_is_typed_refusal() {
    let (store, id) = published();
    let context = BindingContext {
        store: &store,
        lease: None,
        now: 110.0,
    };
    let missing = IndexedAction {
        index: 99,
        ..action(Some(&id))
    };
    let negative = IndexedAction {
        index: -1,
        ..action(Some(&id))
    };
    let input = refusing_input();
    let missing_result = deliver_indexed_action(&context, &missing, &input);
    let input = refusing_input();
    let negative_result = deliver_indexed_action(&context, &negative, &input);

    assert_eq!(
        missing_result,
        Err(BindingError::IndexOutOfRange {
            index: 99,
            node_count: 2,
        })
    );
    assert_eq!(
        negative_result,
        Err(BindingError::IndexOutOfRange {
            index: -1,
            node_count: 2,
        })
    );
}

#[test]
fn test_binding_delivery_error_is_reported() {
    let (store, id) = published();
    let context = BindingContext {
        store: &store,
        lease: None,
        now: 110.0,
    };
    let mut input = crate::platform::MockInput::new();
    input
        .expect_post_event()
        .with(
            mockall::predicate::eq(AppId::new("com.example.app")),
            mockall::predicate::eq(EVENT),
        )
        .times(1)
        .returning(|_, _| Err(PlatformError::Denied));

    let result = deliver_indexed_action(&context, &action(Some(&id)), &input);

    assert_eq!(result, Err(BindingError::Delivery(PlatformError::Denied)));
}

#[test]
fn test_binding_error_display_returns_exact_messages() {
    let empty = BindingError::EmptyScreenshotId.to_string();
    let range = BindingError::IndexOutOfRange {
        index: 9,
        node_count: 2,
    }
    .to_string();
    let delivery = BindingError::Delivery(PlatformError::Denied).to_string();

    assert_eq!(empty, "screenshot_id must be a non-empty string");
    assert_eq!(range, "index 9 is out of range for 2 saved nodes");
    assert_eq!(delivery, "input delivery failed: permission denied");
}

#[test]
fn test_binding_fields_is_bound_truth_table() {
    let none = BindingFields {
        pid: 42,
        app: None,
        snapshot_id: None,
        index: None,
        screenshot_id: None,
        window_id: None,
    };
    let snapshot = BindingFields {
        snapshot_id: Some("id"),
        ..none
    };
    let index = BindingFields {
        index: Some(10),
        ..none
    };
    let screenshot = BindingFields {
        screenshot_id: Some("shot"),
        ..none
    };
    let window = BindingFields {
        window_id: Some(7),
        ..none
    };

    assert_eq!(
        (
            none.is_bound(),
            snapshot.is_bound(),
            index.is_bound(),
            screenshot.is_bound(),
            window.is_bound(),
        ),
        (false, true, true, true, false)
    );
}

#[test]
fn test_binding_fields_window_id_alone_is_not_bound() {
    // Arrange
    let fields = BindingFields {
        pid: 42,
        app: None,
        snapshot_id: None,
        index: None,
        screenshot_id: None,
        window_id: Some(7),
    };

    // Act
    let bound = fields.is_bound();

    // Assert
    assert!(!bound);
}

#[test]
fn test_binding_validate_matching_fields_resolves_pinned_node() {
    let (mut store, id) = published();
    store.set_action_target(Some(ActionTarget {
        pid: 42,
        observed_id: Some(id.clone()),
        snapshot: snapshot("pinned"),
    }));
    let context = BindingContext {
        store: &store,
        lease: None,
        now: 110.0,
    };
    let fields = BindingFields {
        pid: 42,
        app: Some(" com.example.app "),
        snapshot_id: Some(&id),
        index: Some(10),
        screenshot_id: Some("shot-1"),
        window_id: Some(7),
    };

    let result = validate_binding(&context, &fields);

    assert_eq!(
        result,
        Ok(Some(super::BoundTarget {
            pid: 42,
            snapshot_id: Some(id),
            index: 10,
            node: AxNode {
                index: 10,
                depth: 0,
                description: "pinned".to_owned(),
            },
        }))
    );
}

#[test]
fn test_binding_validate_fields_without_index_returns_none() {
    let (store, id) = published();
    let context = BindingContext {
        store: &store,
        lease: None,
        now: 110.0,
    };
    let fields = BindingFields {
        pid: 42,
        app: None,
        snapshot_id: Some(&id),
        index: None,
        screenshot_id: None,
        window_id: Some(7),
    };

    let result = validate_binding(&context, &fields);

    assert_eq!(result, Ok(None));
}

#[test]
fn test_binding_validate_foreign_snapshot_id_refuses() {
    let (store, _id) = published();
    let context = BindingContext {
        store: &store,
        lease: None,
        now: 110.0,
    };
    let fields = BindingFields {
        pid: 42,
        app: None,
        snapshot_id: Some("foreign"),
        index: Some(10),
        screenshot_id: None,
        window_id: None,
    };

    let result = validate_binding(&context, &fields);

    assert_eq!(result, Err(BindingError::Stale));
}

#[test]
fn test_binding_validate_app_mismatch_refuses() {
    let (store, id) = published();
    let context = BindingContext {
        store: &store,
        lease: None,
        now: 110.0,
    };
    let fields = BindingFields {
        pid: 42,
        app: Some("Mail"),
        snapshot_id: Some(&id),
        index: None,
        screenshot_id: None,
        window_id: None,
    };

    let result = validate_binding(&context, &fields);

    assert_eq!(result, Err(BindingError::Stale));
}

#[test]
fn test_binding_validate_window_mismatch_refuses() {
    let (store, id) = published();
    let context = BindingContext {
        store: &store,
        lease: None,
        now: 110.0,
    };
    let fields = BindingFields {
        pid: 42,
        app: None,
        snapshot_id: Some(&id),
        index: None,
        screenshot_id: None,
        window_id: Some(99),
    };

    let result = validate_binding(&context, &fields);

    assert_eq!(result, Err(BindingError::Stale));
}

#[test]
fn test_binding_validate_expired_lease_refuses() {
    let (store, id) = published();
    let expired = lease(42, &id, 100.0);
    let context = BindingContext {
        store: &store,
        lease: Some(&expired),
        now: 160.0,
    };
    let fields = BindingFields {
        pid: 42,
        app: None,
        snapshot_id: Some(&id),
        index: None,
        screenshot_id: None,
        window_id: None,
    };

    let result = validate_binding(&context, &fields);

    assert_eq!(result, Err(BindingError::Stale));
}

#[test]
fn test_binding_validate_lease_at_the_60_second_boundary_refuses() {
    let (store, id) = published();
    let at_boundary = lease(42, &id, 100.0);
    let context = BindingContext {
        store: &store,
        lease: Some(&at_boundary),
        now: 160.0,
    };
    let fields = BindingFields {
        pid: 42,
        app: None,
        snapshot_id: Some(&id),
        index: None,
        screenshot_id: None,
        window_id: None,
    };

    let result = validate_binding(&context, &fields);

    assert_eq!(result, Err(BindingError::Stale));
}

#[test]
fn test_binding_validate_lease_just_under_60_seconds_is_accepted() {
    let (store, id) = published();
    let fresh = lease(42, &id, 100.0);
    let context = BindingContext {
        store: &store,
        lease: Some(&fresh),
        now: 159.999,
    };
    let fields = BindingFields {
        pid: 42,
        app: None,
        snapshot_id: Some(&id),
        index: None,
        screenshot_id: None,
        window_id: None,
    };

    let result = validate_binding(&context, &fields);

    assert_eq!(result, Ok(None));
}

#[test]
fn test_binding_validate_index_without_snapshot_refuses() {
    let store = ObservedSnapshotStore::new();
    let context = BindingContext {
        store: &store,
        lease: None,
        now: 110.0,
    };
    let fields = BindingFields {
        pid: 42,
        app: None,
        snapshot_id: None,
        index: Some(10),
        screenshot_id: None,
        window_id: None,
    };

    let result = validate_binding(&context, &fields);

    assert_eq!(result, Err(BindingError::Stale));
}

#[test]
fn test_binding_validate_index_out_of_range_refuses_typed() {
    let (store, id) = published();
    let context = BindingContext {
        store: &store,
        lease: None,
        now: 110.0,
    };
    let fields = BindingFields {
        pid: 42,
        app: None,
        snapshot_id: Some(&id),
        index: Some(99),
        screenshot_id: None,
        window_id: None,
    };

    let result = validate_binding(&context, &fields);

    assert_eq!(
        result,
        Err(BindingError::IndexOutOfRange {
            index: 99,
            node_count: 2,
        })
    );
}

#[test]
fn test_binding_validate_empty_screenshot_id_refuses() {
    let (store, id) = published();
    let context = BindingContext {
        store: &store,
        lease: None,
        now: 110.0,
    };
    let fields = BindingFields {
        pid: 42,
        app: None,
        snapshot_id: Some(&id),
        index: None,
        screenshot_id: Some("  "),
        window_id: None,
    };

    let result = validate_binding(&context, &fields);

    assert_eq!(result, Err(BindingError::EmptyScreenshotId));
}

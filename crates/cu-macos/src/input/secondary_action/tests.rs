// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the macOS `perform_secondary_action` host seams (RE4 RT42).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::input::pending_writes::{LaunchDate, Operation, PendingEditorWrites, Scope};
use cu_core::input::secondary_action::{
    ERROR_NO_CACHED_SNAPSHOT, ElementHandle, SecondaryActionHost, TargetLookup,
};
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;

use crate::ffi::AxSheetsState;

use super::{
    MacSecondaryActionHost, OPEN_MENU_OBSERVED, OPEN_MENU_POLL_INTERVAL, OPEN_MENU_POLL_SLEEPS,
    SecondaryActionSeams, SemanticMenuRequest, SemanticMenuSeams, SnapshotNode, cached_element,
    cached_node, classify_open_menu_observation, confirmed_menu_result, lookup_target_with,
    native_sheet_blocked_with, open_menu_raw_observation, perform_semantic_menu_action_with,
    semantic_pending_guard_with, snapshot_context_menu_root, snapshot_exposes_open_menu,
    snapshot_index_is_menu_bar_target, snapshot_index_is_top_level_menu_bar_item,
    unverifiable_menu_result, wait_for_open_menu_to_appear,
};

const TARGET_PID: i32 = 42;
const ELEMENT: ElementHandle = ElementHandle(9);

type Counters = Vec<Arc<AtomicUsize>>;

fn counted_seams() -> (SecondaryActionSeams, Counters) {
    let counts: Vec<Arc<AtomicUsize>> = (0..10).map(|_| Arc::new(AtomicUsize::new(0))).collect();
    let mut next = counts.iter().map(Arc::clone);
    let lookup = next.next().unwrap_or_default();
    let record = next.next().unwrap_or_default();
    let release = next.next().unwrap_or_default();
    let blocked = next.next().unwrap_or_default();
    let window = next.next().unwrap_or_default();
    let invalidate = next.next().unwrap_or_default();
    let perform = next.next().unwrap_or_default();
    let semantic = next.next().unwrap_or_default();
    let observe = next.next().unwrap_or_default();
    let sleep = next.next().unwrap_or_default();
    let seams = SecondaryActionSeams {
        lookup_target: Arc::new(move |_pid, _index| {
            lookup.fetch_add(1, Ordering::SeqCst);
            TargetLookup::MissingSnapshot
        }),
        record_action: Arc::new(move |_pid, _index, _kind| {
            record.fetch_add(1, Ordering::SeqCst);
        }),
        release_context_menu: Arc::new(move |_pid| {
            release.fetch_add(1, Ordering::SeqCst);
        }),
        native_sheet_blocked: Arc::new(move |_pid, _index, _element| {
            blocked.fetch_add(1, Ordering::SeqCst);
            Some(false)
        }),
        host_window_id: Arc::new(move |_pid, _element| {
            window.fetch_add(1, Ordering::SeqCst);
            Some(7)
        }),
        burst_invalidate: Arc::new(move |_pid| {
            invalidate.fetch_add(1, Ordering::SeqCst);
        }),
        perform_action: Arc::new(move |_pid, _element, _action| {
            perform.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
        perform_semantic_menu_action: Arc::new(move |_pid, _index, _action, _window_id| {
            semantic.fetch_add(1, Ordering::SeqCst);
            let mut result = cu_core::input::verify::unverifiable();
            result.message = Some("semantic".to_owned());
            result
        }),
        observe_open_menu: Arc::new(move |_pid| {
            observe.fetch_add(1, Ordering::SeqCst);
            Some(true)
        }),
        sleep: Arc::new(move |_duration| {
            sleep.fetch_add(1, Ordering::SeqCst);
        }),
    };
    (seams, counts)
}

#[test]
fn test_secondary_action_mac_host_delegates_every_method_to_its_seams() {
    // Arrange
    let (seams, counts) = counted_seams();
    let host = MacSecondaryActionHost::with_seams(seams);

    // Act
    let lookup = host.lookup_target(TARGET_PID, 1);
    host.record_action(TARGET_PID, 1, 9);
    host.release_context_menu(TARGET_PID);
    let blocked = host.native_sheet_blocked(TARGET_PID, 1, ELEMENT);
    let window = host.host_window_id(TARGET_PID, ELEMENT);
    host.burst_invalidate(TARGET_PID);
    let performed = host.perform_action(TARGET_PID, ELEMENT, "AXShowMenu");
    let semantic = host.perform_semantic_menu_action(TARGET_PID, 1, "AXShowMenu", Some(7));
    let observed = host.observe_open_menu(TARGET_PID);
    host.sleep(Duration::from_millis(80));

    // Assert
    assert_eq!(lookup, TargetLookup::MissingSnapshot);
    assert_eq!(blocked, Some(false));
    assert_eq!(window, Some(7));
    assert_eq!(performed, Ok(()));
    assert_eq!(semantic.message.as_deref(), Some("semantic"));
    assert_eq!(observed, Some(true));
    let seen: Vec<usize> = counts
        .iter()
        .map(|count| count.load(Ordering::SeqCst))
        .collect();
    assert_eq!(seen, vec![1; 10]);
}

#[test]
fn test_secondary_action_mac_system_seams_degrade_typed() {
    // Arrange
    let host = MacSecondaryActionHost::system();

    // Act
    let lookup = host.lookup_target(TARGET_PID, 1);
    host.record_action(TARGET_PID, 1, 9);
    host.release_context_menu(TARGET_PID);
    let blocked = host.native_sheet_blocked(TARGET_PID, 1, ELEMENT);
    let window = host.host_window_id(TARGET_PID, ELEMENT);
    host.burst_invalidate(TARGET_PID);
    let performed = host.perform_action(TARGET_PID, ELEMENT, "AXShowMenu");
    let semantic = host.perform_semantic_menu_action(TARGET_PID, 1, "AXShowMenu", Some(7));
    let observed = host.observe_open_menu(TARGET_PID);
    host.sleep(Duration::ZERO);

    // Assert
    assert_eq!(lookup, TargetLookup::MissingSnapshot);
    assert_eq!(blocked, Some(true));
    assert_eq!(window, None);
    assert_eq!(performed, Err(PlatformError::Unavailable));
    assert!(!semantic.ok);
    assert_eq!(semantic.error.as_deref(), Some(ERROR_NO_CACHED_SNAPSHOT));
    assert_eq!(observed, Some(false));
    assert!(format!("{host:?}").contains("MacSecondaryActionHost"));
}

// --- Task 4.5: menu-bar, lookup, observe and semantic-menu helpers ---------

const HANDLE: u64 = 77;
const FOCUSED_HANDLE: u64 = 55;
const SHORTCUT_ITEM: u64 = 66;

fn node(role: &str, path: &[i64]) -> SnapshotNode {
    SnapshotNode {
        role: role.to_owned(),
        path: path.to_vec(),
        enabled: Some(true),
        actions: Vec::new(),
        host_window_id: Some(7),
    }
}

fn node_with(role: &str, path: &[i64], enabled: Option<bool>, actions: &[&str]) -> SnapshotNode {
    SnapshotNode {
        role: role.to_owned(),
        path: path.to_vec(),
        enabled,
        actions: actions.iter().map(|action| (*action).to_owned()).collect(),
        host_window_id: Some(7),
    }
}

fn menu_bar_nodes() -> Vec<SnapshotNode> {
    vec![
        node("AXMenuBar", &[]),
        node_with("AXMenuBarItem", &[0], Some(true), &["AXShowMenu"]),
    ]
}

fn non_menu_nodes() -> Vec<SnapshotNode> {
    vec![node_with("AXButton", &[], Some(true), &["AXShowMenu"])]
}

fn semantic_request(index: i64) -> SemanticMenuRequest<'static> {
    SemanticMenuRequest {
        pid: TARGET_PID,
        index,
        action: "AXShowMenu",
        window_id: Some(7),
    }
}

fn base_semantic_seams() -> SemanticMenuSeams {
    SemanticMenuSeams {
        index_error: Arc::new(|_pid, _index| None),
        snapshot_nodes: Arc::new(|_pid| Some(menu_bar_nodes())),
        cached_handle: Arc::new(|_pid, _index| Some(HANDLE)),
        fresh_snapshot: Arc::new(|_pid, _index, _node, _handle| true),
        resolve_matching: Arc::new(|_pid, _path, _handle| Ok(())),
        identity_error: Arc::new(|_node, _handle| None),
        window_error: Arc::new(|_pid, _requested, _observed| None),
        pending_guard: Arc::new(|_pid, _window, _action| None),
        focused_text_element: Arc::new(|_pid| None),
        element_equal: Arc::new(|left, right| left == right),
        selection_covers_entire_value: Arc::new(|_element| false),
        menu_item_for_shortcut: Arc::new(|_pid| None),
        perform_action: Arc::new(|_element, _action| Ok(())),
        observe_open_menu_raw: Arc::new(|_pid| Some(0)),
        update_handle: Arc::new(|_pid, _handle| {}),
        delete_handle: Arc::new(|_pid| {}),
    }
}

fn counter() -> Arc<AtomicUsize> {
    Arc::new(AtomicUsize::new(0))
}

fn flaky_resolve(calls: &Arc<AtomicUsize>) -> Result<(), String> {
    if calls.fetch_add(1, Ordering::SeqCst) == 0 {
        Ok(())
    } else {
        Err("changed".to_owned())
    }
}

fn flaky_focus(calls: &Arc<AtomicUsize>) -> Option<u64> {
    if calls.fetch_add(1, Ordering::SeqCst) == 0 {
        Some(FOCUSED_HANDLE)
    } else {
        Some(99)
    }
}

fn observe_sequence(
    values: Vec<Option<u8>>,
    calls: Arc<AtomicUsize>,
) -> impl Fn(i32) -> Option<u8> + Send + Sync {
    let queue = Arc::new(Mutex::new(VecDeque::from(values)));
    move |_pid| {
        calls.fetch_add(1, Ordering::SeqCst);
        queue
            .lock()
            .ok()
            .and_then(|mut guard| guard.pop_front())
            .flatten()
    }
}

fn sleep_recorder() -> (Arc<Mutex<Vec<Duration>>>, impl FnMut(Duration)) {
    let sleeps = Arc::new(Mutex::new(Vec::new()));
    let recorder = Arc::clone(&sleeps);
    (sleeps, move |duration| {
        let _ = recorder.lock().map(|mut list| list.push(duration));
    })
}

fn snapshot_of<T: Clone>(mutex: &Mutex<Vec<T>>) -> Vec<T> {
    mutex.lock().map(|guard| guard.clone()).unwrap_or_default()
}

#[test]
fn test_secondary_action_menu_bar_target_true_for_item_under_menu_bar() {
    // Arrange
    let nodes = menu_bar_nodes();

    // Act
    let item = snapshot_index_is_menu_bar_target(&nodes, 1);
    let bar = snapshot_index_is_menu_bar_target(&nodes, 0);

    // Assert
    assert!(item);
    assert!(!bar);
}

#[test]
fn test_secondary_action_menu_bar_target_true_for_strict_subtree_prefix() {
    // Arrange
    let nodes = vec![
        node("AXMenuBar", &[]),
        node("AXMenuBarItem", &[0]),
        node("AXMenuItem", &[0, 1]),
    ];

    // Act
    let nested = snapshot_index_is_menu_bar_target(&nodes, 2);
    let item = snapshot_index_is_menu_bar_target(&nodes, 1);
    let bar = snapshot_index_is_menu_bar_target(&nodes, 0);

    // Assert
    assert!(nested);
    assert!(item);
    assert!(!bar);
}

#[test]
fn test_secondary_action_menu_bar_target_false_for_out_of_range_unrelated_and_standalone() {
    // Arrange
    let standalone = vec![node("AXMenuBarItem", &[0])];
    let unrelated = vec![node("AXMenu", &[0]), node("AXMenuItem", &[1])];
    let empty = Vec::new();

    // Act
    let negative = snapshot_index_is_menu_bar_target(&standalone, -1);
    let high = snapshot_index_is_menu_bar_target(&standalone, 1);
    let standalone_hit = snapshot_index_is_menu_bar_target(&standalone, 0);
    let unrelated_hit = snapshot_index_is_menu_bar_target(&unrelated, 1);
    let empty_hit = snapshot_index_is_menu_bar_target(&empty, 0);

    // Assert
    assert!(!negative);
    assert!(!high);
    assert!(!standalone_hit);
    assert!(!unrelated_hit);
    assert!(!empty_hit);
}

#[test]
fn test_secondary_action_top_level_menu_bar_item_requires_bar_parent_and_role() {
    // Arrange
    let nodes = menu_bar_nodes();
    let wrong_parent = vec![node("AXMenu", &[]), node("AXMenuBarItem", &[0])];
    let empty_path = vec![node("AXMenuBarItem", &[])];

    // Act
    let top = snapshot_index_is_top_level_menu_bar_item(&nodes, 1);
    let wrong = snapshot_index_is_top_level_menu_bar_item(&wrong_parent, 1);
    let empty = snapshot_index_is_top_level_menu_bar_item(&empty_path, 0);
    let bar = snapshot_index_is_top_level_menu_bar_item(&nodes, 0);
    let out_of_range = snapshot_index_is_top_level_menu_bar_item(&nodes, 9);

    // Assert
    assert!(top);
    assert!(!wrong);
    assert!(!empty);
    assert!(!bar);
    assert!(!out_of_range);
}

#[test]
fn test_secondary_action_context_menu_root_returns_deepest_menu_ancestor() {
    // Arrange
    let nodes = vec![
        node("AXMenu", &[0]),
        node("AXMenu", &[0, 0]),
        node("AXMenuItem", &[0, 0, 1]),
    ];

    // Act
    let root = snapshot_context_menu_root(&nodes, 2);

    // Assert
    assert_eq!(root, Some(1));
}

#[test]
fn test_secondary_action_context_menu_root_excludes_non_menu_roles_menu_bar_and_bad_index() {
    // Arrange
    let button = vec![node("AXButton", &[0])];
    let menu = vec![node("AXMenu", &[0]), node("AXMenuBarItem", &[0, 0])];
    let menu_bar = menu_bar_nodes();

    // Act
    let button_root = snapshot_context_menu_root(&button, 0);
    let top_menu = snapshot_context_menu_root(&menu, 0);
    let menu_bar_item = snapshot_context_menu_root(&menu_bar, 1);
    let negative = snapshot_context_menu_root(&menu_bar, -1);
    let high = snapshot_context_menu_root(&menu_bar, 5);

    // Assert
    assert_eq!(button_root, None);
    assert_eq!(top_menu, None);
    assert_eq!(menu_bar_item, None);
    assert_eq!(negative, None);
    assert_eq!(high, None);
}

#[test]
fn test_secondary_action_cached_node_returns_in_bounds_and_none_else() {
    // Arrange
    let nodes = vec![node("AXMenuBar", &[]), node("AXMenuBarItem", &[0])];

    // Act / Assert
    assert_eq!(
        cached_node(&nodes, 0).map(|found| found.role.as_str()),
        Some("AXMenuBar")
    );
    assert_eq!(
        cached_node(&nodes, 1).map(|found| found.role.as_str()),
        Some("AXMenuBarItem")
    );
    assert_eq!(cached_node(&nodes, -1), None);
    assert_eq!(cached_node(&nodes, 2), None);
    assert_eq!(cached_node(&[], 0), None);
}

#[test]
fn test_secondary_action_cached_element_returns_hit_and_none_for_empty_or_miss() {
    // Arrange
    let elements = [(1_i64, 5_u64), (2, 6)];

    // Act / Assert
    assert_eq!(cached_element(&elements, 1), Some(5));
    assert_eq!(cached_element(&elements, 2), Some(6));
    assert_eq!(cached_element(&elements, 3), None);
    assert_eq!(cached_element(&[], 1), None);
}

#[test]
fn test_secondary_action_lookup_target_with_absent_snapshot_returns_missing_snapshot() {
    // Act
    let lookup = lookup_target_with(TARGET_PID, 0, |_pid| None, |_pid, _index| Some(HANDLE));

    // Assert
    assert_eq!(lookup, TargetLookup::MissingSnapshot);
}

#[test]
fn test_secondary_action_lookup_target_with_out_of_range_returns_typed_index_error() {
    // Arrange
    let single = vec![node("AXButton", &[])];

    // Act
    let negative = lookup_target_with(
        TARGET_PID,
        -1,
        |_pid| Some(single.clone()),
        |_pid, _index| Some(HANDLE),
    );
    let high = lookup_target_with(
        TARGET_PID,
        1,
        |_pid| Some(single),
        |_pid, _index| Some(HANDLE),
    );

    // Assert
    assert_eq!(
        negative,
        TargetLookup::IndexError("index -1 is out of range for 1 saved nodes".to_owned())
    );
    assert_eq!(
        high,
        TargetLookup::IndexError("index 1 is out of range for 1 saved nodes".to_owned())
    );
}

#[test]
fn test_secondary_action_lookup_target_with_missing_handle_returns_missing_handle() {
    // Act
    let lookup = lookup_target_with(
        TARGET_PID,
        0,
        |_pid| Some(vec![node("AXButton", &[])]),
        |_pid, _index| None,
    );

    // Assert
    assert_eq!(lookup, TargetLookup::MissingHandle);
}

#[test]
fn test_secondary_action_lookup_target_with_maps_actions_handle_and_menu_flags() {
    // Arrange
    let menu_nodes = menu_bar_nodes();
    let context_nodes = vec![
        node("AXMenu", &[0]),
        node_with("AXMenuItem", &[0, 0], Some(true), &[]),
    ];

    // Act
    let menu = lookup_target_with(
        TARGET_PID,
        1,
        |_pid| Some(menu_nodes),
        |_pid, _index| Some(HANDLE),
    );
    let context = lookup_target_with(
        TARGET_PID,
        1,
        |_pid| Some(context_nodes),
        |_pid, _index| Some(HANDLE),
    );

    // Assert
    assert_eq!(
        menu,
        TargetLookup::Target(cu_core::input::secondary_action::CachedTarget {
            element: ElementHandle(HANDLE),
            actions: vec!["AXShowMenu".to_owned()],
            menu_bar_target: true,
            context_menu_root: false,
        })
    );
    assert_eq!(
        context,
        TargetLookup::Target(cu_core::input::secondary_action::CachedTarget {
            element: ElementHandle(HANDLE),
            actions: Vec::new(),
            menu_bar_target: false,
            context_menu_root: true,
        })
    );
}

#[test]
fn test_secondary_action_classify_open_menu_observation_maps_raw_values() {
    // Act / Assert
    assert_eq!(classify_open_menu_observation(None), None);
    assert_eq!(classify_open_menu_observation(Some(0)), Some(true));
    assert_eq!(classify_open_menu_observation(Some(1)), Some(false));
    assert_eq!(classify_open_menu_observation(Some(2)), Some(false));
    assert_eq!(classify_open_menu_observation(Some(3)), Some(false));
}

#[test]
fn test_secondary_action_wait_for_open_menu_returns_true_on_initial_observed_without_sleep() {
    // Arrange
    let calls = counter();
    let observe = observe_sequence(vec![Some(0)], Arc::clone(&calls));
    let (sleeps, sleep) = sleep_recorder();

    // Act
    let appeared = wait_for_open_menu_to_appear(TARGET_PID, observe, sleep);

    // Assert
    assert!(appeared);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(snapshot_of(&sleeps), Vec::new());
}

#[test]
fn test_secondary_action_wait_for_open_menu_returns_true_on_second_poll() {
    // Arrange
    let calls = counter();
    let observe = observe_sequence(vec![Some(2), Some(0)], Arc::clone(&calls));
    let (sleeps, sleep) = sleep_recorder();

    // Act
    let appeared = wait_for_open_menu_to_appear(TARGET_PID, observe, sleep);

    // Assert
    assert!(appeared);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(snapshot_of(&sleeps), vec![OPEN_MENU_POLL_INTERVAL]);
}

#[test]
fn test_secondary_action_wait_for_open_menu_returns_false_after_five_nonzero_polls() {
    // Arrange
    let calls = counter();
    let observe = observe_sequence(
        vec![Some(1), Some(2), Some(3), Some(1), Some(2)],
        Arc::clone(&calls),
    );
    let (sleeps, sleep) = sleep_recorder();

    // Act
    let appeared = wait_for_open_menu_to_appear(TARGET_PID, observe, sleep);

    // Assert
    assert!(!appeared);
    assert_eq!(calls.load(Ordering::SeqCst), 5);
    assert_eq!(snapshot_of(&sleeps), vec![OPEN_MENU_POLL_INTERVAL; 4]);
}

#[test]
fn test_secondary_action_wait_for_open_menu_ignores_later_three_and_observes_later_zero() {
    // Arrange
    let calls = counter();
    let observe = observe_sequence(vec![Some(3), Some(3), Some(3), Some(0)], Arc::clone(&calls));
    let (sleeps, sleep) = sleep_recorder();

    // Act
    let appeared = wait_for_open_menu_to_appear(TARGET_PID, observe, sleep);

    // Assert
    assert!(appeared);
    assert_eq!(calls.load(Ordering::SeqCst), 4);
    assert_eq!(snapshot_of(&sleeps), vec![OPEN_MENU_POLL_INTERVAL; 3]);
}

#[test]
fn test_secondary_action_wait_for_open_menu_treats_unmeasurable_as_unconfirmed() {
    // Arrange
    let calls = counter();
    let observe = observe_sequence(vec![None, None, None, None, None], Arc::clone(&calls));
    let (sleeps, sleep) = sleep_recorder();

    // Act
    let appeared = wait_for_open_menu_to_appear(TARGET_PID, observe, sleep);

    // Assert
    assert!(!appeared);
    assert_eq!(calls.load(Ordering::SeqCst), 5);
    assert_eq!(snapshot_of(&sleeps), vec![OPEN_MENU_POLL_INTERVAL; 4]);
}

#[test]
fn test_secondary_action_semantic_index_error_returns_message_and_cleans_up() {
    // Arrange
    let deletes = counter();
    let delete_c = Arc::clone(&deletes);
    let performs = counter();
    let perform_c = Arc::clone(&performs);
    let mut seams = base_semantic_seams();
    seams.index_error = Arc::new(|_pid, _index| Some("index bad".to_owned()));
    seams.delete_handle = Arc::new(move |_pid| {
        delete_c.fetch_add(1, Ordering::SeqCst);
    });
    seams.perform_action = Arc::new(move |_element, _action| {
        perform_c.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(1), &seams);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("index bad"));
    assert_eq!(deletes.load(Ordering::SeqCst), 1);
    assert_eq!(performs.load(Ordering::SeqCst), 0);
}

#[test]
fn test_secondary_action_semantic_missing_snapshot_returns_identity_changed() {
    // Arrange
    let deletes = counter();
    let delete_c = Arc::clone(&deletes);
    let mut seams = base_semantic_seams();
    seams.snapshot_nodes = Arc::new(|_pid| None);
    seams.delete_handle = Arc::new(move |_pid| {
        delete_c.fetch_add(1, Ordering::SeqCst);
    });

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(1), &seams);

    // Assert
    assert_eq!(
        result.error.as_deref(),
        Some(super::ERROR_MENU_IDENTITY_CHANGED)
    );
    assert_eq!(deletes.load(Ordering::SeqCst), 1);
}

#[test]
fn test_secondary_action_semantic_out_of_range_index_returns_identity_changed() {
    // Arrange
    let seams = base_semantic_seams();

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(9), &seams);

    // Assert
    assert_eq!(
        result.error.as_deref(),
        Some(super::ERROR_MENU_IDENTITY_CHANGED)
    );
}

#[test]
fn test_secondary_action_semantic_missing_handle_returns_identity_changed() {
    // Arrange
    let mut seams = base_semantic_seams();
    seams.cached_handle = Arc::new(|_pid, _index| None);

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(1), &seams);

    // Assert
    assert_eq!(
        result.error.as_deref(),
        Some(super::ERROR_MENU_IDENTITY_CHANGED)
    );
}

#[test]
fn test_secondary_action_semantic_context_menu_root_refuses_unavailable_target() {
    // Arrange
    let mut seams = base_semantic_seams();
    seams.snapshot_nodes = Arc::new(|_pid| {
        Some(vec![
            node("AXMenu", &[0]),
            node_with("AXMenuItem", &[0, 0], Some(true), &["AXShowMenu"]),
        ])
    });

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(1), &seams);

    // Assert
    assert_eq!(
        result.error.as_deref(),
        Some(super::ERROR_MENU_TARGET_UNAVAILABLE)
    );
}

#[test]
fn test_secondary_action_semantic_fresh_snapshot_failure_returns_context_menu_changed() {
    // Arrange
    let mut seams = base_semantic_seams();
    seams.fresh_snapshot = Arc::new(|_pid, _index, _node, _handle| false);

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(1), &seams);

    // Assert
    assert_eq!(
        result.error.as_deref(),
        Some(super::ERROR_CONTEXT_MENU_CHANGED)
    );
}

#[test]
fn test_secondary_action_semantic_resolve_failure_composes_reason() {
    // Arrange
    let mut seams = base_semantic_seams();
    seams.resolve_matching = Arc::new(|_pid, _path, _handle| Err("not found".to_owned()));

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(1), &seams);

    // Assert
    assert_eq!(result.error.as_deref(), Some("menu not found; re-observe"));
}

#[test]
fn test_secondary_action_semantic_identity_error_returns_typed_refusal() {
    // Arrange
    let mut seams = base_semantic_seams();
    seams.identity_error = Arc::new(|_node, _handle| Some("drift".to_owned()));

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(1), &seams);

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("platform service unavailable")
    );
}

#[test]
fn test_secondary_action_semantic_disabled_menu_command_refuses() {
    // Arrange
    let mut seams = base_semantic_seams();
    seams.snapshot_nodes =
        Arc::new(|_pid| Some(vec![node_with("AXButton", &[], Some(false), &[])]));
    let missing_state = {
        let mut clone = seams.clone();
        clone.snapshot_nodes = Arc::new(|_pid| Some(vec![node_with("AXButton", &[], None, &[])]));
        clone
    };

    // Act
    let disabled = perform_semantic_menu_action_with(&semantic_request(0), &seams);
    let unavailable = perform_semantic_menu_action_with(&semantic_request(0), &missing_state);

    // Assert
    assert_eq!(
        disabled.error.as_deref(),
        Some(super::ERROR_MENU_COMMAND_DISABLED)
    );
    assert_eq!(
        unavailable.error.as_deref(),
        Some(super::ERROR_MENU_COMMAND_DISABLED)
    );
}

#[test]
fn test_secondary_action_semantic_top_level_menu_bar_item_bypasses_enablement() {
    // Arrange
    let mut seams = base_semantic_seams();
    seams.snapshot_nodes = Arc::new(|_pid| {
        Some(vec![
            node("AXMenuBar", &[]),
            node_with("AXMenuBarItem", &[0], None, &[]),
        ])
    });

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(1), &seams);

    // Assert
    assert_eq!(result, confirmed_menu_result());
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
    assert_eq!(result.effect.as_deref(), Some("confirmed"));
    assert_eq!(result.used_backend.as_deref(), Some("ax_menu_command"));
    assert_eq!(result.message, None);
    assert_eq!(result.verification_required, None);
}

#[test]
fn test_secondary_action_semantic_window_error_returns_its_message() {
    // Arrange
    let mut seams = base_semantic_seams();
    seams.window_error = Arc::new(|_pid, _requested, _observed| Some("window mismatch".to_owned()));

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(1), &seams);

    // Assert
    assert_eq!(result.error.as_deref(), Some("window mismatch"));
}

#[test]
fn test_secondary_action_semantic_pending_guard_returns_verbatim() {
    // Arrange
    let marker = OkResult {
        error_code: None,
        recovery: None,
        ax_error: None,
        ok: false,
        error: Some("pending editor write".to_owned()),
        editor_write_diagnosis: None,
        selected_text: None,
        occluded: None,
        verified: None,
        verification_required: None,
        effect: None,
        message: None,
        used_backend: None,
        foreground_changed: None,
        user_intervened: None,
        window_id: None,
        window_ready: None,
        reused_existing: None,
    };
    let deletes = counter();
    let delete_c = Arc::clone(&deletes);
    let marker_c = marker.clone();
    let mut seams = base_semantic_seams();
    seams.pending_guard = Arc::new(move |_pid, _window, _action| Some(marker_c.clone()));
    seams.delete_handle = Arc::new(move |_pid| {
        delete_c.fetch_add(1, Ordering::SeqCst);
    });

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(1), &seams);

    // Assert
    assert_eq!(result, marker);
    assert_eq!(deletes.load(Ordering::SeqCst), 1);
}

#[test]
fn test_secondary_action_semantic_rerevalidate_failure_returns_changed_during_validation() {
    // Arrange
    let calls = counter();
    let calls_c = Arc::clone(&calls);
    let mut seams = base_semantic_seams();
    seams.resolve_matching = Arc::new(move |_pid, _path, _handle| flaky_resolve(&calls_c));

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(1), &seams);

    // Assert
    assert_eq!(
        result.error.as_deref(),
        Some(super::ERROR_MENU_CHANGED_DURING_VALIDATION)
    );
}

#[test]
fn test_secondary_action_semantic_perform_action_failure_returns_error() {
    // Arrange
    let updates = counter();
    let update_c = Arc::clone(&updates);
    let mut seams = base_semantic_seams();
    seams.perform_action = Arc::new(|_element, _action| Err(PlatformError::Denied));
    seams.update_handle = Arc::new(move |_pid, _handle| {
        update_c.fetch_add(1, Ordering::SeqCst);
    });

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(1), &seams);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("permission denied"));
    assert_eq!(updates.load(Ordering::SeqCst), 0);
}

#[test]
fn test_secondary_action_semantic_menu_bar_observed_returns_confirmed() {
    // Arrange
    let observes = counter();
    let observe_c = Arc::clone(&observes);
    let updates = counter();
    let update_c = Arc::clone(&updates);
    let mut seams = base_semantic_seams();
    seams.observe_open_menu_raw = Arc::new(move |_pid| {
        observe_c.fetch_add(1, Ordering::SeqCst);
        Some(0)
    });
    seams.update_handle = Arc::new(move |_pid, _handle| {
        update_c.fetch_add(1, Ordering::SeqCst);
    });

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(1), &seams);

    // Assert
    assert_eq!(result, confirmed_menu_result());
    assert_eq!(observes.load(Ordering::SeqCst), 1);
    assert_eq!(updates.load(Ordering::SeqCst), 1);
}

#[test]
fn test_secondary_action_semantic_menu_bar_unconfirmed_returns_108_message() {
    // Arrange
    let mut seams = base_semantic_seams();
    seams.observe_open_menu_raw = Arc::new(|_pid| Some(2));

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(1), &seams);

    // Assert
    assert_eq!(
        result,
        unverifiable_menu_result(super::MENU_ACTION_DELIVERED_MENU_BAR)
    );
    assert!(result.ok);
    assert_eq!(result.verified, Some(false));
    assert_eq!(result.verification_required.as_deref(), Some("screenshot"));
    assert_eq!(result.effect.as_deref(), Some("unverifiable"));
    assert_eq!(result.used_backend.as_deref(), Some("ax_menu_command"));
    assert_eq!(
        result.message.as_deref(),
        Some(
            "menu action delivered; get_app_state will expose this menu's semantic commands even without visible geometry"
        )
    );
}

#[test]
fn test_secondary_action_semantic_menu_bar_observe_unavailable_returns_108_message() {
    // Arrange
    let mut seams = base_semantic_seams();
    seams.observe_open_menu_raw = Arc::new(|_pid| None);

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(1), &seams);

    // Assert
    assert_eq!(
        result.message.as_deref(),
        Some(
            "menu action delivered; get_app_state will expose this menu's semantic commands even without visible geometry"
        )
    );
}

#[test]
fn test_secondary_action_semantic_non_menu_bar_returns_73_message_without_observe() {
    // Arrange
    let observes = counter();
    let observe_c = Arc::clone(&observes);
    let mut seams = base_semantic_seams();
    seams.snapshot_nodes = Arc::new(|_pid| Some(non_menu_nodes()));
    seams.observe_open_menu_raw = Arc::new(move |_pid| {
        observe_c.fetch_add(1, Ordering::SeqCst);
        Some(0)
    });

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(0), &seams);

    // Assert
    assert_eq!(
        result.message.as_deref(),
        Some("menu action delivered once; verify the requested effect before continuing")
    );
    assert_eq!(observes.load(Ordering::SeqCst), 0);
}

#[test]
fn test_secondary_action_semantic_shortcut_bypass_confirms_when_focus_matches() {
    // Arrange
    let mut request = semantic_request(0);
    request.action = "AXShowMenu";
    let mut seams = base_semantic_seams();
    seams.snapshot_nodes = Arc::new(|_pid| Some(non_menu_nodes()));
    seams.cached_handle = Arc::new(|_pid, _index| Some(HANDLE));
    seams.focused_text_element = Arc::new(|_pid| Some(FOCUSED_HANDLE));
    seams.selection_covers_entire_value = Arc::new(|element| element == FOCUSED_HANDLE);
    seams.menu_item_for_shortcut = Arc::new(|_pid| Some(HANDLE));

    // Act
    let result = perform_semantic_menu_action_with(&request, &seams);

    // Assert
    assert_eq!(result, confirmed_menu_result());
}

#[test]
fn test_secondary_action_semantic_shortcut_bypass_requires_still_focused_focus() {
    // Arrange
    let calls = counter();
    let calls_c = Arc::clone(&calls);
    let mut seams = base_semantic_seams();
    seams.snapshot_nodes = Arc::new(|_pid| Some(non_menu_nodes()));
    seams.focused_text_element = Arc::new(move |_pid| flaky_focus(&calls_c));
    seams.selection_covers_entire_value = Arc::new(|_element| true);
    seams.menu_item_for_shortcut = Arc::new(|_pid| Some(HANDLE));

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(0), &seams);

    // Assert
    assert_eq!(
        result.message.as_deref(),
        Some("menu action delivered once; verify the requested effect before continuing")
    );
}

#[test]
fn test_secondary_action_semantic_shortcut_bypass_requires_full_selection() {
    // Arrange
    let mut seams = base_semantic_seams();
    seams.snapshot_nodes = Arc::new(|_pid| Some(non_menu_nodes()));
    seams.focused_text_element = Arc::new(|_pid| Some(FOCUSED_HANDLE));
    seams.selection_covers_entire_value = Arc::new(|_element| false);
    seams.menu_item_for_shortcut = Arc::new(|_pid| Some(HANDLE));

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(0), &seams);

    // Assert
    assert_eq!(
        result.message.as_deref(),
        Some("menu action delivered once; verify the requested effect before continuing")
    );
}

#[test]
fn test_secondary_action_semantic_shortcut_bypass_requires_matching_shortcut_item() {
    // Arrange
    let mut missing = base_semantic_seams();
    missing.snapshot_nodes = Arc::new(|_pid| Some(non_menu_nodes()));
    missing.focused_text_element = Arc::new(|_pid| Some(FOCUSED_HANDLE));
    missing.selection_covers_entire_value = Arc::new(|_element| true);
    missing.menu_item_for_shortcut = Arc::new(|_pid| None);
    let mut mismatched = missing.clone();
    mismatched.menu_item_for_shortcut = Arc::new(|_pid| Some(SHORTCUT_ITEM));

    // Act
    let missing_result = perform_semantic_menu_action_with(&semantic_request(0), &missing);
    let mismatched_result = perform_semantic_menu_action_with(&semantic_request(0), &mismatched);

    // Assert
    assert_eq!(
        missing_result.message.as_deref(),
        Some("menu action delivered once; verify the requested effect before continuing")
    );
    assert_eq!(
        mismatched_result.message.as_deref(),
        Some("menu action delivered once; verify the requested effect before continuing")
    );
}

#[test]
fn test_secondary_action_semantic_shortcut_bypass_requires_pre_delivery_focus() {
    // Arrange
    let calls = counter();
    let calls_c = Arc::clone(&calls);
    let mut seams = base_semantic_seams();
    seams.snapshot_nodes = Arc::new(|_pid| Some(non_menu_nodes()));
    seams.focused_text_element = Arc::new(move |_pid| {
        calls_c.fetch_add(1, Ordering::SeqCst);
        None
    });
    seams.selection_covers_entire_value = Arc::new(|_element| true);
    seams.menu_item_for_shortcut = Arc::new(|_pid| Some(HANDLE));

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(0), &seams);

    // Assert
    assert_eq!(
        result.message.as_deref(),
        Some("menu action delivered once; verify the requested effect before continuing")
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn test_secondary_action_semantic_result_builders_match_contract() {
    // Act
    let confirmed = confirmed_menu_result();
    let unverifiable = unverifiable_menu_result("message");

    // Assert
    assert!(confirmed.ok);
    assert_eq!(confirmed.verified, Some(true));
    assert_eq!(confirmed.effect.as_deref(), Some("confirmed"));
    assert_eq!(confirmed.used_backend.as_deref(), Some("ax_menu_command"));
    assert!(unverifiable.ok);
    assert_eq!(unverifiable.verified, Some(false));
    assert_eq!(unverifiable.effect.as_deref(), Some("unverifiable"));
    assert_eq!(
        unverifiable.verification_required.as_deref(),
        Some("screenshot")
    );
    assert_eq!(unverifiable.message.as_deref(), Some("message"));
}

#[test]
fn test_secondary_action_menu_bar_target_false_for_item_with_empty_path() {
    // Arrange
    let nodes = vec![node("AXMenuBarItem", &[])];

    // Act
    let target = snapshot_index_is_menu_bar_target(&nodes, 0);

    // Assert
    assert!(!target);
}

#[test]
fn test_secondary_action_context_menu_root_excludes_menu_bar_subtree_item() {
    // Arrange
    let nodes = vec![
        node("AXMenuBar", &[]),
        node("AXMenuBarItem", &[0]),
        node("AXMenu", &[0, 0]),
        node("AXMenuItem", &[0, 0, 0]),
    ];

    // Act
    let root = snapshot_context_menu_root(&nodes, 3);

    // Assert
    assert_eq!(root, None);
}

#[test]
fn test_secondary_action_semantic_shortcut_bypass_requires_current_focus() {
    // Arrange
    let calls = counter();
    let calls_c = Arc::clone(&calls);
    let mut seams = base_semantic_seams();
    seams.snapshot_nodes = Arc::new(|_pid| Some(non_menu_nodes()));
    seams.cached_handle = Arc::new(|_pid, _index| Some(HANDLE));
    seams.focused_text_element = Arc::new(move |_pid| {
        (calls_c.fetch_add(1, Ordering::SeqCst) == 0).then_some(FOCUSED_HANDLE)
    });
    seams.selection_covers_entire_value = Arc::new(|_element| true);
    seams.menu_item_for_shortcut = Arc::new(|_pid| Some(HANDLE));

    // Act
    let result = perform_semantic_menu_action_with(&semantic_request(0), &seams);

    // Assert
    assert_eq!(
        result.message.as_deref(),
        Some("menu action delivered once; verify the requested effect before continuing")
    );
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn test_secondary_action_system_early_paths_are_safe_without_live_targets() {
    // Arrange
    let target = node("AXButton", &[]);

    // Act
    let fresh = super::system_fresh_snapshot(0, 0, &target, u64::MAX);
    let resolve = super::system_resolve_matching(0, &[], u64::MAX);
    let perform = super::system_perform_action(0, ElementHandle(u64::MAX), "AXPress");
    let focused = super::system_focused_text_element(0);
    let host_window = super::system_host_window_id(0, ElementHandle(u64::MAX));
    let cached = super::system_cached_handle(0, 0);
    let snapshot = super::system_snapshot_nodes(0);
    let lookup = super::system_lookup_target(0, 0);

    // Assert
    assert!(!fresh);
    assert_eq!(resolve, Err("invalid platform handle".to_owned()));
    assert_eq!(perform, Err(PlatformError::Unavailable));
    assert_eq!(focused, None);
    assert_eq!(host_window, None);
    assert_eq!(cached, None);
    assert_eq!(snapshot, None);
    assert_eq!(lookup, TargetLookup::MissingSnapshot);
}

#[test]
fn test_secondary_action_handles_equal_matches_identical_and_missing_handles() {
    // Act
    let identical = super::handles_equal(7, 7);
    let missing = super::handles_equal(u64::MAX - 1, u64::MAX);

    // Assert
    assert!(identical);
    assert!(!missing);
}

#[test]
fn test_secondary_action_system_index_error_reports_missing_snapshot() {
    // Act
    let message = super::system_index_error(0, 0);

    // Assert
    assert!(matches!(message, Some(text) if !text.is_empty()));
}

#[test]
fn test_secondary_action_snapshot_exposes_open_menu_detects_menu_role() {
    // Arrange
    let open = vec![node("AXMenuBar", &[]), node("AXMenu", &[0])];
    let closed = vec![node("AXMenuBar", &[]), node("AXMenuBarItem", &[0])];
    let empty = Vec::new();

    // Act / Assert
    assert!(snapshot_exposes_open_menu(&open));
    assert!(!snapshot_exposes_open_menu(&closed));
    assert!(!snapshot_exposes_open_menu(&empty));
}

#[test]
fn test_secondary_action_open_menu_raw_observation_maps_snapshot_presence() {
    // Arrange
    let open = vec![node("AXMenu", &[0])];
    let closed = vec![node("AXButton", &[])];

    // Act
    let observed = open_menu_raw_observation(Some(&open));
    let closed_raw = open_menu_raw_observation(Some(&closed));
    let missing_raw = open_menu_raw_observation(None);

    // Assert
    assert_eq!(observed, OPEN_MENU_OBSERVED);
    assert_eq!(closed_raw, 1);
    assert_eq!(missing_raw, 1);
    assert_eq!(classify_open_menu_observation(Some(observed)), Some(true));
    assert_eq!(
        classify_open_menu_observation(Some(closed_raw)),
        Some(false)
    );
    assert_eq!(
        classify_open_menu_observation(Some(missing_raw)),
        Some(false)
    );
}

#[test]
fn test_secondary_action_system_observe_open_menu_returns_some_false_without_snapshot() {
    // Arrange
    let pid = 987_654;
    let host = MacSecondaryActionHost::system();

    // Act
    let observed = host.observe_open_menu(pid);
    let raw = super::system_observe_open_menu_raw(pid);

    // Assert
    assert_eq!(observed, Some(false));
    assert_eq!(raw, Some(1));
}

#[test]
fn test_secondary_action_system_native_sheet_blocked_missing_handle_is_true() {
    // Arrange
    let host = MacSecondaryActionHost::system();

    // Act
    let blocked = host.native_sheet_blocked(TARGET_PID, 1, ElementHandle(u64::MAX));

    // Assert
    assert_eq!(blocked, Some(true));
}

#[test]
fn test_secondary_action_native_sheet_blocked_with_target_sheets_blocks() {
    // Arrange
    let window_looked_up = std::cell::Cell::new(false);

    // Act
    let blocked = native_sheet_blocked_with(
        Some(1_u32),
        |_target| Some(7),
        |_window_id| {
            window_looked_up.set(true);
            Some(2_u32)
        },
        |_target| AxSheetsState::PresentOrInvalid,
    );

    // Assert
    assert!(blocked);
    assert!(!window_looked_up.get());
}

#[test]
fn test_secondary_action_native_sheet_blocked_with_host_window_sheets_blocks() {
    // Act
    let blocked = native_sheet_blocked_with(
        Some(1_u32),
        |_target| Some(7),
        |window_id| (window_id == 7).then_some(2_u32),
        |handle| match *handle {
            2 => AxSheetsState::PresentOrInvalid,
            _ => AxSheetsState::Empty,
        },
    );

    // Assert
    assert!(blocked);
}

#[test]
fn test_secondary_action_native_sheet_blocked_with_empty_sheets_allows() {
    // Act
    let empty = native_sheet_blocked_with(
        Some(1_u32),
        |_target| Some(7),
        |_window_id| Some(2_u32),
        |_handle| AxSheetsState::Empty,
    );

    // Assert
    assert!(!empty);
}

#[test]
fn test_secondary_action_native_sheet_blocked_with_error_blocks() {
    // Act
    let target_error = native_sheet_blocked_with(
        Some(1_u32),
        |_target| Some(7),
        |_window_id| Some(2_u32),
        |_handle| AxSheetsState::Error(-1),
    );
    let window_error = native_sheet_blocked_with(
        Some(1_u32),
        |_target| Some(7),
        |_window_id| Some(2_u32),
        |handle| match *handle {
            1 => AxSheetsState::Empty,
            _ => AxSheetsState::Error(-25204),
        },
    );

    // Assert
    assert!(target_error);
    assert!(window_error);
}

#[test]
fn test_secondary_action_native_sheet_blocked_with_missing_target_blocks() {
    // Act
    let missing_target = native_sheet_blocked_with(
        None::<u32>,
        |_target| Some(7),
        |_window_id| Some(2_u32),
        |_handle| AxSheetsState::Empty,
    );

    // Assert
    assert!(missing_target);
}

#[test]
fn test_secondary_action_native_sheet_blocked_with_missing_host_window_blocks() {
    // Act
    let missing_host = native_sheet_blocked_with(
        Some(1_u32),
        |_target| None,
        |_window_id| Some(2_u32),
        |_handle| AxSheetsState::Empty,
    );
    let missing_window = native_sheet_blocked_with(
        Some(1_u32),
        |_target| Some(7),
        |_window_id| None,
        |_handle| AxSheetsState::Empty,
    );

    // Assert
    assert!(missing_host);
    assert!(missing_window);
}

fn seeded_pending_scope(pid: i32, window_id: Option<u32>) -> Scope {
    Scope {
        pid,
        launch_date: LaunchDate::from_bits(11),
        window: window_id.map(|id| id.to_string()),
    }
}

#[test]
fn test_secondary_action_semantic_pending_guard_with_allows_empty_table() {
    // Arrange
    let mut pending = PendingEditorWrites::new();

    // Act
    let result = semantic_pending_guard_with(&mut pending, TARGET_PID, Some(9), 11);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_secondary_action_semantic_pending_guard_with_blocks_seeded_scope() {
    // Arrange
    let mut pending = PendingEditorWrites::new();
    let scope = seeded_pending_scope(TARGET_PID, Some(9));
    let _id = pending.record_unverified(scope, Operation::Other);

    // Act
    let result = semantic_pending_guard_with(&mut pending, TARGET_PID, Some(9), 11);

    // Assert
    assert!(matches!(result, Some(result) if !result.ok && result.error.is_some()));
}

#[test]
fn test_secondary_action_semantic_pending_guard_with_allows_other_window() {
    // Arrange
    let mut pending = PendingEditorWrites::new();
    let scope = seeded_pending_scope(TARGET_PID, Some(9));
    let _id = pending.record_unverified(scope, Operation::Other);

    // Act
    let result = semantic_pending_guard_with(&mut pending, TARGET_PID, Some(10), 11);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_secondary_action_system_semantic_pending_guard_blocks_seeded_scope() {
    // Arrange
    let pid = 424_242;
    let bits = crate::ffi::running_application_launch_date_bits(pid).unwrap_or(0);
    let scope = Scope {
        pid,
        launch_date: LaunchDate::from_bits(bits),
        window: Some("9".to_owned()),
    };
    let pending = Mutex::new(PendingEditorWrites::new());
    pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .record_unverified(scope, Operation::Other);

    // Act
    let blocked = super::system_semantic_pending_guard(&pending, pid, Some(9));
    let other_window = super::system_semantic_pending_guard(&pending, pid, Some(10));

    // Assert
    assert!(matches!(blocked, Some(result) if !result.ok && result.error.is_some()));
    assert_eq!(other_window, None);
}

#[test]
fn test_secondary_action_mac_host_with_pending_blocks_the_semantic_menu_action() {
    // Arrange
    let pid = 424_243;
    let bits = crate::ffi::running_application_launch_date_bits(pid).unwrap_or(0);
    let scope = Scope {
        pid,
        launch_date: LaunchDate::from_bits(bits),
        window: Some("9".to_owned()),
    };
    let pending = Arc::new(Mutex::new(PendingEditorWrites::new()));
    pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .record_unverified(scope, Operation::Other);
    let host = MacSecondaryActionHost::system_with_pending(Arc::clone(&pending));

    // Act
    let result = host.perform_semantic_menu_action(pid, 1, "AXShowMenu", Some(9));

    // Assert
    assert!(!result.ok);
    assert!(
        result
            .error
            .as_deref()
            .is_some_and(|error| error.starts_with("pending editor write "))
    );
}

#[test]
fn test_secondary_action_wait_for_open_menu_first_three_normalizes_to_two() {
    // Arrange
    assert_eq!(OPEN_MENU_POLL_INTERVAL, Duration::from_millis(80));
    assert_eq!(OPEN_MENU_POLL_SLEEPS, 4);
    let calls = counter();
    let observe = observe_sequence(
        vec![Some(3), Some(2), Some(2), Some(2), Some(2)],
        Arc::clone(&calls),
    );
    let (sleeps, sleep) = sleep_recorder();

    // Act
    let appeared = wait_for_open_menu_to_appear(TARGET_PID, observe, sleep);

    // Assert
    assert!(!appeared);
    assert_eq!(calls.load(Ordering::SeqCst), 5);
    assert_eq!(snapshot_of(&sleeps), vec![OPEN_MENU_POLL_INTERVAL; 4]);
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the system-state subscription registry, observer and results.

use std::cell::{Cell, RefCell};
use std::io;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};

use super::{
    ERROR_CODE_INVALID_ARGUMENTS, ERROR_CODE_OBSERVER_UNAVAILABLE,
    ERROR_CODE_SUBSCRIPTION_CAPACITY, ERROR_CODE_SUBSCRIPTION_NOT_FOUND,
    ERROR_CODE_TARGET_NOT_FOUND, ERROR_GET_REQUIRES_SUBSCRIPTION_ID,
    ERROR_INVALID_SUBSCRIPTION_ARGUMENTS, ERROR_NO_TARGET_APP, ERROR_OBSERVER_UNAVAILABLE,
    ERROR_SUBSCRIPTION_CAPACITY, ERROR_SUBSCRIPTION_NOT_FOUND,
    ERROR_UNSUBSCRIBE_REQUIRES_SUBSCRIPTION_ID, FocusState, FrontmostState, GetArgs,
    MAX_OBSERVER_SUBSCRIBERS, MAX_SUBSCRIPTIONS, OwnerRelease, Registry, SharedSystemStateObserver,
    State, SubscribeArgs, SubscriptionOwner, SystemStateError, SystemStateNotification,
    SystemStateObserver, SystemStateSnapshot, SystemStateTarget, ToolResult, UnsubscribeArgs, get,
    get_from_arguments, run_observer_updates, subscribe, subscribe_from_arguments, unsubscribe,
    unsubscribe_from_arguments,
};
use crate::platform::{AppEntry, MockProcessAndWindows, PlatformError};

fn snapshot(reason: Option<&str>, revision: u64) -> SystemStateSnapshot {
    SystemStateSnapshot {
        focus: FocusState {
            app_is_frontmost: true,
            ax_available: true,
            focused_element_role: Some("AXButton".to_owned()),
            focused_element_subrole: None,
            focused_window_role: Some("AXWindow".to_owned()),
            focused_window_title: Some("Notes".to_owned()),
            menu_open: false,
            panel_visible: false,
            process_alive: true,
            registration_issues: Vec::new(),
            window_count: 2,
        },
        frontmost: FrontmostState {
            bundle_id: Some("com.example.app".to_owned()),
            name: Some("Example".to_owned()),
            pid: Some(42),
        },
        latest_reason: reason.map(str::to_owned),
        observed_at: 12.5,
        revision,
    }
}

fn owner(context: &str, connection: &str) -> SubscriptionOwner {
    SubscriptionOwner {
        observation_context: context.to_owned(),
        connection_id: connection.to_owned(),
    }
}

fn factory_for<'a>(
    observer: Arc<SharedSystemStateObserver>,
    starts: &'a Cell<usize>,
) -> impl Fn(&SystemStateTarget) -> Option<Arc<dyn SystemStateObserver>> + 'a {
    move |_target| {
        starts.set(starts.get() + 1);
        Some(Arc::clone(&observer) as Arc<dyn SystemStateObserver>)
    }
}

fn keys(value: &Value) -> Vec<String> {
    let mut names: Vec<String> = value
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default();
    names.sort();
    names
}

#[test]
fn test_system_state_error_codes_and_messages_are_exact() {
    assert_eq!(
        (
            SystemStateError::InvalidSubscriptionArguments.message(),
            SystemStateError::InvalidSubscriptionArguments.code(),
        ),
        (
            "invalid system state subscription arguments",
            "invalid_arguments"
        )
    );
    assert_eq!(
        (
            SystemStateError::GetRequiresSubscriptionId.message(),
            SystemStateError::GetRequiresSubscriptionId.code(),
        ),
        (
            "get_system_state requires a valid subscription_id",
            "invalid_arguments"
        )
    );
    assert_eq!(
        (
            SystemStateError::UnsubscribeRequiresSubscriptionId.message(),
            SystemStateError::UnsubscribeRequiresSubscriptionId.code(),
        ),
        (
            "unsubscribe_system_state requires a valid subscription_id",
            "invalid_arguments"
        )
    );
    assert_eq!(
        (
            SystemStateError::TargetNotFound.message(),
            SystemStateError::TargetNotFound.code(),
        ),
        (
            "no target app for system state subscription",
            "target_not_found"
        )
    );
    assert_eq!(
        (
            SystemStateError::ObserverUnavailable.message(),
            SystemStateError::ObserverUnavailable.code(),
        ),
        (
            "system state observer is unavailable",
            "observer_unavailable"
        )
    );
    assert_eq!(
        (
            SystemStateError::SubscriptionCapacity.message(),
            SystemStateError::SubscriptionCapacity.code(),
        ),
        (
            "system state subscription capacity reached; unsubscribe unused targets",
            "subscription_capacity"
        )
    );
    assert_eq!(
        (
            SystemStateError::SubscriptionNotFound.message(),
            SystemStateError::SubscriptionNotFound.code(),
        ),
        (
            "system state subscription was not found for this client",
            "subscription_not_found"
        )
    );
    assert_eq!(
        SystemStateError::ObserverUnavailable.to_string(),
        "system state observer is unavailable"
    );
    assert_eq!(
        (
            ERROR_INVALID_SUBSCRIPTION_ARGUMENTS.len(),
            ERROR_GET_REQUIRES_SUBSCRIPTION_ID.len(),
            ERROR_UNSUBSCRIBE_REQUIRES_SUBSCRIPTION_ID.len(),
            ERROR_NO_TARGET_APP.len(),
            ERROR_OBSERVER_UNAVAILABLE.len(),
            ERROR_SUBSCRIPTION_CAPACITY.len(),
            ERROR_SUBSCRIPTION_NOT_FOUND.len(),
        ),
        (43, 49, 57, 43, 36, 70, 55)
    );
    assert_eq!(
        (
            ERROR_CODE_INVALID_ARGUMENTS,
            ERROR_CODE_TARGET_NOT_FOUND,
            ERROR_CODE_OBSERVER_UNAVAILABLE,
            ERROR_CODE_SUBSCRIPTION_CAPACITY,
            ERROR_CODE_SUBSCRIPTION_NOT_FOUND,
        ),
        (
            "invalid_arguments",
            "target_not_found",
            "observer_unavailable",
            "subscription_capacity",
            "subscription_not_found",
        )
    );
    assert_eq!((MAX_SUBSCRIPTIONS, MAX_OBSERVER_SUBSCRIBERS), (0x10, 0x40));
}

#[test]
fn test_system_state_decode_subscribe_arguments()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let empty = subscribe_from_arguments(&Map::new())?;
    let both = subscribe_from_arguments(&Map::from_iter([
        ("app".to_owned(), json!("com.example.app")),
        ("pid".to_owned(), json!(42)),
    ]))?;
    let bad = subscribe_from_arguments(&Map::from_iter([("pid".to_owned(), json!("bad"))]));

    assert_eq!(
        empty,
        SubscribeArgs {
            app: None,
            pid: None
        }
    );
    assert_eq!(
        both,
        SubscribeArgs {
            app: Some("com.example.app".to_owned()),
            pid: Some(42)
        }
    );
    assert_eq!(bad, Err(SystemStateError::InvalidSubscriptionArguments));
    Ok(())
}

#[test]
fn test_system_state_decode_get_and_unsubscribe_arguments()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let get_ok = get_from_arguments(&Map::from_iter([(
        "subscription_id".to_owned(),
        json!("sub-1"),
    )]))?;
    let unsubscribe_ok = unsubscribe_from_arguments(&Map::from_iter([(
        "subscription_id".to_owned(),
        json!("sub-1"),
    )]))?;
    let get_missing = get_from_arguments(&Map::new());
    let get_empty =
        get_from_arguments(&Map::from_iter([("subscription_id".to_owned(), json!(""))]));
    let get_blank = get_from_arguments(&Map::from_iter([(
        "subscription_id".to_owned(),
        json!("   "),
    )]));
    let unsubscribe_missing = unsubscribe_from_arguments(&Map::new());
    let unsubscribe_empty =
        unsubscribe_from_arguments(&Map::from_iter([("subscription_id".to_owned(), json!(""))]));

    assert_eq!(
        get_ok,
        GetArgs {
            subscription_id: "sub-1".to_owned()
        }
    );
    assert_eq!(
        unsubscribe_ok,
        UnsubscribeArgs {
            subscription_id: "sub-1".to_owned()
        }
    );
    assert_eq!(
        get_missing,
        Err(SystemStateError::GetRequiresSubscriptionId)
    );
    assert_eq!(get_empty, Err(SystemStateError::GetRequiresSubscriptionId));
    assert_eq!(get_blank, Err(SystemStateError::GetRequiresSubscriptionId));
    assert_eq!(
        unsubscribe_missing,
        Err(SystemStateError::UnsubscribeRequiresSubscriptionId)
    );
    assert_eq!(
        unsubscribe_empty,
        Err(SystemStateError::UnsubscribeRequiresSubscriptionId)
    );
    Ok(())
}

#[test]
fn test_system_state_result_values_have_the_fixture_keys() {
    let state = snapshot(Some("frontmost_changed"), 1);
    let subscribe_value =
        ToolResult::subscribe_success("sub-1".to_owned(), state.clone()).into_value();
    let get_value = ToolResult::subscribe_success("sub-1".to_owned(), state.clone()).into_value();
    let unsubscribe_value = ToolResult::unsubscribe_success("sub-1".to_owned()).into_value();
    let failure_value = ToolResult::failure(SystemStateError::SubscriptionNotFound).into_value();

    assert_eq!(
        keys(&subscribe_value),
        vec!["ok", "state", "subscription_id"]
    );
    assert_eq!(keys(&get_value), vec!["ok", "state", "subscription_id"]);
    assert_eq!(keys(&unsubscribe_value), vec!["ok", "subscription_id"]);
    assert_eq!(keys(&failure_value), vec!["error", "error_code", "ok"]);
    assert_eq!(subscribe_value["ok"], json!(true));
    assert_eq!(get_value["ok"], json!(true));
    assert_eq!(unsubscribe_value["ok"], json!(true));
    assert_eq!(failure_value["ok"], json!(false));
    assert_eq!(failure_value["error"], json!(ERROR_SUBSCRIPTION_NOT_FOUND));
    assert_eq!(failure_value["error_code"], json!("subscription_not_found"));
    assert_eq!(
        keys(&subscribe_value["state"]),
        vec![
            "focus",
            "frontmost",
            "latest_reason",
            "observed_at",
            "revision",
        ]
    );
    assert_eq!(
        keys(&subscribe_value["state"]["focus"]),
        vec![
            "app_is_frontmost",
            "ax_available",
            "focused_element_role",
            "focused_element_subrole",
            "focused_window_role",
            "focused_window_title",
            "menu_open",
            "panel_visible",
            "process_alive",
            "registration_issues",
            "window_count",
        ]
    );
    assert_eq!(
        keys(&subscribe_value["state"]["frontmost"]),
        vec!["bundle_id", "name", "pid"]
    );
}

#[test]
fn test_system_state_observer_notifications_keep_only_reason_and_revision()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = SharedSystemStateObserver::new(snapshot(None, 0));
    let receiver = observer.notification_channel();
    let first = observer.apply_update(snapshot(Some("frontmost_changed"), 1));
    let received_first = receiver.recv()?;
    let second = observer.apply_update(snapshot(Some("focus_changed"), 2));
    let received_second = receiver.recv()?;
    let notification_value = serde_json::to_value(&received_second)?;
    let notification_text = serde_json::to_string(&received_second)?;

    assert_eq!(
        first,
        SystemStateNotification {
            latest_reason: Some("frontmost_changed".to_owned()),
            revision: 1,
        }
    );
    assert_eq!(received_first, first);
    assert_eq!(
        second,
        SystemStateNotification {
            latest_reason: Some("focus_changed".to_owned()),
            revision: 2,
        }
    );
    assert_eq!(received_second, second);
    assert_eq!(observer.latest_notification(), second);
    assert_eq!(keys(&notification_value), vec!["latest_reason", "revision"]);
    assert!(!notification_text.contains("screen"));
    assert!(!notification_text.contains("text"));
    assert!(!notification_text.contains("history"));
    assert!(!notification_text.contains("contents"));
    assert!(!notification_text.contains("tree_text"));
    let latest = observer.snapshot();
    assert_eq!(
        (latest.latest_reason.as_deref(), latest.revision),
        (Some("focus_changed"), 2)
    );
    Ok(())
}

#[test]
fn test_system_state_observer_invalidate_is_idempotent() {
    let observer = SharedSystemStateObserver::new(snapshot(None, 0));

    observer.invalidate();
    observer.invalidate();

    assert!(observer.is_stopped());
    assert_eq!(observer.invalidation_count(), 1);
}

#[test]
fn test_system_state_registry_existing_returns_owned_outcome_or_none()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let starts = Cell::new(0);
    let factory = factory_for(observer, &starts);
    let apps = MockProcessAndWindows::new();
    let mut registry = Registry::new();
    let first_owner = owner("ctx-1", "conn-1");
    let second_owner = owner("ctx-2", "conn-2");

    let first = subscribe(
        &mut registry,
        &first_owner,
        &SubscribeArgs::default(),
        &apps,
        &factory,
    )?;
    let existing = registry.existing(&first_owner, &SystemStateTarget::Frontmost);
    let foreign = registry.existing(&second_owner, &SystemStateTarget::Frontmost);
    let other_target = registry.existing(&first_owner, &SystemStateTarget::App { pid: 7 });

    assert_eq!(existing, Some(first.clone()));
    assert_eq!(foreign, None);
    assert_eq!(other_target, None);
    Ok(())
}

#[test]
fn test_system_state_subscribe_is_idempotent_and_shares_the_observer()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(
        Some("frontmost_changed"),
        1,
    )));
    let starts = Cell::new(0);
    let factory = factory_for(Arc::clone(&observer), &starts);
    let apps = MockProcessAndWindows::new();
    let mut registry = Registry::new();
    let first_owner = owner("ctx-1", "conn-1");
    let second_owner = owner("ctx-2", "conn-2");

    let first = subscribe(
        &mut registry,
        &first_owner,
        &SubscribeArgs::default(),
        &apps,
        &factory,
    )?;
    let repeat = subscribe(
        &mut registry,
        &first_owner,
        &SubscribeArgs::default(),
        &apps,
        &factory,
    )?;
    let second = subscribe(
        &mut registry,
        &second_owner,
        &SubscribeArgs::default(),
        &apps,
        &factory,
    )?;
    assert!(crate::uds::is_uuid(&first.subscription_id));
    assert_eq!(repeat.subscription_id, first.subscription_id);
    assert_eq!(repeat.state, first.state);
    assert_ne!(second.subscription_id, first.subscription_id);
    assert_eq!(starts.get(), 1);
    assert_eq!(registry.subscription_count(), 2);
    assert_eq!(registry.active_observer_count(), 1);
    let fetched = get(&registry, &first_owner, &first.subscription_id)?;
    assert_eq!(fetched, snapshot(Some("frontmost_changed"), 1));
    let fetched_second = get(&registry, &second_owner, &second.subscription_id)?;
    assert_eq!(fetched_second, snapshot(Some("frontmost_changed"), 1));
    let first_unsubscribe = unsubscribe(&mut registry, &first_owner, &first.subscription_id);
    let stopped_after_first = observer.is_stopped();
    let second_unsubscribe = unsubscribe(&mut registry, &second_owner, &second.subscription_id);
    assert_eq!(first_unsubscribe, Ok(()));
    assert!(!stopped_after_first);
    assert_eq!(second_unsubscribe, Ok(()));
    assert!(observer.is_stopped());
    assert_eq!(observer.invalidation_count(), 1);
    assert_eq!(registry.subscription_count(), 0);
    assert_eq!(registry.active_observer_count(), 0);
    assert_eq!(
        get(&registry, &second_owner, &second.subscription_id),
        Err(SystemStateError::SubscriptionNotFound)
    );
    Ok(())
}

#[test]
fn test_system_state_foreign_subscription_id_is_refused_without_teardown()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let starts = Cell::new(0);
    let factory = factory_for(Arc::clone(&observer), &starts);
    let apps = MockProcessAndWindows::new();
    let mut registry = Registry::new();
    let owner_a = owner("ctx-a", "conn-a");
    let owner_b = owner("ctx-b", "conn-b");

    let subscribed = subscribe(
        &mut registry,
        &owner_a,
        &SubscribeArgs::default(),
        &apps,
        &factory,
    )?;

    let foreign_get = get(&registry, &owner_b, &subscribed.subscription_id);
    let foreign_unsubscribe = unsubscribe(&mut registry, &owner_b, &subscribed.subscription_id);
    let missing_get = get(&registry, &owner_a, "00000000-0000-4000-8000-000000000000");
    let missing_unsubscribe = unsubscribe(
        &mut registry,
        &owner_a,
        "00000000-0000-4000-8000-000000000000",
    );
    let still_owned = get(&registry, &owner_a, &subscribed.subscription_id);

    assert_eq!(foreign_get, Err(SystemStateError::SubscriptionNotFound));
    assert_eq!(
        foreign_unsubscribe,
        Err(SystemStateError::SubscriptionNotFound)
    );
    assert_eq!(missing_get, Err(SystemStateError::SubscriptionNotFound));
    assert_eq!(
        missing_unsubscribe,
        Err(SystemStateError::SubscriptionNotFound)
    );
    assert!(!observer.is_stopped());
    assert_eq!(still_owned, Ok(snapshot(None, 0)));
    Ok(())
}

#[test]
fn test_system_state_subscribe_resolves_targets_and_reports_missing_app()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let starts = Cell::new(0);
    let targets = RefCell::new(Vec::new());
    let factory = |target: &SystemStateTarget| {
        starts.set(starts.get() + 1);
        targets.borrow_mut().push(target.clone());
        Some(Arc::clone(&observer) as Arc<dyn SystemStateObserver>)
    };
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Example", "com.example.app", 42)]));
    let mut registry = Registry::new();
    let owner = owner("ctx", "conn");

    let outcome = subscribe(
        &mut registry,
        &owner,
        &SubscribeArgs {
            app: Some("com.example.app".to_owned()),
            pid: None,
        },
        &apps,
        &factory,
    )?;

    assert!(crate::uds::is_uuid(&outcome.subscription_id));
    assert_eq!(starts.get(), 1);
    assert_eq!(
        targets.borrow().as_slice(),
        &[SystemStateTarget::App { pid: 42 }]
    );
    Ok(())
}

#[test]
fn test_system_state_subscribe_unknown_app_returns_target_not_found() {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let starts = Cell::new(0);
    let factory = factory_for(observer, &starts);
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    let mut registry = Registry::new();

    let result = subscribe(
        &mut registry,
        &owner("ctx", "conn"),
        &SubscribeArgs {
            app: Some("com.example.missing".to_owned()),
            pid: None,
        },
        &apps,
        &factory,
    );

    assert_eq!(result, Err(SystemStateError::TargetNotFound));
    assert_eq!(starts.get(), 0);
    assert_eq!(registry.subscription_count(), 0);
}

#[test]
fn test_system_state_subscribe_list_apps_error_returns_target_not_found() {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let starts = Cell::new(0);
    let factory = factory_for(observer, &starts);
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Err(PlatformError::Unavailable));
    let mut registry = Registry::new();

    let result = subscribe(
        &mut registry,
        &owner("ctx", "conn"),
        &SubscribeArgs {
            app: Some("com.example.missing".to_owned()),
            pid: None,
        },
        &apps,
        &factory,
    );

    assert_eq!(result, Err(SystemStateError::TargetNotFound));
    assert_eq!(starts.get(), 0);
}

#[test]
fn test_system_state_subscribe_explicit_pid_and_empty_app_target()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let starts = Cell::new(0);
    let targets = RefCell::new(Vec::new());
    let factory = |target: &SystemStateTarget| {
        starts.set(starts.get() + 1);
        targets.borrow_mut().push(target.clone());
        Some(Arc::clone(&observer) as Arc<dyn SystemStateObserver>)
    };
    let apps = MockProcessAndWindows::new();
    let mut registry = Registry::new();

    let _pid = subscribe(
        &mut registry,
        &owner("ctx-pid", "conn"),
        &SubscribeArgs {
            app: None,
            pid: Some(7),
        },
        &apps,
        &factory,
    )?;
    let _front = subscribe(
        &mut registry,
        &owner("ctx-empty", "conn"),
        &SubscribeArgs {
            app: Some(String::new()),
            pid: None,
        },
        &apps,
        &factory,
    )?;

    assert_eq!(starts.get(), 2);
    assert_eq!(
        targets.borrow().as_slice(),
        &[
            SystemStateTarget::App { pid: 7 },
            SystemStateTarget::Frontmost
        ]
    );
    Ok(())
}

#[test]
fn test_system_state_subscribe_missing_observer_returns_observer_unavailable() {
    let factory = |_target: &SystemStateTarget| None;
    let apps = MockProcessAndWindows::new();
    let mut registry = Registry::new();

    let result = subscribe(
        &mut registry,
        &owner("ctx", "conn"),
        &SubscribeArgs::default(),
        &apps,
        &factory,
    );

    assert_eq!(result, Err(SystemStateError::ObserverUnavailable));
    assert_eq!(registry.subscription_count(), 0);
}

#[test]
fn test_system_state_subscribe_enforces_subscription_capacity()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let starts = Cell::new(0);
    let factory = factory_for(Arc::clone(&observer), &starts);
    let apps = MockProcessAndWindows::new();
    let mut registry = Registry::with_capacities(1, MAX_OBSERVER_SUBSCRIBERS);
    let first_owner = owner("ctx-1", "conn-1");

    let first = subscribe(
        &mut registry,
        &first_owner,
        &SubscribeArgs::default(),
        &apps,
        &factory,
    )?;
    let repeat = subscribe(
        &mut registry,
        &first_owner,
        &SubscribeArgs::default(),
        &apps,
        &factory,
    )?;
    let second = subscribe(
        &mut registry,
        &owner("ctx-2", "conn-2"),
        &SubscribeArgs::default(),
        &apps,
        &factory,
    );

    assert_eq!(repeat.subscription_id, first.subscription_id);
    assert_eq!(second, Err(SystemStateError::SubscriptionCapacity));
    assert_eq!(starts.get(), 1);
    Ok(())
}

#[test]
fn test_system_state_subscribe_enforces_observer_subscriber_capacity()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let starts = Cell::new(0);
    let factory = factory_for(observer, &starts);
    let apps = MockProcessAndWindows::new();
    let mut registry = Registry::with_capacities(MAX_SUBSCRIPTIONS, 1);

    let _first = subscribe(
        &mut registry,
        &owner("ctx-1", "conn-1"),
        &SubscribeArgs::default(),
        &apps,
        &factory,
    )?;
    let second = subscribe(
        &mut registry,
        &owner("ctx-2", "conn-2"),
        &SubscribeArgs::default(),
        &apps,
        &factory,
    );

    assert_eq!(second, Err(SystemStateError::SubscriptionCapacity));
    assert_eq!(starts.get(), 1);
    Ok(())
}

#[test]
fn test_system_state_get_returns_latest_after_observer_update()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let starts = Cell::new(0);
    let factory = factory_for(Arc::clone(&observer), &starts);
    let apps = MockProcessAndWindows::new();
    let mut registry = Registry::new();
    let owner = owner("ctx", "conn");
    let subscribed = subscribe(
        &mut registry,
        &owner,
        &SubscribeArgs::default(),
        &apps,
        &factory,
    )?;

    observer.apply_update(snapshot(Some("frontmost_changed"), 3));
    let latest: State = get(&registry, &owner, &subscribed.subscription_id)?;

    assert_eq!(latest.latest_reason.as_deref(), Some("frontmost_changed"));
    assert_eq!(latest.revision, 3);
    assert_eq!(
        serde_json::to_value(&latest)?.as_object().map(|object| {
            let mut names: Vec<String> = object.keys().cloned().collect();
            names.sort();
            names
        }),
        Some(vec![
            "focus".to_owned(),
            "frontmost".to_owned(),
            "latest_reason".to_owned(),
            "observed_at".to_owned(),
            "revision".to_owned(),
        ])
    );
    Ok(())
}

#[test]
fn test_system_state_registry_debug_reports_counts() {
    let registry = Registry::new();
    let rendered = format!("{registry:?}");

    assert!(rendered.contains("subscriptions: 0"));
    assert!(rendered.contains("observers: 0"));
}

#[test]
fn test_system_state_subscribe_to_different_targets_starts_two_observers()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observers = RefCell::new(Vec::new());
    let factory = |target: &SystemStateTarget| {
        let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
        observers
            .borrow_mut()
            .push((target.clone(), Arc::clone(&observer)));
        Some(observer as Arc<dyn SystemStateObserver>)
    };
    let apps = MockProcessAndWindows::new();
    let mut registry = Registry::new();

    let _front = subscribe(
        &mut registry,
        &owner("ctx-1", "conn-1"),
        &SubscribeArgs::default(),
        &apps,
        &factory,
    )?;
    let _pid = subscribe(
        &mut registry,
        &owner("ctx-2", "conn-2"),
        &SubscribeArgs {
            app: None,
            pid: Some(9),
        },
        &apps,
        &factory,
    )?;

    assert_eq!(registry.subscription_count(), 2);
    assert_eq!(registry.active_observer_count(), 2);
    let started: Vec<SystemStateTarget> = observers
        .borrow()
        .iter()
        .map(|(target, _)| target.clone())
        .collect();
    assert_eq!(
        started,
        vec![
            SystemStateTarget::Frontmost,
            SystemStateTarget::App { pid: 9 }
        ]
    );
    Ok(())
}

#[test]
fn test_system_state_unsubscribe_when_observer_map_is_missing_keeps_result_ok()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let starts = Cell::new(0);
    let factory = factory_for(Arc::clone(&observer), &starts);
    let apps = MockProcessAndWindows::new();
    let mut registry = Registry::new();
    let owner = owner("ctx", "conn");
    let subscribed = subscribe(
        &mut registry,
        &owner,
        &SubscribeArgs::default(),
        &apps,
        &factory,
    )?;
    registry.observers.clear();

    let result = unsubscribe(&mut registry, &owner, &subscribed.subscription_id);

    assert_eq!(result, Ok(()));
    assert!(observer.is_stopped());
    Ok(())
}

#[test]
fn test_system_state_subscribe_reply_maps_decode_failure_to_the_fixture_error() {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let starts = Cell::new(0);
    let factory = factory_for(observer, &starts);
    let apps = MockProcessAndWindows::new();
    let mut registry = Registry::new();
    let arguments = Map::from_iter([("pid".to_owned(), json!("bad"))]);

    let value = super::subscribe_reply(
        &mut registry,
        &owner("ctx", "conn"),
        &arguments,
        &apps,
        &factory,
    );

    assert_eq!(value["ok"], json!(false));
    assert_eq!(
        value["error"],
        json!("invalid system state subscription arguments")
    );
    assert_eq!(value["error_code"], json!("invalid_arguments"));
    assert_eq!(starts.get(), 0);
}

#[test]
fn test_system_state_get_and_unsubscribe_replies_map_decode_failures() {
    let registry = Registry::new();
    let owner = owner("ctx", "conn");
    let get_value = super::get_reply(&registry, &owner, &Map::new());
    let unsubscribe_value = super::unsubscribe_reply(&mut Registry::new(), &owner, &Map::new());

    assert_eq!(get_value["ok"], json!(false));
    assert_eq!(
        get_value["error"],
        json!("get_system_state requires a valid subscription_id")
    );
    assert_eq!(get_value["error_code"], json!("invalid_arguments"));
    assert_eq!(unsubscribe_value["ok"], json!(false));
    assert_eq!(
        unsubscribe_value["error"],
        json!("unsubscribe_system_state requires a valid subscription_id")
    );
    assert_eq!(unsubscribe_value["error_code"], json!("invalid_arguments"));
}

#[test]
fn test_system_state_subscribe_reply_returns_success_and_get_and_unsubscribe()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(
        Some("frontmost_changed"),
        1,
    )));
    let starts = Cell::new(0);
    let factory = factory_for(observer, &starts);
    let apps = MockProcessAndWindows::new();
    let mut registry = Registry::new();
    let owner = owner("ctx", "conn");

    let subscribe_value =
        super::subscribe_reply(&mut registry, &owner, &Map::new(), &apps, &factory);
    let subscription_id = subscribe_value["subscription_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("missing subscription_id"))?
        .to_owned();
    let get_arguments =
        Map::from_iter([("subscription_id".to_owned(), json!(subscription_id.clone()))]);
    let get_value = super::get_reply(&registry, &owner, &get_arguments);
    let unsubscribe_value = super::unsubscribe_reply(&mut registry, &owner, &get_arguments);

    assert_eq!(subscribe_value["ok"], json!(true));
    assert_eq!(get_value["ok"], json!(true));
    assert_eq!(get_value["subscription_id"], json!(subscription_id));
    assert_eq!(unsubscribe_value["ok"], json!(true));
    assert_eq!(unsubscribe_value["subscription_id"], json!(subscription_id));
    Ok(())
}

#[test]
fn test_system_state_same_owner_different_targets_gets_distinct_subscriptions()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let starts = Cell::new(0);
    let factory = factory_for(Arc::clone(&observer), &starts);
    let apps = MockProcessAndWindows::new();
    let mut registry = Registry::new();
    let owner = owner("ctx", "conn");

    let frontmost = subscribe(
        &mut registry,
        &owner,
        &SubscribeArgs::default(),
        &apps,
        &factory,
    )?;
    let app = subscribe(
        &mut registry,
        &owner,
        &SubscribeArgs {
            app: None,
            pid: Some(7),
        },
        &apps,
        &factory,
    )?;

    assert_ne!(frontmost.subscription_id, app.subscription_id);
    assert_eq!(registry.subscription_count(), 2);
    assert_eq!(registry.active_observer_count(), 2);
    assert_eq!(starts.get(), 2);
    Ok(())
}

#[test]
fn test_system_state_observer_callback_reenters_without_deadlock()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let recorded = Arc::new(Mutex::new(Vec::new()));
    let hook = Arc::clone(&recorded);
    let weak = Arc::downgrade(&observer);
    observer.set_notification_callback(Arc::new(move |notification| {
        if let Some(observer) = weak.upgrade() {
            let latest = observer.latest_notification();
            let revision = observer.snapshot().revision;
            if let Ok(mut entries) = hook.lock() {
                entries.push((notification, latest, revision));
            }
            observer.set_notification_callback(Arc::new(|_| {}));
        }
    }));

    let returned = observer.apply_update(snapshot(Some("frontmost_changed"), 4));
    let entries = match recorded.lock() {
        Ok(guard) => guard.clone(),
        Err(_) => Vec::new(),
    };
    let second = observer.apply_update(snapshot(Some("focus_changed"), 5));

    assert_eq!(entries, vec![(returned.clone(), returned.clone(), 4)]);
    assert_eq!(
        second,
        SystemStateNotification {
            latest_reason: Some("focus_changed".to_owned()),
            revision: 5,
        }
    );
    assert_eq!(observer.latest_notification(), second);
    Ok(())
}

#[test]
fn test_system_state_notification_channel_overwrites_with_newest_only()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = SharedSystemStateObserver::new(snapshot(None, 0));
    let receiver = observer.notification_channel();

    observer.apply_update(snapshot(Some("first"), 1));
    observer.apply_update(snapshot(Some("second"), 2));
    let newest = observer.apply_update(snapshot(Some("third"), 3));

    let received = receiver.try_recv()?;
    let empty = receiver.try_recv();

    assert_eq!(received, newest);
    assert_eq!(received.revision, 3);
    assert_eq!(empty, Err(mpsc::TryRecvError::Empty));
    Ok(())
}

#[test]
fn test_system_state_notification_channel_closed_receiver_is_recorded() {
    let observer = SharedSystemStateObserver::new(snapshot(None, 0));
    let receiver = observer.notification_channel();
    drop(receiver);

    observer.apply_update(snapshot(Some("first"), 1));
    observer.apply_update(snapshot(Some("second"), 2));

    assert_eq!(observer.closed_channel_count(), 1);
    assert_eq!(
        observer.latest_notification(),
        SystemStateNotification {
            latest_reason: Some("second".to_owned()),
            revision: 2,
        }
    );
}

#[test]
fn test_system_state_observer_debug_omits_callback() {
    let observer = SharedSystemStateObserver::new(snapshot(None, 0));
    let rendered = format!("{observer:?}");

    assert!(rendered.contains("SharedSystemStateObserver"));
    assert!(rendered.contains("stopped: false"));
    assert!(!rendered.contains("callback"));
}

#[test]
fn test_system_state_release_owner_removes_all_owned_subscriptions()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let starts = Cell::new(0);
    let factory = factory_for(Arc::clone(&observer), &starts);
    let apps = MockProcessAndWindows::new();
    let mut registry = Registry::new();
    let owner = owner("ctx-1", "conn-1");
    let first = subscribe(
        &mut registry,
        &owner,
        &SubscribeArgs::default(),
        &apps,
        &factory,
    )?;
    let second = subscribe(
        &mut registry,
        &owner,
        &SubscribeArgs {
            app: None,
            pid: Some(9),
        },
        &apps,
        &factory,
    )?;

    let release = registry.release_owner(&owner);

    let mut expected_ids = vec![
        first.subscription_id.clone(),
        second.subscription_id.clone(),
    ];
    expected_ids.sort();
    assert_eq!(
        release,
        OwnerRelease {
            removed_subscriptions: expected_ids,
            stopped_observers: 2,
        }
    );
    assert_eq!(registry.subscription_count(), 0);
    assert_eq!(registry.active_observer_count(), 0);
    assert_eq!(
        get(&registry, &owner, &first.subscription_id),
        Err(SystemStateError::SubscriptionNotFound)
    );
    assert_eq!(
        get(&registry, &owner, &second.subscription_id),
        Err(SystemStateError::SubscriptionNotFound)
    );
    Ok(())
}

#[test]
fn test_system_state_release_owner_keeps_shared_observer_for_foreign_owner()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let starts = Cell::new(0);
    let factory = factory_for(Arc::clone(&observer), &starts);
    let apps = MockProcessAndWindows::new();
    let mut registry = Registry::new();
    let owner_a = owner("ctx-a", "conn-a");
    let owner_b = owner("ctx-b", "conn-b");
    let first = subscribe(
        &mut registry,
        &owner_a,
        &SubscribeArgs::default(),
        &apps,
        &factory,
    )?;
    let second = subscribe(
        &mut registry,
        &owner_b,
        &SubscribeArgs::default(),
        &apps,
        &factory,
    )?;

    let release = registry.release_owner(&owner_a);
    let still_running = get(&registry, &owner_b, &second.subscription_id);
    let after_b = registry.release_owner(&owner_b);

    assert_eq!(
        release,
        OwnerRelease {
            removed_subscriptions: vec![first.subscription_id],
            stopped_observers: 0,
        }
    );
    assert_eq!(still_running, Ok(snapshot(None, 0)));
    assert_eq!(
        after_b,
        OwnerRelease {
            removed_subscriptions: vec![second.subscription_id],
            stopped_observers: 1,
        }
    );
    assert!(observer.is_stopped());
    assert_eq!(observer.invalidation_count(), 1);
    Ok(())
}

#[test]
fn test_system_state_registry_publish_update_for_updates_owned_subscription()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let starts = Cell::new(0);
    let factory = factory_for(Arc::clone(&observer), &starts);
    let apps = MockProcessAndWindows::new();
    let mut registry = Registry::new();
    let owned = owner("ctx", "conn");
    let foreign = owner("ctx-foreign", "conn-foreign");
    let subscribed = subscribe(
        &mut registry,
        &owned,
        &SubscribeArgs::default(),
        &apps,
        &factory,
    )?;
    let updated = snapshot(Some("focus_changed"), 7);

    let published =
        registry.publish_update_for(&owned, &subscribed.subscription_id, updated.clone())?;
    let refused = registry.publish_update_for(&foreign, &subscribed.subscription_id, updated);
    let missing = registry.publish_update(&SystemStateTarget::Frontmost, snapshot(None, 9));
    let direct = registry
        .observer(&SystemStateTarget::Frontmost)
        .map(|found| found.snapshot().revision);

    assert_eq!(
        published,
        SystemStateNotification {
            latest_reason: Some("focus_changed".to_owned()),
            revision: 7,
        }
    );
    assert_eq!(refused, Err(SystemStateError::SubscriptionNotFound));
    assert_eq!(
        missing,
        Some(SystemStateNotification {
            latest_reason: None,
            revision: 9,
        })
    );
    assert_eq!(direct, Some(9));
    Ok(())
}

#[test]
fn test_system_state_run_observer_updates_applies_channel_updates()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let (sender, receiver) = mpsc::sync_channel(1);
    let handle = run_observer_updates(Arc::clone(&observer), receiver);

    sender.send(snapshot(Some("focus_changed"), 6))?;
    drop(sender);
    handle
        .join()
        .map_err(|_| io::Error::other("observer thread panicked"))?;

    assert_eq!(observer.snapshot().revision, 6);
    assert_eq!(
        observer.latest_notification().latest_reason.as_deref(),
        Some("focus_changed")
    );
    Ok(())
}

#[test]
fn test_system_state_run_observer_updates_stops_when_invalidated()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    observer.invalidate();
    let (_sender, receiver) = mpsc::sync_channel(1);

    let handle = run_observer_updates(Arc::clone(&observer), receiver);
    handle
        .join()
        .map_err(|_| io::Error::other("observer thread panicked"))?;

    assert!(observer.is_stopped());
    assert_eq!(observer.snapshot().revision, 0);
    Ok(())
}

#[test]
fn test_system_state_subscribe_reply_unknown_app_returns_target_not_found() {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let starts = Cell::new(0);
    let factory = factory_for(observer, &starts);
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    let mut registry = Registry::new();
    let arguments = Map::from_iter([("app".to_owned(), json!("Ghost"))]);

    let value = super::subscribe_reply(
        &mut registry,
        &owner("ctx", "conn"),
        &arguments,
        &apps,
        &factory,
    );

    assert_eq!(value["ok"], json!(false));
    assert_eq!(value["error"], json!(ERROR_NO_TARGET_APP));
    assert_eq!(value["error_code"], json!("target_not_found"));
    assert_eq!(starts.get(), 0);
}

#[test]
fn test_system_state_subscribe_reply_capacity_returns_subscription_capacity()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = Arc::new(SharedSystemStateObserver::new(snapshot(None, 0)));
    let starts = Cell::new(0);
    let factory = factory_for(Arc::clone(&observer), &starts);
    let apps = MockProcessAndWindows::new();
    let mut registry = Registry::with_capacities(1, MAX_OBSERVER_SUBSCRIBERS);
    let _first = subscribe(
        &mut registry,
        &owner("ctx-1", "conn-1"),
        &SubscribeArgs::default(),
        &apps,
        &factory,
    )?;

    let value = super::subscribe_reply(
        &mut registry,
        &owner("ctx-2", "conn-2"),
        &Map::new(),
        &apps,
        &factory,
    );

    assert_eq!(value["ok"], json!(false));
    assert_eq!(value["error"], json!(ERROR_SUBSCRIPTION_CAPACITY));
    assert_eq!(value["error_code"], json!("subscription_capacity"));
    assert_eq!(starts.get(), 1);
    Ok(())
}

fn poison<T: Send>(mutex: &Mutex<T>) {
    std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            let _guard = mutex
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            panic!("poison the lock");
        });
        assert!(handle.join().is_err(), "the helper thread poisons the lock");
    });
}

#[test]
fn test_system_state_observer_recovers_after_poisoned_state_and_callback_locks() {
    let observer = SharedSystemStateObserver::new(snapshot(None, 0));
    poison(&observer.state);
    poison(&observer.callback);

    let notification = observer.apply_update(snapshot(Some("focus_changed"), 4));
    let latest = observer.snapshot();

    assert_eq!(
        notification,
        SystemStateNotification {
            latest_reason: Some("focus_changed".to_owned()),
            revision: 4,
        }
    );
    assert_eq!(
        (latest.latest_reason.as_deref(), latest.revision),
        (Some("focus_changed"), 4)
    );
}

#[test]
fn test_system_state_notification_receiver_recovers_after_poisoned_slot_lock()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let observer = SharedSystemStateObserver::new(snapshot(None, 0));
    let receiver = observer.notification_channel();
    poison(receiver.slot.as_ref());

    let sent = observer.apply_update(snapshot(Some("frontmost_changed"), 5));
    let received = receiver.try_recv()?;

    assert_eq!(received, sent);
    Ok(())
}

#[test]
fn test_system_state_publish_update_for_unknown_subscription_returns_not_found() {
    // Arrange
    let registry = Registry::new();
    let owner = SubscriptionOwner::default();

    // Act
    let result = registry.publish_update_for(&owner, "missing", snapshot(None, 1));

    // Assert
    assert_eq!(result, Err(SystemStateError::SubscriptionNotFound));
}

#[test]
fn test_system_state_closed_notification_channel_counts_once() {
    // Arrange
    let observer = SharedSystemStateObserver::new(snapshot(None, 0));
    let receiver = observer.notification_channel();
    drop(receiver);

    // Act
    observer.apply_update(snapshot(Some("frontmost_changed"), 1));
    observer.apply_update(snapshot(Some("focus_changed"), 2));

    // Assert
    assert_eq!(observer.closed_channel_count(), 1);
}

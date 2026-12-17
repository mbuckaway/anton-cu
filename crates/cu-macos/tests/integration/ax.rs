// SPDX-License-Identifier: LicenseRef-Proprietary

//! `ax01`: traversal budgets and capture bounds over the test-platform fake.

use std::time::Duration;

use cu_core::clock::MockClock;
use cu_core::observation::bounds::MAX_ATTR_BYTES;
use cu_core::observation::truncation::TruncationReasons;
use cu_core::platform::{NodeAttrs, NodeRef, ObservationProvider};
use cu_core::test_platform::TestPlatform;
use cu_macos::ax::{MAX_DEPTH, TraversalBudget, TraversalMode};

fn fixed_clock(now: Duration, calls: usize) -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(calls).returning(move || now);
    clock
}

fn stepping_clock(calls: usize, start: Duration, step: Duration) -> MockClock {
    let mut clock = MockClock::new();
    let mut current = start;
    clock.expect_now().times(calls).returning(move || {
        let value = current;
        current = current.saturating_add(step);
        value
    });
    clock
}

fn walk_linear_tree(
    count: usize,
    provider: &TestPlatform,
    budget: &mut TraversalBudget<'_>,
    reasons: &mut TruncationReasons,
) -> (usize, usize) {
    let mut accepted = 0;
    let mut rejected = 0;
    for index in 0..count {
        let attrs_ok = provider.read_node_attrs(&NodeRef::new(index)).is_ok();
        if attrs_ok && budget.visit(reasons) {
            accepted += 1;
        } else {
            rejected += 1;
        }
    }
    (accepted, rejected)
}

fn over_cap_attrs() -> NodeAttrs {
    NodeAttrs {
        value: Some("a".repeat(MAX_ATTR_BYTES + 1)),
        ..NodeAttrs::default()
    }
}

#[test]
fn ax01_capture_budgets() {
    // Arrange: a synthetic 4,001-node tree over the test-platform fake with an
    // injected monotonic clock. Raw mode polls the clock on every visit.
    let clock = fixed_clock(Duration::ZERO, 4_002);
    let cancelled = || false;
    let provider = TestPlatform::new();
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    let mut reasons = TruncationReasons::new();

    // Act
    let outcome = walk_linear_tree(4_001, &provider, &mut budget, &mut reasons);

    // Assert
    assert_eq!(outcome, (4_000, 1));
    assert_eq!(budget.node_count(), 4_000);
    assert_eq!(reasons.len(), 1);
    assert_eq!(reasons.labels(), vec!["node_cap"]);
}

#[test]
fn test_ax_budget_deadline_clock_read_once_at_construction() {
    let clock = fixed_clock(Duration::from_millis(10), 1);
    let cancelled = || false;

    let budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);

    assert_eq!(budget.deadline(), Duration::from_millis(5_010));
}

#[test]
fn test_ax_budget_cancellation_is_polled_before_deadline() {
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || true;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    let mut reasons = TruncationReasons::new();

    let result = budget.can_continue(&mut reasons);

    assert!(!result);
    assert_eq!(reasons.labels(), vec!["request_cancelled"]);
}

#[test]
fn test_ax_budget_deadline_returns_time_cap_once() {
    let clock = stepping_clock(2, Duration::ZERO, Duration::from_secs(5));
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    let mut reasons = TruncationReasons::new();

    let first = budget.can_continue(&mut reasons);
    let second = budget.can_continue(&mut reasons);

    assert_eq!((first, second), (false, false));
    assert_eq!(reasons.labels(), vec!["time_cap"]);
}

#[test]
fn test_ax_budget_before_deadline_continues() {
    let clock = stepping_clock(2, Duration::ZERO, Duration::from_millis(4_999));
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    let mut reasons = TruncationReasons::new();

    let result = budget.can_continue(&mut reasons);

    assert_eq!((result, reasons.len()), (true, 0));
}

#[test]
fn test_ax_budget_byte_cap_is_latched_once() {
    let clock = fixed_clock(Duration::ZERO, 2);
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Raw, &cancelled);
    let mut reasons = TruncationReasons::new();
    let attrs = over_cap_attrs();

    let first = budget.accept(&attrs, &mut reasons);
    let second = budget.accept(&attrs, &mut reasons);

    assert_eq!((first, second), (false, false));
    assert_eq!(reasons.len(), 1);
    assert_eq!(reasons.labels(), vec!["byte_cap"]);
}

#[test]
fn test_ax_budget_depth_63_is_accepted() {
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || false;
    let budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);
    let mut reasons = TruncationReasons::new();

    let result = budget.check_depth(MAX_DEPTH, &mut reasons);

    assert_eq!((MAX_DEPTH, result, reasons.len()), (63, true, 0));
}

#[test]
fn test_ax_budget_depth_64_is_rejected_with_depth_cap() {
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || false;
    let budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);
    let mut reasons = TruncationReasons::new();

    let result = budget.check_depth(MAX_DEPTH + 1, &mut reasons);

    assert!(!result);
    assert_eq!(reasons.labels(), vec!["depth_cap"]);
}

fn clock_values(values: Vec<Duration>) -> MockClock {
    let calls = values.len();
    let mut values = values.into_iter();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(calls)
        .returning(move || values.next().unwrap_or(Duration::MAX));
    clock
}

fn result_window(window_id: u32, pid: i32) -> cu_core::platform::PlatformWindow {
    cu_core::platform::PlatformWindow {
        window_id,
        pid,
        layer: 0,
        bounds: cu_core::platform::WindowBounds {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 80.0,
        },
        title: "Main".to_owned(),
    }
}

fn result_snapshot(nodes: usize) -> cu_core::observation::snapshot::AxSnapshot {
    let nodes: Vec<cu_core::observation::snapshot::AxNode> = (0..nodes)
        .map(|index| cu_core::observation::snapshot::AxNode {
            index: i64::try_from(index + 1).unwrap_or(i64::MAX),
            depth: index,
            description: format!("node {index}"),
        })
        .collect();
    cu_core::observation::snapshot::AxSnapshot {
        pid: 42,
        app: "com.example.ada".to_owned(),
        node_count: nodes.len(),
        nodes,
        ..cu_core::observation::snapshot::AxSnapshot::default()
    }
}

fn result_apps(window_pid: i32) -> cu_core::platform::MockProcessAndWindows {
    use cu_core::platform::{AppLabel, MockProcessAndWindows};
    let mut apps = MockProcessAndWindows::new();
    apps.expect_app_label()
        .withf(|pid| *pid == 42)
        .times(1)
        .returning(move |_| {
            Some(AppLabel {
                bundle_id: Some("com.example.ada".to_owned()),
                name: Some("Ada".to_owned()),
            })
        });
    apps.expect_windows()
        .times(1)
        .returning(move || Ok(vec![result_window(7, window_pid)]));
    apps
}

fn ax19_gate_order() {
    use cu_core::observation::snapshot::store::ObservedSnapshotStore;
    use cu_core::platform::{MockObservationProvider, MockPermissions, MockProcessAndWindows};
    use cu_core::tools::get_app_state::{Args, Result, RunContext, run};
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(0);
    apps.expect_list_apps().withf(|_| true).times(0);
    let mut provider = MockObservationProvider::new();
    provider.expect_classify_app().withf(|_| true).times(0);
    provider.expect_capture_snapshot().withf(|_| true).times(0);
    let mut permissions = MockPermissions::new();
    permissions.expect_status().times(0);
    let clock = MockClock::new();
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let page = run(
        context,
        Args {
            offset: Some(5000),
            ..Args::default()
        },
    );
    let missing_context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let missing = run(missing_context, Args::default());
    assert_eq!(page, Result::failure("offset must be between 0 and 4000"));
    assert_eq!(missing, Result::failure("app or pid required"));
}

fn ax19_permission_and_stale_window() {
    use cu_core::observation::snapshot::store::ObservedSnapshotStore;
    use cu_core::platform::{
        MockObservationProvider, MockPermissions, MockProcessAndWindows, PermissionStatus,
    };
    use cu_core::result::PermissionRecovery;
    use cu_core::tools::get_app_state::{Args, Result, RunContext, run};
    use cu_core::tools::resolve::stale_window_message;

    let mut denied_apps = MockProcessAndWindows::new();
    denied_apps.expect_windows().times(0);
    denied_apps
        .expect_list_apps()
        .withf(|running_only| *running_only)
        .times(0);
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .withf(|pid| *pid == 42)
        .times(0);
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| PermissionStatus {
            accessibility: false,
            screen_recording: true,
        });
    let clock = MockClock::new();
    let mut store = ObservedSnapshotStore::new();
    let denied_context = RunContext {
        apps: &denied_apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let denied = run(
        denied_context,
        Args {
            pid: Some(42),
            ..Args::default()
        },
    );

    let mut stale_apps = MockProcessAndWindows::new();
    stale_apps
        .expect_windows()
        .times(1)
        .returning(|| Ok(vec![result_window(7, 42)]));
    stale_apps
        .expect_app_label()
        .withf(|pid| *pid == 42)
        .times(0);
    let mut stale_permissions = MockPermissions::new();
    stale_permissions
        .expect_status()
        .times(1)
        .returning(|| PermissionStatus {
            accessibility: true,
            screen_recording: true,
        });
    let stale_context = RunContext {
        apps: &stale_apps,
        provider: &provider,
        permissions: &stale_permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let stale = run(
        stale_context,
        Args {
            pid: Some(42),
            window_id: Some(99),
            ..Args::default()
        },
    );

    assert_eq!(
        denied,
        Result::permission_failure(
            PermissionRecovery::accessibility(),
            "permission denied".to_owned()
        )
    );
    assert_eq!(stale, Result::failure(stale_window_message(99)));
}

fn ax19_extras_and_cap() {
    use cu_core::observation::snapshot::store::ObservedSnapshotStore;
    use cu_core::platform::{
        AppClassification, CaptureRequest, MockObservationProvider, MockPermissions,
        PermissionStatus,
    };
    use cu_core::tools::get_app_state::{Args, RunContext, run};
    use std::sync::{Arc, Mutex};

    let captured: Arc<Mutex<Vec<Option<u32>>>> = Arc::new(Mutex::new(Vec::new()));
    let capture_log = Arc::clone(&captured);
    let apps = result_apps(42);
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .withf(|pid| *pid == 42)
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .withf(|pid| *pid == 42)
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .withf(|request: &CaptureRequest| {
            request.pid == 42 && matches!(request.window_id, Some(7..=10))
        })
        .times(4)
        .returning(move |request: &CaptureRequest| {
            if let Ok(mut log) = capture_log.lock() {
                log.push(request.window_id);
            }
            Ok(result_snapshot(1))
        });
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| PermissionStatus {
            accessibility: true,
            screen_recording: false,
        });
    let clock = fixed_clock(Duration::ZERO, 4);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let extras = run(
        context,
        Args {
            pid: Some(42),
            additional_window_ids: Some(vec![8, 9, 10, 11, 12]),
            ..Args::default()
        },
    );
    assert_eq!(
        captured.lock().map(|log| log.clone()).unwrap_or_default(),
        vec![Some(7), Some(8), Some(9), Some(10)]
    );
    assert!(
        extras
            .tree_text
            .contains("additional window images withheld 2")
    );

    let cap_log: Arc<Mutex<Vec<Option<u32>>>> = Arc::new(Mutex::new(Vec::new()));
    let cap_capture = Arc::clone(&cap_log);
    let cap_apps = result_apps(42);
    let mut cap_provider = MockObservationProvider::new();
    cap_provider
        .expect_classify_app()
        .withf(|pid| *pid == 42)
        .times(1)
        .returning(|_| AppClassification::default());
    cap_provider
        .expect_acquire_monitor()
        .withf(|pid| *pid == 42)
        .times(1)
        .returning(|_| Ok(()));
    cap_provider
        .expect_capture_snapshot()
        .withf(|request: &CaptureRequest| {
            request.pid == 42 && matches!(request.window_id, Some(7 | 8))
        })
        .times(2)
        .returning(move |request: &CaptureRequest| {
            if let Ok(mut log) = cap_capture.lock() {
                log.push(request.window_id);
            }
            Ok(result_snapshot(1))
        });
    let mut cap_permissions = MockPermissions::new();
    cap_permissions
        .expect_status()
        .times(1)
        .returning(|| PermissionStatus {
            accessibility: true,
            screen_recording: false,
        });
    let cap_clock = clock_values(vec![
        Duration::ZERO,
        Duration::ZERO,
        Duration::from_secs(10),
    ]);
    let mut cap_store = ObservedSnapshotStore::new();
    let cap_context = RunContext {
        apps: &cap_apps,
        provider: &cap_provider,
        permissions: &cap_permissions,
        clock: &cap_clock,
        store: &mut cap_store,
        capture: None,
    };
    let capped = run(
        cap_context,
        Args {
            pid: Some(42),
            additional_window_ids: Some(vec![8, 9, 10, 11, 12]),
            ..Args::default()
        },
    );
    assert_eq!(
        cap_log.lock().map(|log| log.clone()).unwrap_or_default(),
        vec![Some(7), Some(8)]
    );
    assert!(capped.ok);
    assert!(capped.truncated);
    assert!(
        capped
            .tree_text
            .contains("additional window images withheld 4")
    );
}

fn ax19_window_tools_cap_and_window() {
    use cu_core::platform::{
        AX_MESSAGING_TIMEOUT_SECONDS, AppLabel, MockProcessAndWindows, SupplementalWindow,
    };
    use cu_core::tools::get_window::{self, Args as GetWindowArgs};
    use cu_core::tools::list_windows::{self, Args as ListWindowsArgs};

    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(3).returning(|| {
        Ok(vec![
            result_window(7, 42),
            cu_core::platform::PlatformWindow {
                title: "Tiny".to_owned(),
                bounds: cu_core::platform::WindowBounds {
                    x: 0.0,
                    y: 0.0,
                    width: 1.0,
                    height: 80.0,
                },
                ..result_window(8, 42)
            },
            result_window(9, 99),
            cu_core::platform::PlatformWindow {
                layer: 1,
                ..result_window(10, 42)
            },
            cu_core::platform::PlatformWindow {
                title: "Large".to_owned(),
                bounds: cu_core::platform::WindowBounds {
                    x: 0.0,
                    y: 0.0,
                    width: 200.0,
                    height: 150.0,
                },
                ..result_window(11, 42)
            },
            result_window(12, 42),
        ])
    });
    apps.expect_supplemental_windows()
        .withf(|pid, timeout| *pid == 42 && *timeout == AX_MESSAGING_TIMEOUT_SECONDS)
        .times(1)
        .returning(|_, _| Ok(Vec::<SupplementalWindow>::new()));
    apps.expect_app_label()
        .withf(|pid| *pid == 42)
        .times(5)
        .returning(|_| {
            Some(AppLabel {
                bundle_id: Some("com.example.ada".to_owned()),
                name: Some("Ada".to_owned()),
            })
        });

    let listed = list_windows::run(
        &apps,
        &ListWindowsArgs {
            app: None,
            pid: Some(42),
        },
    );
    let found = get_window::run(
        &apps,
        &GetWindowArgs {
            app: None,
            pid: Some(42),
            window_id: 11,
        },
    );
    let stale = get_window::run(
        &apps,
        &GetWindowArgs {
            app: None,
            pid: Some(42),
            window_id: 999,
        },
    );

    let ids: Vec<u32> = listed.windows.iter().map(|entry| entry.window_id).collect();
    assert!(listed.ok);
    assert_eq!(ids, vec![11, 7, 12]);
    assert_eq!(found.window.as_ref().map(|entry| entry.window_id), Some(11));
    assert_eq!(
        found.window.as_ref().map(|entry| entry.title.as_deref()),
        Some(Some("Large"))
    );
    assert_eq!(stale, get_window::Result::stale(999));
}

#[test]
fn ax19_capture_cap_and_extras() {
    ax19_gate_order();
    ax19_permission_and_stale_window();
    ax19_extras_and_cap();
    ax19_window_tools_cap_and_window();
}

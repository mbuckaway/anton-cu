// SPDX-License-Identifier: MIT

//! Unit tests for the `get_app_state` gate order, capture cap and result shape.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::attachment::Attachment;
use crate::clock::{Clock, MockClock};
use crate::observation::page::{PageError, PageLease};
use crate::observation::snapshot::store::{ObservedSnapshotStore, SnapshotPublish};
use crate::observation::snapshot::{AxNode, AxSnapshot};
use crate::platform::{
    AppClassification, AppLabel, Capture, CaptureRequest, MockObservationProvider, MockPermissions,
    MockProcessAndWindows, PermissionStatus, PlatformError, PlatformWindow, WindowBounds,
};
use crate::result::PermissionRecovery;
use crate::screenshot::{
    CaptureError, CaptureMode, CaptureResult, ScreenshotDetail, ScreenshotRequest,
};

use super::{
    Args, ArgsError, ERROR_APP_OR_PID_REQUIRED, ERROR_INVALID_ARGS, ERROR_NO_TARGET_APP, Mode,
    Rect, Result, RunContext, from_arguments, run, run_arguments,
};

fn window(
    window_id: u32,
    pid: i32,
    layer: i32,
    width: f64,
    height: f64,
    title: &str,
) -> PlatformWindow {
    PlatformWindow {
        window_id,
        pid,
        layer,
        bounds: WindowBounds {
            x: 0.0,
            y: 0.0,
            width,
            height,
        },
        title: title.to_owned(),
    }
}

fn snapshot(nodes: usize) -> AxSnapshot {
    let nodes: Vec<AxNode> = (0..nodes)
        .map(|index| AxNode {
            index: i64::try_from(index + 1).unwrap_or(i64::MAX),
            depth: index,
            description: format!("node {index}"),
        })
        .collect();
    AxSnapshot {
        pid: 42,
        app: "com.example.ada".to_owned(),
        node_count: nodes.len(),
        nodes,
        ..AxSnapshot::default()
    }
}

fn status(accessibility: bool, screen_recording: bool) -> PermissionStatus {
    PermissionStatus {
        accessibility,
        screen_recording,
    }
}

fn label() -> Option<AppLabel> {
    Some(AppLabel {
        bundle_id: Some("com.example.ada".to_owned()),
        name: Some("Ada".to_owned()),
    })
}

fn clock_sequence(values: Vec<Duration>) -> impl FnMut() -> Duration {
    let mut values: VecDeque<Duration> = values.into();
    move || values.pop_front().unwrap_or(Duration::MAX)
}

fn record(log: &Arc<Mutex<Vec<&'static str>>>, event: &'static str) {
    if let Ok(mut log) = log.lock() {
        log.push(event);
    }
}

fn record_window(log: &Arc<Mutex<Vec<Option<u32>>>>, window_id: Option<u32>) {
    if let Ok(mut log) = log.lock() {
        log.push(window_id);
    }
}

fn primary_ok_extra_timeout(
    request: &CaptureRequest,
) -> std::result::Result<AxSnapshot, PlatformError> {
    if request.window_id == Some(7) {
        Ok(snapshot(1))
    } else {
        Err(PlatformError::TimedOut)
    }
}

fn primary_ok_extra_denied(
    request: &CaptureRequest,
) -> std::result::Result<AxSnapshot, PlatformError> {
    if request.window_id == Some(7) {
        Ok(snapshot(1))
    } else {
        Err(PlatformError::Denied)
    }
}

fn args_pid() -> Args {
    Args {
        pid: Some(42),
        ..Args::default()
    }
}

fn args_map(entries: &[(&str, Value)]) -> Map<String, Value> {
    entries
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.clone()))
        .collect()
}

#[test]
fn test_get_app_state_from_arguments_rejects_bad_mode_with_143_byte_error() {
    // Arrange
    let arguments = args_map(&[("mode", json!("bogus"))]);

    // Act
    let result = from_arguments(&arguments);

    // Assert
    assert_eq!(result, Err(ArgsError::InvalidArguments));
    assert_eq!(
        result.map_err(|error| error.to_string()),
        Err(ERROR_INVALID_ARGS.to_owned())
    );
    assert_eq!(
        ERROR_INVALID_ARGS,
        "invalid observation arguments; mode must be full, image, or ax; view must be compact or interactive; screenshot_detail must be standard or high"
    );
    assert_eq!(ERROR_INVALID_ARGS.len(), 143);
}

#[test]
fn test_get_app_state_decode_failure_wins_before_every_platform_stage() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(0);
    apps.expect_list_apps().times(0);
    let mut provider = MockObservationProvider::new();
    provider.expect_classify_app().times(0);
    let mut permissions = MockPermissions::new();
    permissions.expect_status().times(0);
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let arguments = args_map(&[("view", json!("bogus"))]);

    // Act
    let result = run_arguments(context, &arguments);

    // Assert
    assert_eq!(result, Result::failure(ERROR_INVALID_ARGS));
}

#[test]
fn test_get_app_state_page_validation_wins_before_target_error() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(0);
    let mut provider = MockObservationProvider::new();
    provider.expect_classify_app().times(0);
    let mut permissions = MockPermissions::new();
    permissions.expect_status().times(0);
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        offset: Some(5000),
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert_eq!(result, Result::failure("offset must be between 0 and 4000"));
}

#[test]
fn test_get_app_state_missing_target_returns_app_or_pid_required_before_resolution() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps().times(0);
    apps.expect_windows().times(0);
    let mut provider = MockObservationProvider::new();
    provider.expect_classify_app().times(0);
    let mut permissions = MockPermissions::new();
    permissions.expect_status().times(0);
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };

    // Act
    let result = run(context, Args::default());

    // Assert
    assert_eq!(result, Result::failure(ERROR_APP_OR_PID_REQUIRED));
    assert_eq!(ERROR_APP_OR_PID_REQUIRED, "app or pid required");
}

#[test]
fn test_get_app_state_unresolved_app_returns_no_target_app_before_permissions() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    apps.expect_launch_app()
        .with(
            mockall::predicate::eq("Ghost"),
            mockall::predicate::eq(Duration::from_secs(2)),
        )
        .times(1)
        .returning(|_, _| Ok(None));
    let mut provider = MockObservationProvider::new();
    provider.expect_classify_app().times(0);
    let mut permissions = MockPermissions::new();
    permissions.expect_status().times(0);
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        app: Some("Ghost".to_owned()),
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert_eq!(result, Result::failure(ERROR_NO_TARGET_APP));
}

#[test]
fn test_get_app_state_ax_permission_denied_returns_recovery_before_windows() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(0);
    let mut provider = MockObservationProvider::new();
    provider.expect_classify_app().times(0);
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(false, true));
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };

    // Act
    let result = run(context, args_pid());

    // Assert
    assert_eq!(
        result,
        Result::permission_failure(
            PermissionRecovery::accessibility(),
            PlatformError::Denied.to_string()
        )
    );
}

#[test]
fn test_get_app_state_screen_permission_denied_for_full_mode_returns_recovery() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(0);
    let mut provider = MockObservationProvider::new();
    provider.expect_classify_app().times(0);
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        pid: Some(42),
        mode: Mode::Full,
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert_eq!(
        result,
        Result::permission_failure(
            PermissionRecovery::screen_recording(),
            PlatformError::Denied.to_string()
        )
    );
}

#[test]
fn test_get_app_state_image_mode_skips_ax_probe_and_all_ax_capture() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider.expect_classify_app().times(0);
    provider.expect_prime_chromium_ax().times(0);
    provider.expect_acquire_monitor().times(0);
    provider.expect_capture_snapshot().times(0);
    provider
        .expect_readback_capture()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Ok(()));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(false, true));
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        pid: Some(42),
        mode: Mode::Image,
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert!(result.ok);
    assert_eq!(result.pid, 42);
    assert_eq!(result.app_bundle, "com.example.ada");
    assert_eq!(result.tree_text, String::new());
    assert_eq!(result.snapshot_id, None);
    assert_eq!(store.entry(42), None);
}

#[test]
fn test_get_app_state_missing_window_returns_stale_before_detect() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    let mut provider = MockObservationProvider::new();
    provider.expect_classify_app().times(0);
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        pid: Some(42),
        window_id: Some(99),
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert_eq!(
        result,
        Result::failure(
            "window_id 99 is no longer available for this app — call list_windows again"
        )
    );
}

#[test]
fn test_get_app_state_wrong_pid_window_returns_stale_before_detect() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 99, 0, 100.0, 100.0, "Other")]));
    let mut provider = MockObservationProvider::new();
    provider.expect_classify_app().times(0);
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        pid: Some(42),
        window_id: Some(7),
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert_eq!(
        result.error.as_deref(),
        Some("window_id 7 is no longer available for this app — call list_windows again")
    );
}

#[test]
fn test_get_app_state_monitor_failure_wins_before_snapshot() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Err(PlatformError::TimedOut));
    provider.expect_capture_snapshot().times(0);
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };

    // Act
    let result = run(context, args_pid());

    // Assert
    assert_eq!(result, Result::failure("platform call timed out"));
}

#[test]
fn test_get_app_state_snapshot_failure_returns_failure() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(CaptureRequest {
            pid: 42,
            window_id: Some(7),
        }))
        .times(1)
        .returning(|_| Err(PlatformError::Denied));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };

    // Act
    let result = run(context, args_pid());

    // Assert
    assert_eq!(result, Result::failure("permission denied"));
}

#[test]
fn test_get_app_state_success_publishes_snapshot_and_renders_tree() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider.expect_prime_chromium_ax().times(0);
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(CaptureRequest {
            pid: 42,
            window_id: Some(7),
        }))
        .times(1)
        .returning(|_| Ok(snapshot(2)));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(5));
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };

    // Act
    let result = run(context, args_pid());

    // Assert
    assert!(result.ok);
    assert_eq!(result.pid, 42);
    assert_eq!(result.app_bundle, "com.example.ada");
    assert_eq!(result.node_count, 2);
    assert!(!result.truncated);
    assert!(!result.has_more);
    assert_eq!(result.next_offset, None);
    assert!(!result.is_electron);
    assert!(!result.has_cef);
    assert!(!result.has_chromium_input_surface);
    assert!(result.tree_text.starts_with("# com.example.ada App State"));
    assert_eq!(
        result.snapshot_id.as_deref().map(crate::uds::is_uuid),
        Some(true)
    );
    assert_eq!(
        store.entry(42).and_then(|entry| entry.id),
        result.snapshot_id
    );
}

#[test]
fn test_get_app_state_run_reports_view_and_active_surface_metadata() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider.expect_prime_chromium_ax().times(0);
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(CaptureRequest {
            pid: 42,
            window_id: Some(7),
        }))
        .times(1)
        .returning(|_| {
            let mut captured = snapshot(1);
            captured.active_surface = crate::observation::snapshot::ActiveSurfaceMetadata {
                kind: "AXDialog".to_owned(),
                title: Some("Surface".to_owned()),
                parent_window_id: Some(7),
                is_modal: true,
            };
            Ok(captured)
        });
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(5));
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        pid: Some(42),
        view: super::View::Compact,
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert_eq!(
        (
            result.view,
            result.active_surface.as_deref(),
            result.active_surface_title.as_deref(),
            result.parent_window_id,
            result.is_modal,
        ),
        (
            Some(super::View::Compact),
            Some("AXDialog"),
            Some("Surface"),
            Some(7),
            Some(true),
        )
    );
}

#[test]
fn test_get_app_state_saved_page_reports_view_and_active_surface_metadata() {
    // Arrange
    let mut saved = snapshot(2);
    saved.active_surface = crate::observation::snapshot::ActiveSurfaceMetadata {
        kind: "AXDialog".to_owned(),
        title: Some("Surface".to_owned()),
        parent_window_id: Some(7),
        is_modal: true,
    };
    let mut store = ObservedSnapshotStore::new();
    let id = seed_saved_page(&mut store, saved, "", None, 5.0);
    let args = Args {
        view: super::View::Interactive,
        ..page_request_args(&id)
    };

    // Act
    let result = run_saved_page_request(&mut store, args, Duration::from_secs(6));

    // Assert
    assert_eq!(
        (
            result.view,
            result.active_surface.as_deref(),
            result.active_surface_title.as_deref(),
            result.parent_window_id,
            result.is_modal,
        ),
        (
            Some(super::View::Interactive),
            Some("AXDialog"),
            Some("Surface"),
            Some(7),
            Some(true),
        )
    );
}

#[test]
fn test_get_app_state_chromium_flags_prime_before_capture_and_paginate() {
    // Arrange
    let events: Arc<Mutex<Vec<&'static str>>> = Arc::new(Mutex::new(Vec::new()));
    let classify_events = Arc::clone(&events);
    let prime_events = Arc::clone(&events);
    let monitor_events = Arc::clone(&events);
    let capture_events = Arc::clone(&events);
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let classification = AppClassification {
        is_electron: true,
        has_cef: true,
        has_chromium_input_surface: false,
    };
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(move |_| {
            record(&classify_events, "classify");
            classification
        });
    provider
        .expect_prime_chromium_ax()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(move |_| {
            record(&prime_events, "prime");
        });
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(move |_| {
            record(&monitor_events, "monitor");
            Ok(())
        });
    provider
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(CaptureRequest {
            pid: 42,
            window_id: Some(7),
        }))
        .times(1)
        .returning(move |_| {
            record(&capture_events, "capture");
            Ok(snapshot(3))
        });
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(1));
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        pid: Some(42),
        limit: 1,
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert_eq!(
        events.lock().map(|log| log.clone()).unwrap_or_default(),
        vec!["classify", "prime", "monitor", "capture"]
    );
    assert!(result.is_electron);
    assert!(result.has_cef);
    assert!(!result.has_chromium_input_surface);
    assert!(result.has_more);
    assert_eq!(result.next_offset, Some(1));
}

#[test]
fn test_get_app_state_extra_windows_are_capped_at_three() {
    // Arrange
    let captured: Arc<Mutex<Vec<Option<u32>>>> = Arc::new(Mutex::new(Vec::new()));
    let capture_log = Arc::clone(&captured);
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .withf(|request: &CaptureRequest| {
            request.pid == 42 && matches!(request.window_id, Some(7..=10))
        })
        .times(4)
        .returning(move |request| {
            record_window(&capture_log, request.window_id);
            Ok(snapshot(1))
        });
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock.expect_now().times(4).returning(|| Duration::ZERO);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        pid: Some(42),
        additional_window_ids: Some(vec![8, 9, 10, 11, 12]),
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert_eq!(
        captured.lock().map(|log| log.clone()).unwrap_or_default(),
        vec![Some(7), Some(8), Some(9), Some(10)]
    );
    assert!(
        result
            .tree_text
            .contains("additional window images withheld 2")
    );
}

#[test]
fn test_get_app_state_ten_second_cap_returns_partial_result_with_warning() {
    // Arrange
    let captured: Arc<Mutex<Vec<Option<u32>>>> = Arc::new(Mutex::new(Vec::new()));
    let capture_log = Arc::clone(&captured);
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .withf(|request: &CaptureRequest| {
            request.pid == 42 && matches!(request.window_id, Some(7 | 8))
        })
        .times(2)
        .returning(move |request| {
            record_window(&capture_log, request.window_id);
            Ok(snapshot(1))
        });
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock.expect_now().times(3).returning(clock_sequence(vec![
        Duration::ZERO,
        Duration::ZERO,
        Duration::from_secs(10),
    ]));
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        pid: Some(42),
        additional_window_ids: Some(vec![8, 9, 10, 11, 12]),
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert_eq!(
        captured.lock().map(|log| log.clone()).unwrap_or_default(),
        vec![Some(7), Some(8)]
    );
    assert!(result.ok);
    assert!(result.truncated);
    assert!(
        result
            .tree_text
            .contains("additional window images withheld 4")
    );
}

#[test]
fn test_get_app_state_readback_failure_for_full_mode_returns_failure() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(CaptureRequest {
            pid: 42,
            window_id: Some(7),
        }))
        .times(1)
        .returning(|_| Ok(snapshot(1)));
    provider
        .expect_readback_capture()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Err(PlatformError::TimedOut));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, true));
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(1));
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        pid: Some(42),
        mode: Mode::Full,
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert_eq!(result, Result::failure("platform call timed out"));
    assert_eq!(store.entry(42), None);
}

#[test]
fn test_get_app_state_snapshot_truncated_flag_propagates() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(CaptureRequest {
            pid: 42,
            window_id: Some(7),
        }))
        .times(1)
        .returning(|_| {
            let mut captured = snapshot(1);
            captured.truncated = true;
            Ok(captured)
        });
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock.expect_now().times(1).returning(|| Duration::ZERO);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };

    // Act
    let result = run(context, args_pid());

    // Assert
    assert!(result.ok);
    assert!(result.truncated);
}

#[test]
fn test_get_app_state_extra_capture_timeout_returns_capped_partial_result() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .withf(|request: &CaptureRequest| {
            request.pid == 42 && matches!(request.window_id, Some(7 | 8))
        })
        .times(2)
        .returning(primary_ok_extra_timeout);
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock.expect_now().times(2).returning(|| Duration::ZERO);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        pid: Some(42),
        additional_window_ids: Some(vec![8]),
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert!(result.ok);
    assert!(result.truncated);
    assert!(
        result
            .tree_text
            .contains("additional window images withheld 1")
    );
}

#[test]
fn test_get_app_state_extra_capture_error_returns_failure() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .withf(|request: &CaptureRequest| {
            request.pid == 42 && matches!(request.window_id, Some(7 | 8))
        })
        .times(2)
        .returning(primary_ok_extra_denied);
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock.expect_now().times(2).returning(|| Duration::ZERO);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        pid: Some(42),
        additional_window_ids: Some(vec![8]),
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert_eq!(result, Result::failure("permission denied"));
    assert_eq!(store.entry(42), None);
}

#[test]
fn test_get_app_state_result_failure_defaults_and_recovery_shape() {
    // Arrange
    let failure = Result::failure("no target app");
    let permission =
        Result::permission_failure(PermissionRecovery::accessibility(), "permission denied");

    // Act
    let failure_value = failure.into_value();
    let permission_value = permission.into_value();

    // Assert
    assert_eq!(
        failure_value,
        json!({
            "ok": false,
            "pid": 0,
            "app_bundle": "",
            "tree_text": "",
            "is_electron": false,
            "node_count": 0,
            "truncated": false,
            "has_more": false,
            "has_cef": false,
            "has_chromium_input_surface": false,
            "error": "no target app",
        })
    );
    assert_eq!(
        permission_value,
        json!({
            "ok": false,
            "pid": 0,
            "app_bundle": "",
            "tree_text": "",
            "is_electron": false,
            "node_count": 0,
            "truncated": false,
            "has_more": false,
            "has_cef": false,
            "has_chromium_input_surface": false,
            "recovery": {
                "permission": "accessibility",
                "entrypoint": "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
                "retry_after": "1",
            },
            "error": "permission denied",
        })
    );
    assert!(
        !permission_value
            .as_object()
            .is_some_and(|object| object.contains_key("error_code"))
    );
}

#[test]
fn test_get_app_state_resolve_platform_error_returns_failure() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Err(PlatformError::Unavailable));
    apps.expect_launch_app().times(0);
    let mut provider = MockObservationProvider::new();
    provider.expect_classify_app().times(0);
    let mut permissions = MockPermissions::new();
    permissions.expect_status().times(0);
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        app: Some("Ada".to_owned()),
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert_eq!(result, Result::failure("platform service unavailable"));
}

#[test]
fn test_get_app_state_from_arguments_keeps_all_extra_window_ids_for_withheld_warning() {
    let arguments = args_map(&[("additional_window_ids", json!([8, 9, 10, 11, 12]))]);

    let args = from_arguments(&arguments);

    assert_eq!(
        args.map(|decoded| decoded.additional_window_ids),
        Ok(Some(vec![8, 9, 10, 11, 12]))
    );
}

#[test]
fn test_get_app_state_from_arguments_dedupes_extra_window_ids_preserving_order() {
    let arguments = args_map(&[("additional_window_ids", json!([7, 8, 8, 9, 7, 10]))]);

    let args = from_arguments(&arguments);

    assert_eq!(
        args.map(|decoded| decoded.additional_window_ids),
        Ok(Some(vec![7, 8, 9, 10]))
    );
}

#[test]
fn test_get_app_state_extra_window_ids_excludes_primary_and_dedupes() {
    let args = Args {
        additional_window_ids: Some(vec![7, 8, 8, 9]),
        ..Args::default()
    };
    let windows = vec![
        window(7, 42, 0, 100.0, 100.0, "primary"),
        window(8, 42, 0, 100.0, 100.0, "duplicate"),
        window(10, 42, 0, 1.0, 50.0, "unit-width"),
        window(11, 42, 0, 50.0, 1.0, "unit-height"),
        window(12, 42, 1, 100.0, 100.0, "aux"),
        window(13, 42, 0, 100.0, 100.0, "extra"),
    ];

    let ids = super::extra_window_ids(&args, &windows, 42, Some(7));

    assert_eq!(ids, vec![8, 9, 13]);
}

#[test]
fn test_get_app_state_lookup_window_filters_layer_and_extents() {
    let windows = vec![
        window(1, 42, 1, 100.0, 100.0, "aux"),
        window(2, 42, 0, 1.0, 100.0, "unit-width"),
        window(3, 42, 0, 100.0, 1.0, "unit-height"),
        window(4, 42, 0, 100.0, 100.0, "main"),
    ];

    let found = super::lookup_window(&windows, &Args::default(), 42);

    assert_eq!(found.ok().flatten().map(|window| window.window_id), Some(4));
}

#[test]
fn test_get_app_state_windows_error_returns_failure_before_capture() {
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Err(PlatformError::Unavailable));
    let mut provider = MockObservationProvider::new();
    provider.expect_classify_app().times(0);
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };

    let result = run(context, args_pid());

    assert_eq!(result, Result::failure("platform service unavailable"));
    assert_eq!(store.entry_ref(42), None);
}

#[test]
fn test_get_app_state_image_readback_error_returns_failure() {
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider.expect_classify_app().times(0);
    provider
        .expect_readback_capture()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Err(PlatformError::Denied));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(false, true));
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        pid: Some(42),
        mode: Mode::Image,
        ..Args::default()
    };

    let result = run(context, args);

    assert_eq!(result, Result::failure("permission denied"));
}

#[test]
fn test_get_app_state_run_arguments_success_returns_ok() {
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(CaptureRequest {
            pid: 42,
            window_id: Some(7),
        }))
        .times(1)
        .returning(|_| Ok(snapshot(1)));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(3));
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let arguments = args_map(&[("pid", json!(42)), ("mode", json!("ax"))]);

    let result = run_arguments(context, &arguments);

    assert!(result.ok);
    assert_eq!(result.pid, 42);
    assert_eq!(result.node_count, 1);
    assert_eq!(
        store.entry_ref(42).and_then(|entry| entry.id.as_deref()),
        result.snapshot_id.as_deref()
    );
}

#[test]
fn test_get_app_state_pagination_offset_returns_next_offset() {
    let args = Args {
        offset: Some(1),
        limit: 1,
        ..Args::default()
    };

    let (has_more, next_offset) = super::pagination(&args, 3);

    assert_eq!((has_more, next_offset), (true, Some(2)));
}

#[test]
fn test_get_app_state_empty_snapshot_app_falls_back_to_bundle() {
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(CaptureRequest {
            pid: 42,
            window_id: Some(7),
        }))
        .times(1)
        .returning(|_| {
            let mut captured = snapshot(1);
            captured.app.clear();
            Ok(captured)
        });
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock.expect_now().times(1).returning(|| Duration::ZERO);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };

    let result = run(context, args_pid());

    assert!(result.tree_text.starts_with("# com.example.ada App State"));
    assert_eq!(
        store.entry_ref(42).map(|entry| entry.snapshot.app.as_str()),
        Some("com.example.ada")
    );
}

#[test]
fn test_get_app_state_append_warning_to_empty_text_has_no_leading_newline() {
    let mut text = String::new();

    super::append_warning(&mut text, "additional window images withheld 1");

    assert_eq!(text, "additional window images withheld 1");
}

#[test]
fn test_get_app_state_append_warning_to_existing_text_adds_one_newline() {
    let mut text = "# App App State".to_owned();

    super::append_warning(&mut text, "additional window images withheld 1");

    assert_eq!(text, "# App App State\nadditional window images withheld 1");
}

#[test]
fn test_get_app_state_full_mode_readback_success_returns_ok() {
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(CaptureRequest {
            pid: 42,
            window_id: Some(7),
        }))
        .times(1)
        .returning(|_| Ok(snapshot(1)));
    provider
        .expect_readback_capture()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Ok(()));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, true));
    let mut clock = MockClock::new();
    clock.expect_now().times(1).returning(|| Duration::ZERO);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        pid: Some(42),
        mode: Mode::Full,
        ..Args::default()
    };

    let result = run(context, args);

    assert!(result.ok);
    assert_eq!(result.node_count, 1);
    assert_eq!(
        store.entry_ref(42).and_then(|entry| entry.id.as_deref()),
        result.snapshot_id.as_deref()
    );
}

#[test]
fn test_get_app_state_permission_gate_image_without_screen_recording_returns_screen_recovery() {
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(false, false));
    let args = Args {
        pid: Some(42),
        mode: Mode::Image,
        ..Args::default()
    };

    let gate = super::permission_gate(&permissions, &args);

    assert_eq!(
        gate,
        Some(Result::permission_failure(
            PermissionRecovery::screen_recording(),
            PlatformError::Denied.to_string()
        ))
    );
}

#[test]
fn test_get_app_state_permission_gate_full_without_both_returns_accessibility_first() {
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(false, false));
    let args = Args {
        pid: Some(42),
        mode: Mode::Full,
        ..Args::default()
    };

    let gate = super::permission_gate(&permissions, &args);

    assert_eq!(
        gate,
        Some(Result::permission_failure(
            PermissionRecovery::accessibility(),
            PlatformError::Denied.to_string()
        ))
    );
}

#[test]
fn test_get_app_state_permission_gate_full_with_both_returns_none() {
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, true));
    let args = Args {
        pid: Some(42),
        mode: Mode::Full,
        ..Args::default()
    };

    let gate = super::permission_gate(&permissions, &args);

    assert_eq!(gate, None);
}

fn seed_saved_page(
    store: &mut ObservedSnapshotStore,
    snapshot: AxSnapshot,
    filter: &str,
    app_selector: Option<&str>,
    started_at: f64,
) -> String {
    let id = store.publish(SnapshotPublish {
        pid: 42,
        snapshot,
        captured_at: Duration::from_secs(5),
    });
    store.set_page_lease(Some(PageLease {
        pid: 42,
        id: id.clone(),
        filter: filter.to_owned(),
        bundle: "com.example.ada".to_owned(),
        app_selector: app_selector.map(str::to_owned),
        started_at,
    }));
    id
}

fn run_saved_page_request(store: &mut ObservedSnapshotStore, args: Args, now: Duration) -> Result {
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(0);
    let mut provider = MockObservationProvider::new();
    provider.expect_classify_app().times(0);
    provider.expect_capture_snapshot().times(0);
    let mut permissions = MockPermissions::new();
    permissions.expect_status().times(0);
    let mut clock = MockClock::new();
    clock.expect_now().times(1).returning(move || now);
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store,
        capture: None,
    };
    run(context, args)
}

fn page_request_args(snapshot_id: &str) -> Args {
    Args {
        pid: Some(42),
        snapshot_id: Some(snapshot_id.to_owned()),
        ..Args::default()
    }
}

#[test]
fn test_get_app_state_publish_saves_page_lease() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(CaptureRequest {
            pid: 42,
            window_id: Some(7),
        }))
        .times(1)
        .returning(|_| Ok(snapshot(2)));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(5));
    let mut store = ObservedSnapshotStore::new();
    let args = Args {
        pid: Some(42),
        app: Some("Ada".to_owned()),
        ax_filter: Some("node".to_owned()),
        ..Args::default()
    };

    // Act
    let result = {
        let context = RunContext {
            apps: &apps,
            provider: &provider,
            permissions: &permissions,
            clock: &clock,
            store: &mut store,
            capture: None,
        };
        run(context, args)
    };

    // Assert
    assert!(result.ok);
    let snapshot_id = result.snapshot_id.clone().unwrap_or_default();
    assert_eq!(
        store.page_lease(),
        Some(&PageLease {
            pid: 42,
            id: snapshot_id,
            filter: "node".to_owned(),
            bundle: "com.example.ada".to_owned(),
            app_selector: Some("Ada".to_owned()),
            started_at: 5.0,
        })
    );
    assert_eq!(store.page_lease().map(|lease| lease.pid), Some(42));
}

#[test]
fn test_get_app_state_saved_page_returns_offset_slice_and_has_more() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(CaptureRequest {
            pid: 42,
            window_id: Some(7),
        }))
        .times(1)
        .returning(|_| Ok(snapshot(3)));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(5));
    let mut store = ObservedSnapshotStore::new();
    let published = {
        let context = RunContext {
            apps: &apps,
            provider: &provider,
            permissions: &permissions,
            clock: &clock,
            store: &mut store,
            capture: None,
        };
        run(context, args_pid())
    };
    let snapshot_id = published.snapshot_id.clone().unwrap_or_default();
    let page_args = Args {
        pid: Some(42),
        snapshot_id: Some(snapshot_id.clone()),
        offset: Some(1),
        limit: 1,
        ..Args::default()
    };

    // Act
    let page = run_saved_page_request(&mut store, page_args, Duration::from_secs(6));

    // Assert
    assert_eq!(
        (page.ok, page.pid, page.app_bundle.as_str()),
        (true, 42, "com.example.ada")
    );
    assert_eq!(page.tree_text, "  - node 1");
    assert_eq!(page.snapshot_id.as_deref(), Some(snapshot_id.as_str()));
    assert_eq!((page.node_count, page.has_more), (3, true));
    assert_eq!(page.next_offset, Some(2));
}

#[test]
fn test_get_app_state_saved_page_wrong_snapshot_id_returns_stale_message() {
    let mut store = ObservedSnapshotStore::new();
    let _id = seed_saved_page(&mut store, snapshot(2), "", None, 5.0);
    let args = page_request_args("foreign");

    let result = run_saved_page_request(&mut store, args, Duration::from_secs(6));

    assert_eq!(result, Result::failure(PageError::Stale.message()));
}

#[test]
fn test_get_app_state_saved_page_expired_returns_expired_and_clears_lease() {
    let mut store = ObservedSnapshotStore::new();
    let id = seed_saved_page(&mut store, snapshot(2), "", None, 0.0);
    let args = page_request_args(&id);

    let result = run_saved_page_request(&mut store, args, Duration::from_secs(60));

    assert_eq!(result, Result::failure(PageError::Expired.message()));
    assert_eq!(store.page_lease(), Some(&PageLease::default()));
}

#[test]
fn test_get_app_state_saved_page_other_window_returns_other_window_message() {
    let mut store = ObservedSnapshotStore::new();
    let mut saved = snapshot(2);
    saved.primary_window_id = Some(7);
    let id = seed_saved_page(&mut store, saved, "", None, 5.0);
    let args = Args {
        window_id: Some(99),
        ..page_request_args(&id)
    };

    let result = run_saved_page_request(&mut store, args, Duration::from_secs(6));

    assert_eq!(result, Result::failure(PageError::OtherWindow.message()));
}

#[test]
fn test_get_app_state_saved_page_filter_differs_returns_filter_message() {
    let mut store = ObservedSnapshotStore::new();
    let id = seed_saved_page(&mut store, snapshot(2), "Filter", None, 5.0);
    let args = Args {
        ax_filter: Some("Other".to_owned()),
        ..page_request_args(&id)
    };

    let result = run_saved_page_request(&mut store, args, Duration::from_secs(6));

    assert_eq!(result, Result::failure(PageError::FilterDiffers.message()));
}

#[test]
fn test_get_app_state_saved_page_offset_exceeds_returns_offset_message() {
    let mut store = ObservedSnapshotStore::new();
    let id = seed_saved_page(&mut store, snapshot(2), "", None, 5.0);
    let args = Args {
        offset: Some(3),
        ..page_request_args(&id)
    };

    let result = run_saved_page_request(&mut store, args, Duration::from_secs(6));

    assert_eq!(result, Result::failure(PageError::OffsetExceeds.message()));
}

#[test]
fn test_get_app_state_saved_page_app_selector_mismatch_returns_selector_message() {
    let mut store = ObservedSnapshotStore::new();
    let id = seed_saved_page(&mut store, snapshot(2), "", Some("Ada"), 5.0);
    let args = Args {
        app: Some("Mail".to_owned()),
        snapshot_id: Some(id),
        ..Args::default()
    };

    let result = run_saved_page_request(&mut store, args, Duration::from_secs(6));

    assert_eq!(result, Result::failure(PageError::AppSelector.message()));
}

#[test]
fn test_get_app_state_run_arguments_five_extra_window_ids_reports_withheld_count() {
    let captured: Arc<Mutex<Vec<Option<u32>>>> = Arc::new(Mutex::new(Vec::new()));
    let capture_log = Arc::clone(&captured);
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .withf(|request: &CaptureRequest| {
            request.pid == 42 && matches!(request.window_id, Some(7..=10))
        })
        .times(4)
        .returning(move |request| {
            record_window(&capture_log, request.window_id);
            Ok(snapshot(1))
        });
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock.expect_now().times(4).returning(|| Duration::ZERO);
    let mut store = ObservedSnapshotStore::new();
    let arguments = args_map(&[
        ("pid", json!(42)),
        ("additional_window_ids", json!([8, 9, 10, 11, 12])),
    ]);

    let result = {
        let context = RunContext {
            apps: &apps,
            provider: &provider,
            permissions: &permissions,
            clock: &clock,
            store: &mut store,
            capture: None,
        };
        run_arguments(context, &arguments)
    };

    assert_eq!(
        captured.lock().map(|log| log.clone()).unwrap_or_default(),
        vec![Some(7), Some(8), Some(9), Some(10)]
    );
    assert!(result.ok);
    assert!(
        result
            .tree_text
            .contains("additional window images withheld 2")
    );
}

#[test]
fn test_get_app_state_image_result_value_includes_empty_tree_text() {
    let result = Result {
        ok: true,
        pid: 42,
        app_bundle: "com.example.ada".to_owned(),
        tree_text: String::new(),
        ..Result::default()
    };

    let value = result.into_value();

    assert_eq!(
        value,
        json!({
            "ok": true,
            "pid": 42,
            "app_bundle": "com.example.ada",
            "tree_text": "",
            "is_electron": false,
            "node_count": 0,
            "truncated": false,
            "has_more": false,
            "has_cef": false,
            "has_chromium_input_surface": false,
        })
    );
    assert!(value.get("error_code").is_none());
}

#[test]
fn test_get_app_state_result_value_includes_snapshot_offset_recovery_and_error() {
    let result = Result {
        ok: false,
        pid: 42,
        app_bundle: "com.example.ada".to_owned(),
        tree_text: String::new(),
        snapshot_id: Some("snap".to_owned()),
        next_offset: Some(120),
        recovery: Some(crate::result::PermissionRecovery::accessibility()),
        error: Some("boom".to_owned()),
        ..Result::default()
    };

    let value = result.into_value();

    assert_eq!(value["snapshot_id"], json!("snap"));
    assert_eq!(value["next_offset"], json!(120));
    assert_eq!(
        value["recovery"],
        json!({
            "permission": "accessibility",
            "entrypoint": "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
            "retry_after": "1",
        })
    );
    assert_eq!(value["error"], json!("boom"));
}

#[test]
fn test_get_app_state_run_context_debug_formats_seams() {
    let platform = crate::test_platform::TestPlatform::new();
    let mut store = crate::observation::snapshot::store::ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &platform,
        provider: &platform,
        permissions: &platform,
        clock: &platform,
        store: &mut store,
        capture: None,
    };

    let rendered = format!("{context:?}");

    assert!(rendered.starts_with("RunContext { apps: \"<dyn ProcessAndWindows>\","));
    assert!(rendered.contains("provider: \"<dyn ObservationProvider>\""));
    assert!(rendered.contains("permissions: \"<dyn Permissions>\""));
    assert!(rendered.contains("clock: \"<dyn Clock>\""));
    assert!(rendered.contains("store: ObservedSnapshotStore {"));
}

#[test]
fn rt33_observation_attachments() {
    let platform = crate::test_platform::TestPlatform::new();
    let mut store = ObservedSnapshotStore::new();
    let args = Args {
        pid: Some(42),
        mode: Mode::Full,
        additional_window_ids: Some(vec![8, 9, 10, 11]),
        ..Args::default()
    };
    let context = RunContext {
        apps: &platform,
        provider: &platform,
        permissions: &platform,
        clock: &platform,
        store: &mut store,
        capture: Some(&platform),
    };
    let result = run(context, args);
    assert!(result.ok, "full observation succeeds");
    assert!(!result.tree_text.is_empty(), "tree_text is present");
    assert_eq!(
        result
            .attachments
            .iter()
            .map(|attachment| attachment.id.as_str())
            .collect::<Vec<_>>(),
        vec![
            "screenshot",
            "screenshot:8",
            "screenshot:9",
            "screenshot:10"
        ]
    );
    assert_eq!(
        result.attachments.len(),
        4,
        "primary plus at most three extras"
    );

    let args_ax = Args {
        pid: Some(42),
        mode: Mode::Ax,
        additional_window_ids: Some(vec![8, 9, 10, 11]),
        ..Args::default()
    };
    let context = RunContext {
        apps: &platform,
        provider: &platform,
        permissions: &platform,
        clock: &platform,
        store: &mut store,
        capture: Some(&platform),
    };
    let ax_result = run(context, args_ax);
    assert!(ax_result.attachments.is_empty(), "mode ax attaches nothing");
}

#[derive(Clone, Copy, Default)]
enum FakeCaptureError {
    #[default]
    Message,
    Crop,
    PermissionDenied,
}

impl FakeCaptureError {
    fn capture_error(self) -> CaptureError {
        match self {
            Self::Message => CaptureError::Message("capture failed".to_owned()),
            Self::Crop => CaptureError::Crop(
                "requested window crop is outside the captured display".to_owned(),
            ),
            Self::PermissionDenied => CaptureError::PermissionDenied,
        }
    }
}

#[derive(Default)]
struct FakeCapture {
    fail_window: Option<u32>,
    fail_absent: bool,
    error_kind: FakeCaptureError,
    dimensions: Option<(u32, u32)>,
    requests: RefCell<Vec<(Option<u32>, CaptureMode)>>,
}

impl FakeCapture {
    fn new(fail_window: Option<u32>) -> Self {
        Self {
            fail_window,
            ..Self::default()
        }
    }

    fn failing_absent() -> Self {
        Self {
            fail_absent: true,
            ..Self::default()
        }
    }

    fn with_error_kind(mut self, error_kind: FakeCaptureError) -> Self {
        self.error_kind = error_kind;
        self
    }

    fn with_dimensions(mut self, width: u32, height: u32) -> Self {
        self.dimensions = Some((width, height));
        self
    }

    fn requests(&self) -> Vec<(Option<u32>, CaptureMode)> {
        self.requests.borrow().clone()
    }
}

impl Capture for FakeCapture {
    fn capture(
        &self,
        request: &ScreenshotRequest,
    ) -> std::result::Result<CaptureResult, CaptureError> {
        self.requests
            .borrow_mut()
            .push((request.window_id, request.mode));
        let fail_absent = self.fail_absent && request.window_id.is_none();
        let fail_window = self.fail_window.is_some() && self.fail_window == request.window_id;
        if fail_absent || fail_window {
            return Err(self.error_kind.capture_error());
        }
        let (pixel_width, pixel_height) = self.dimensions.unwrap_or((1, 1));
        Ok(CaptureResult {
            image_data: vec![0xFF, 0xD8],
            pixel_width,
            pixel_height,
            sampled_rect_in_window: request.crop_to_rect,
            is_blank: false,
            frame_readiness_failure: None,
        })
    }
}

#[test]
fn test_get_app_state_result_value_includes_attachments_only_when_present() {
    let attachment = Attachment {
        id: "screenshot".to_owned(),
        screenshot_id: "screenshot".to_owned(),
        window_id: None,
        mime_type: "image/jpeg".to_owned(),
        byte_length: 2,
        data_base64: "QQ==".to_owned(),
        sha256: "00".repeat(32),
    };
    let result = Result {
        ok: true,
        pid: 42,
        attachments: vec![attachment],
        ..Result::default()
    };
    let value = result.into_value();
    assert_eq!(
        value["attachments"],
        json!([{
            "id": "screenshot",
            "screenshot_id": "screenshot",
            "mime_type": "image/jpeg",
            "byte_length": 2,
            "data_base64": "QQ==",
            "sha256": "00".repeat(32),
        }])
    );
    assert!(Result::default().into_value().get("attachments").is_none());
}

#[test]
fn test_get_app_state_screenshots_for_capture_seam_ok_and_error_paths() {
    struct FixedClock(Duration);

    impl Clock for FixedClock {
        fn now(&self) -> Duration {
            self.0
        }
    }

    let clock = FixedClock(Duration::ZERO);
    let args = Args {
        screenshot_detail: Some(ScreenshotDetail::High),
        rect: Some(Rect {
            x: 1.0,
            y: 2.0,
            width: 3.0,
            height: 4.0,
        }),
        ..Args::default()
    };
    let capture = FakeCapture::new(None);
    let (attachments, dimensions, cap_hit, attached) = super::screenshots_for(
        Some(&capture),
        42,
        &args,
        Some(7),
        &[8, 9],
        true,
        &clock,
        Duration::ZERO,
        2,
        false,
    )
    .expect("capture succeeds");
    let ids: Vec<String> = attachments
        .into_iter()
        .map(|attachment| attachment.id)
        .collect();
    assert_eq!(ids, vec!["screenshot", "screenshot:8", "screenshot:9"]);
    assert_eq!(dimensions.map(|d| (d.width, d.height)), Some((1, 1)));
    assert!(!cap_hit);
    assert_eq!(attached, 2);
    assert_eq!(
        capture.requests(),
        vec![
            (Some(7), CaptureMode::WindowById),
            (Some(8), CaptureMode::WindowById),
            (Some(9), CaptureMode::WindowById),
        ]
    );

    let defaults = Args::default();
    let primary_missing = FakeCapture::new(None);
    let (attachments, dimensions, cap_hit, attached) = super::screenshots_for(
        Some(&primary_missing),
        42,
        &defaults,
        None,
        &[8],
        false,
        &clock,
        Duration::ZERO,
        1,
        false,
    )
    .expect("capture succeeds");
    let ids: Vec<String> = attachments
        .into_iter()
        .map(|attachment| attachment.id)
        .collect();
    assert_eq!(ids, vec!["screenshot"]);
    assert_eq!(dimensions.map(|d| (d.width, d.height)), Some((1, 1)));
    assert!(!cap_hit);
    assert_eq!(attached, 0);
    assert_eq!(
        primary_missing.requests(),
        vec![(None, CaptureMode::AppByPid)]
    );

    let primary_failed = FakeCapture::failing_absent();
    let result = super::screenshots_for(
        Some(&primary_failed),
        42,
        &defaults,
        None,
        &[8],
        true,
        &clock,
        Duration::ZERO,
        1,
        false,
    );
    assert_eq!(result, Err(Box::new(Result::failure("capture failed"))));
    assert_eq!(
        primary_failed.requests(),
        vec![(None, CaptureMode::AppByPid)]
    );

    let extra_failed = FakeCapture::new(Some(9));
    let result = super::screenshots_for(
        Some(&extra_failed),
        42,
        &defaults,
        Some(7),
        &[8, 9, 10],
        true,
        &clock,
        Duration::ZERO,
        3,
        false,
    );
    assert_eq!(result, Err(Box::new(Result::failure("capture failed"))));
    assert_eq!(
        extra_failed.requests(),
        vec![
            (Some(7), CaptureMode::WindowById),
            (Some(8), CaptureMode::WindowById),
            (Some(9), CaptureMode::WindowById),
        ]
    );
    let result = super::screenshots_for(
        None,
        42,
        &defaults,
        Some(7),
        &[8],
        true,
        &clock,
        Duration::ZERO,
        1,
        false,
    );
    assert_eq!(result, Ok((Vec::<Attachment>::new(), None, false, 0)));
}

#[test]
fn test_get_app_state_screenshots_for_message_error_uses_display_text() {
    // Arrange
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let capture = FakeCapture::failing_absent().with_error_kind(FakeCaptureError::Message);

    // Act
    let result = super::screenshots_for(
        Some(&capture),
        42,
        &Args::default(),
        None,
        &[],
        false,
        &clock,
        Duration::ZERO,
        0,
        false,
    );

    // Assert
    assert_eq!(result, Err(Box::new(Result::failure("capture failed"))));
}

#[test]
fn test_get_app_state_screenshots_for_crop_error_uses_display_text() {
    // Arrange
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let capture = FakeCapture::failing_absent().with_error_kind(FakeCaptureError::Crop);

    // Act
    let result = super::screenshots_for(
        Some(&capture),
        42,
        &Args::default(),
        None,
        &[],
        false,
        &clock,
        Duration::ZERO,
        0,
        false,
    );

    // Assert
    assert_eq!(
        result,
        Err(Box::new(Result::failure(
            "requested window crop is outside the captured display"
        )))
    );
}

#[test]
fn test_get_app_state_screenshots_for_permission_denied_uses_display_text() {
    // Arrange
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let capture = FakeCapture::failing_absent().with_error_kind(FakeCaptureError::PermissionDenied);

    // Act
    let result = super::screenshots_for(
        Some(&capture),
        42,
        &Args::default(),
        None,
        &[],
        false,
        &clock,
        Duration::ZERO,
        0,
        false,
    );

    // Assert
    assert_eq!(
        result,
        Err(Box::new(Result::failure(
            "screen recording permission denied"
        )))
    );
}

#[test]
fn test_get_app_state_full_mode_primary_capture_failure_returns_failure_without_publish() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .withf(|request: &CaptureRequest| {
            request.pid == 42 && matches!(request.window_id, Some(7 | 8))
        })
        .times(2)
        .returning(|_| Ok(snapshot(1)));
    provider
        .expect_readback_capture()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Ok(()));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, true));
    let mut clock = MockClock::new();
    clock.expect_now().times(2).returning(|| Duration::ZERO);
    let capture = FakeCapture::new(Some(7));
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: Some(&capture),
    };
    let args = Args {
        pid: Some(42),
        mode: Mode::Full,
        additional_window_ids: Some(vec![8]),
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert_eq!(result, Result::failure("capture failed"));
    assert_eq!(capture.requests(), vec![(Some(7), CaptureMode::WindowById)]);
    assert_eq!(store.entry(42), None);
}

#[test]
fn test_get_app_state_full_mode_extra_capture_failure_returns_failure_without_publish() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .withf(|request: &CaptureRequest| {
            request.pid == 42 && matches!(request.window_id, Some(7..=10))
        })
        .times(4)
        .returning(|_| Ok(snapshot(1)));
    provider
        .expect_readback_capture()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Ok(()));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, true));
    let mut clock = MockClock::new();
    clock.expect_now().times(6).returning(|| Duration::ZERO);
    let capture = FakeCapture::new(Some(9));
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: Some(&capture),
    };
    let args = Args {
        pid: Some(42),
        mode: Mode::Full,
        additional_window_ids: Some(vec![8, 9, 10]),
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert_eq!(result, Result::failure("capture failed"));
    assert_eq!(
        capture.requests(),
        vec![
            (Some(7), CaptureMode::WindowById),
            (Some(8), CaptureMode::WindowById),
            (Some(9), CaptureMode::WindowById),
        ]
    );
    assert_eq!(store.entry(42), None);
}

#[test]
fn test_get_app_state_image_mode_capture_failure_returns_failure() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_readback_capture()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Ok(()));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(false, true));
    let mut clock = MockClock::new();
    clock.expect_now().times(1).returning(|| Duration::ZERO);
    let capture = FakeCapture::new(Some(7));
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: Some(&capture),
    };
    let args = Args {
        pid: Some(42),
        mode: Mode::Image,
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert_eq!(result, Result::failure("capture failed"));
    assert_eq!(capture.requests(), vec![(Some(7), CaptureMode::WindowById)]);
    assert_eq!(store.entry(42), None);
}

#[test]
fn test_get_app_state_extra_window_warning_variants() {
    assert_eq!(super::extra_window_warning(false, 3, 3), None);
    assert_eq!(
        super::extra_window_warning(false, 5, 3),
        Some(format!("{}2", super::WARNING_WITHHELD_PREFIX))
    );
    assert_eq!(
        super::extra_window_warning(true, 3, 1),
        Some(format!("{}2", super::WARNING_WITHHELD_PREFIX))
    );
    assert_eq!(
        super::extra_window_warning(true, 1, 2),
        Some(format!("{}0", super::WARNING_WITHHELD_PREFIX))
    );
}

#[test]
fn test_get_app_state_image_result_readback_success_and_error() {
    let args = Args {
        mode: Mode::Image,
        ..Args::default()
    };
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let mut provider = MockObservationProvider::new();
    provider
        .expect_readback_capture()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(None))
        .times(1)
        .returning(|_, _| Err(PlatformError::TimedOut));
    let failed = super::image_result(None, &provider, &clock, 42, None, None, &args);
    assert_eq!(failed.error.as_deref(), Some("platform call timed out"));

    let mut provider = MockObservationProvider::new();
    provider
        .expect_readback_capture()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Ok(()));
    let target = window(7, 42, 0, 100.0, 100.0, "Main");
    let ok = super::image_result(
        None,
        &provider,
        &clock,
        42,
        Some("com.example.ada".to_owned()),
        Some(&target),
        &args,
    );
    assert!(ok.ok);
    assert_eq!(ok.pid, 42);
    assert_eq!(ok.app_bundle, "com.example.ada");
    assert!(ok.tree_text.is_empty());
    assert!(ok.attachments.is_empty());
}

#[test]
fn test_get_app_state_lookup_window_filters_predicate_branches() {
    let windows = vec![
        window(1, 99, 0, 100.0, 100.0, "Other pid"),
        window(2, 42, 1, 100.0, 100.0, "Wrong layer"),
        window(3, 42, 0, 0.5, 100.0, "Narrow"),
        window(4, 42, 0, 100.0, 0.5, "Short"),
        window(7, 42, 0, 100.0, 100.0, "Main"),
    ];
    let found = super::lookup_window(&windows, &Args::default(), 42)
        .expect("lookup ok")
        .map(|window| window.window_id);
    assert_eq!(found, Some(7));
    let explicit = Args {
        window_id: Some(7),
        ..Args::default()
    };
    let found = super::lookup_window(&windows, &explicit, 42)
        .expect("explicit lookup ok")
        .map(|window| window.window_id);
    assert_eq!(found, Some(7));
}

#[test]
fn test_get_app_state_extra_window_ids_filters_and_dedupes() {
    let args = Args {
        additional_window_ids: Some(vec![5, 7, 7, 8]),
        ..Args::default()
    };
    let windows = vec![
        window(1, 99, 0, 100.0, 100.0, "Other pid"),
        window(2, 42, 1, 100.0, 100.0, "Wrong layer"),
        window(3, 42, 0, 0.5, 100.0, "Narrow"),
        window(4, 42, 0, 100.0, 0.5, "Short"),
        window(5, 42, 0, 100.0, 100.0, "Primary"),
        window(7, 42, 0, 100.0, 100.0, "Extra 7"),
        window(8, 42, 0, 100.0, 100.0, "Extra 8"),
        window(9, 42, 0, 100.0, 100.0, "Extra 9"),
    ];
    assert_eq!(
        super::extra_window_ids(&args, &windows, 42, Some(5)),
        vec![7, 8, 9]
    );
}

#[test]
fn test_get_app_state_saved_page_propagates_truncated_snapshot() {
    let mut store = ObservedSnapshotStore::new();
    let mut saved = snapshot(2);
    saved.truncated = true;
    let id = seed_saved_page(&mut store, saved, "", None, 5.0);
    let result = run_saved_page_request(&mut store, page_request_args(&id), Duration::from_secs(6));
    assert!(result.ok);
    assert!(result.truncated);
}

#[test]
fn test_get_app_state_full_mode_cap_hit_skips_extra_screenshots_and_matches_warning() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .withf(|request: &CaptureRequest| {
            request.pid == 42 && matches!(request.window_id, Some(7..=9))
        })
        .times(3)
        .returning(|request| {
            if matches!(request.window_id, Some(7 | 8)) {
                Ok(snapshot(1))
            } else {
                Err(PlatformError::TimedOut)
            }
        });
    provider
        .expect_readback_capture()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Ok(()));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, true));
    let mut clock = MockClock::new();
    clock.expect_now().times(3).returning(|| Duration::ZERO);
    let capture = FakeCapture::new(None);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: Some(&capture),
    };
    let args = Args {
        pid: Some(42),
        mode: Mode::Full,
        additional_window_ids: Some(vec![8, 9, 10]),
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert!(result.ok);
    assert!(result.truncated);
    assert_eq!(capture.requests(), vec![(Some(7), CaptureMode::WindowById)]);
    assert_eq!(
        result
            .attachments
            .iter()
            .map(|attachment| attachment.id.as_str())
            .collect::<Vec<_>>(),
        vec!["screenshot"]
    );
    assert!(
        result
            .tree_text
            .contains("additional window images withheld 3")
    );
}

#[test]
fn test_get_app_state_full_mode_screenshot_extras_stop_at_capture_cap() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .withf(|request: &CaptureRequest| {
            request.pid == 42 && matches!(request.window_id, Some(7..=9))
        })
        .times(3)
        .returning(|_| Ok(snapshot(1)));
    provider
        .expect_readback_capture()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Ok(()));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, true));
    let mut clock = MockClock::new();
    clock.expect_now().times(5).returning(clock_sequence(vec![
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
        Duration::from_secs(10),
    ]));
    let capture = FakeCapture::new(None);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: Some(&capture),
    };
    let args = Args {
        pid: Some(42),
        mode: Mode::Full,
        additional_window_ids: Some(vec![8, 9]),
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert!(result.ok);
    assert!(result.truncated);
    assert_eq!(
        capture.requests(),
        vec![
            (Some(7), CaptureMode::WindowById),
            (Some(8), CaptureMode::WindowById),
        ]
    );
    assert_eq!(
        result
            .attachments
            .iter()
            .map(|attachment| attachment.id.as_str())
            .collect::<Vec<_>>(),
        vec!["screenshot", "screenshot:8"]
    );
    assert!(
        result
            .tree_text
            .contains("additional window images withheld 1")
    );
}

#[test]
fn test_get_app_state_image_mode_with_capture_attaches_primary_screenshot() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_readback_capture()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Ok(()));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(false, true));
    let mut clock = MockClock::new();
    clock.expect_now().times(1).returning(|| Duration::ZERO);
    let capture = FakeCapture::new(None).with_dimensions(640, 480);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: Some(&capture),
    };
    let args = Args {
        pid: Some(42),
        mode: Mode::Image,
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert!(result.ok);
    assert_eq!(capture.requests(), vec![(Some(7), CaptureMode::WindowById)]);
    assert_eq!(result.screenshot_width, Some(640));
    assert_eq!(result.screenshot_height, Some(480));
    assert_eq!(
        result
            .attachments
            .iter()
            .map(|attachment| attachment.id.as_str())
            .collect::<Vec<_>>(),
        vec!["screenshot"]
    );
}

#[test]
fn test_get_app_state_publish_trims_padded_ax_filter_in_page_lease() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(CaptureRequest {
            pid: 42,
            window_id: Some(7),
        }))
        .times(1)
        .returning(|_| Ok(snapshot(2)));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(5));
    let mut store = ObservedSnapshotStore::new();
    let args = Args {
        pid: Some(42),
        ax_filter: Some("  node  ".to_owned()),
        ..Args::default()
    };
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };

    // Act
    let result = run(context, args);

    // Assert
    assert!(result.ok);
    assert_eq!(
        store.page_lease().map(|lease| lease.filter.as_str()),
        Some("node")
    );
}

#[test]
fn test_get_app_state_saved_page_accepts_padded_ax_filter_after_publish() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(CaptureRequest {
            pid: 42,
            window_id: Some(7),
        }))
        .times(1)
        .returning(|_| Ok(snapshot(3)));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(5));
    let mut store = ObservedSnapshotStore::new();
    let published = {
        let context = RunContext {
            apps: &apps,
            provider: &provider,
            permissions: &permissions,
            clock: &clock,
            store: &mut store,
            capture: None,
        };
        run(
            context,
            Args {
                pid: Some(42),
                ax_filter: Some("  node  ".to_owned()),
                ..Args::default()
            },
        )
    };
    let snapshot_id = published.snapshot_id.clone().unwrap_or_default();
    let page_args = Args {
        pid: Some(42),
        snapshot_id: Some(snapshot_id.clone()),
        offset: Some(1),
        limit: 1,
        ax_filter: Some("  node  ".to_owned()),
        ..Args::default()
    };

    // Act
    let page = run_saved_page_request(&mut store, page_args, Duration::from_secs(6));

    // Assert
    assert_eq!(
        (page.ok, page.pid, page.tree_text.as_str()),
        (true, 42, "  - node 1")
    );
}

#[test]
fn test_get_app_state_full_mode_with_capture_renders_screenshot_dimensions() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(CaptureRequest {
            pid: 42,
            window_id: Some(7),
        }))
        .times(1)
        .returning(|_| Ok(snapshot(1)));
    provider
        .expect_readback_capture()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Ok(()));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, true));
    let mut clock = MockClock::new();
    clock.expect_now().times(1).returning(|| Duration::ZERO);
    let capture = FakeCapture::new(None).with_dimensions(320, 200);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: Some(&capture),
    };
    let args = Args {
        pid: Some(42),
        mode: Mode::Full,
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert!(result.ok);
    assert!(result.tree_text.contains("- screenshot: 320×200 px"));
    assert!(
        !result
            .tree_text
            .contains("- screenshot: none — no image attached")
    );
    assert_eq!(result.screenshot_width, Some(320));
    assert_eq!(result.screenshot_height, Some(200));
    assert_eq!(
        store.entry(42).and_then(|entry| entry.snapshot.screenshot),
        Some(crate::observation::snapshot::ScreenshotDimensions {
            width: 320,
            height: 200,
        })
    );
    assert_eq!(
        result
            .attachments
            .iter()
            .map(|attachment| attachment.id.as_str())
            .collect::<Vec<_>>(),
        vec!["screenshot"]
    );
}

#[test]
fn test_get_app_state_full_mode_without_capture_keeps_screenshot_none_line() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| label());
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification::default());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(CaptureRequest {
            pid: 42,
            window_id: Some(7),
        }))
        .times(1)
        .returning(|_| Ok(snapshot(1)));
    provider
        .expect_readback_capture()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Ok(()));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, true));
    let mut clock = MockClock::new();
    clock.expect_now().times(1).returning(|| Duration::ZERO);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        pid: Some(42),
        mode: Mode::Full,
        ..Args::default()
    };

    // Act
    let result = run(context, args);

    // Assert
    assert!(result.ok);
    assert!(
        result
            .tree_text
            .contains("- screenshot: none — no image attached")
    );
    assert_eq!(result.screenshot_width, None);
    assert_eq!(result.screenshot_height, None);
    assert_eq!(
        store.entry(42).and_then(|entry| entry.snapshot.screenshot),
        None
    );
}

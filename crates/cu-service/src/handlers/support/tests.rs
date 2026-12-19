// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the shared handler support seams.

use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use serde_json::json;

use cu_core::clock::Clock;
use cu_core::error::ToolFailure;
use cu_core::input::pending_writes::Operation;
use cu_core::input::preflight::ActionWindowState;
use cu_core::observation::binding::STALE_BINDING_ERROR;
use cu_core::observation::page::PageLease;
use cu_core::observation::snapshot::store::SnapshotPublish;
use cu_core::observation::snapshot::{AxNode, AxSnapshot, WindowInfo, WindowRole};
use cu_core::platform::{
    AppEntry, AppId, AppLabel, Permissions, PlatformError, PlatformWindow, ProcessAndWindows,
    SupplementalWindow, WindowBounds,
};
use cu_core::test_platform::TestPlatform;

use super::super::{EngineState, HandlerPlatform};
use super::{
    ERROR_ENCODE_RESULT, ERROR_PENDING_SCOPE_UNAVAILABLE, HandlerActionState, PreflightInputs,
    SharedInputState, assess_pending, encode_body, encode_result, input_clock, record_pending,
    run_preflight, serialize_or_failure, should_record_pending,
};

static TEST_PLATFORM: TestPlatform = TestPlatform;

mod mock_platform {
    use super::*;

    mockall::mock! {
        pub Platform {}
        impl ProcessAndWindows for Platform {
            fn running_apps(&self) -> Result<Vec<AppId>, PlatformError>;
            fn list_apps(&self, running_only: bool) -> Result<Vec<AppEntry>, PlatformError>;
            fn windows(&self) -> Result<Vec<PlatformWindow>, PlatformError>;
            fn supplemental_windows(
                &self,
                pid: i32,
                timeout_seconds: f32,
            ) -> Result<Vec<SupplementalWindow>, PlatformError>;
            fn app_label(&self, pid: i32) -> Option<AppLabel>;
            fn launch_app(
                &self,
                app: &str,
                timeout: Duration,
            ) -> Result<Option<i32>, PlatformError>;
            fn frontmost_pid(&self) -> Option<i32>;
            fn activate_application(
                &self,
                pid: i32,
                window_id: Option<u32>,
            ) -> Result<(), PlatformError>;
        }
        impl HandlerPlatform for Platform {
            fn permissions<'a>(&'a self) -> Option<&'a dyn Permissions>;
            fn clock<'a>(&'a self) -> Option<&'a dyn Clock>;
        }
    }
}

use mock_platform::MockPlatform;

fn snapshot_with_node(index: i64) -> AxSnapshot {
    AxSnapshot {
        pid: 42,
        app: "com.example.app".to_owned(),
        primary_window_id: Some(7),
        nodes: vec![AxNode {
            index,
            depth: 0,
            description: "node".to_owned(),
        }],
        ..AxSnapshot::default()
    }
}

fn bound_state(lease_started_at: Option<f64>) -> (EngineState, String) {
    let mut state = EngineState::default();
    let id = state.snapshots.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot_with_node(1),
        captured_at: Duration::ZERO,
    });
    if let Some(started_at) = lease_started_at {
        state.snapshots.set_page_lease(Some(PageLease {
            pid: 42,
            id: id.clone(),
            filter: String::new(),
            bundle: "com.example.app".to_owned(),
            app_selector: Some("Example".to_owned()),
            started_at,
        }));
    }
    (state, id)
}

fn platform_with_clock() -> MockPlatform {
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform
}

struct Failing;

impl Serialize for Failing {
    fn serialize<S: serde::Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom("fail"))
    }
}

fn snapshot() -> AxSnapshot {
    AxSnapshot {
        pid: 42,
        app: "com.example.app".to_owned(),
        primary_window_id: Some(7),
        windows: vec![WindowInfo {
            window_id: 7,
            title: "Example".to_owned(),
            role: WindowRole::Primary,
            frame: None,
        }],
        ..AxSnapshot::default()
    }
}

fn publish(state: &mut EngineState) -> String {
    state.snapshots.publish(SnapshotPublish {
        pid: 42,
        snapshot: snapshot(),
        captured_at: std::time::Duration::ZERO,
    })
}

#[test]
fn test_support_serialize_or_failure_maps_encode_failure() {
    // Arrange / Act
    let failed = serialize_or_failure(&Failing);

    // Assert
    assert_eq!(failed, json!({"ok": false, "error": ERROR_ENCODE_RESULT}));
}

#[test]
fn test_support_encode_body_maps_encode_failure() {
    // Arrange / Act
    let failed = encode_body(&Failing);

    // Assert
    assert_eq!(
        failed,
        Err(Box::new(
            ToolFailure::preflight(ERROR_ENCODE_RESULT).into_result()
        ))
    );
}

#[test]
fn test_support_encode_body_returns_json_string() {
    // Arrange / Act
    let encoded = encode_body(&json!({"a": 1}));

    // Assert
    assert_eq!(encoded, Ok("{\"a\":1}".to_owned()));
}

#[test]
fn test_support_encode_result_returns_result_json() {
    // Arrange / Act
    let value = encode_result(cu_core::input::verify::unverifiable());

    // Assert
    assert_eq!(value["ok"], json!(true));
}

#[test]
fn test_support_should_record_pending_truth_table() {
    // Arrange
    let mut unverifiable = cu_core::input::verify::unverifiable();
    unverifiable.ok = false;
    let mut verified = cu_core::input::verify::unverifiable();
    verified.verified = Some(true);
    let plain_failure = ToolFailure::preflight("platform service unavailable").into_result();

    // Act / Assert
    assert!(should_record_pending(&unverifiable));
    assert!(!should_record_pending(&verified));
    assert!(!should_record_pending(&plain_failure));
}

#[test]
fn test_support_input_clock_derives_deadline_from_platform_clock() {
    // Arrange
    let platform = TestPlatform::new();

    // Act
    let clock = input_clock(&platform).ok();

    // Assert
    assert_eq!(
        clock.map(|clock| (clock.clock.now(), clock.deadline)),
        Some((
            std::time::Duration::from_millis(500),
            std::time::Duration::from_millis(500) + super::DEFAULT_INPUT_DEADLINE
        ))
    );
}

#[test]
fn test_support_input_clock_without_clock_returns_unavailable() {
    // Arrange
    let platform = cu_core::platform::MockProcessAndWindows::new();

    // Act
    let clock = input_clock(&platform);

    // Assert
    assert_eq!(
        clock.err(),
        Some(ToolFailure::preflight(
            PlatformError::Unavailable.to_string()
        ))
    );
}

#[test]
fn test_support_run_preflight_without_permissions_returns_unavailable() {
    // Arrange
    let platform = cu_core::platform::MockProcessAndWindows::new();
    let state = EngineState::default();
    let inputs = PreflightInputs {
        pid: Some(42),
        app: None,
        window_id: None,
        screenshot_id: None,
        snapshot_id: None,
        index: None,
        needs_geometry: false,
        needs_snapshot: false,
    };

    // Act
    let result = run_preflight(&platform, &state, &inputs);

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(
            PlatformError::Unavailable.to_string()
        ))
    );
}

#[test]
fn test_support_action_state_window_exists_reads_windows() {
    // Arrange
    let platform = TestPlatform::new();
    let state = EngineState::default();
    let action = HandlerActionState {
        platform: &platform,
        snapshots: &state.snapshots,
    };

    // Act / Assert
    assert_eq!(action.window_exists(42, 7), Ok(true));
    assert_eq!(action.window_exists(42, 8), Ok(false));
    assert_eq!(action.window_exists(43, 7), Ok(false));
}

#[test]
fn test_support_action_state_window_exists_maps_window_list_error() {
    // Arrange
    let mut platform = cu_core::platform::MockProcessAndWindows::new();
    platform
        .expect_windows()
        .times(1)
        .return_const(Err(PlatformError::Unavailable));
    let state = EngineState::default();
    let action = HandlerActionState {
        platform: &platform,
        snapshots: &state.snapshots,
    };

    // Act
    let result = action.window_exists(42, 7);

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(
            PlatformError::Unavailable.to_string()
        ))
    );
}

#[test]
fn test_support_action_state_snapshot_and_screenshot_checks() {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let missing = HandlerActionState {
        platform: &platform,
        snapshots: &state.snapshots,
    };
    let missing_snapshot = missing.snapshot_available(42, None);
    let missing_screenshot = missing.screenshot_current(42, None, "screenshot");
    let id = publish(&mut state);
    let action = HandlerActionState {
        platform: &platform,
        snapshots: &state.snapshots,
    };

    // Act
    let available = action.snapshot_available(42, Some(7));
    let wrong_window = action.snapshot_available(42, Some(8));
    let current = action.screenshot_current(42, Some(7), &id);
    let default_anchor = action.screenshot_current(42, None, "screenshot");
    let stale = action.screenshot_current(42, Some(7), "other");
    let wrong_anchor_window = action.screenshot_current(42, Some(8), &id);

    // Assert
    assert_eq!(missing_snapshot, Ok(false));
    assert_eq!(missing_screenshot, Ok(false));
    assert_eq!(available, Ok(true));
    assert_eq!(wrong_window, Ok(false));
    assert_eq!(current, Ok(true));
    assert_eq!(default_anchor, Ok(true));
    assert_eq!(stale, Ok(false));
    assert_eq!(wrong_anchor_window, Ok(false));
}

#[test]
fn test_support_action_state_geometry_reads_windows() {
    // Arrange
    let platform = TestPlatform::new();
    let state = EngineState::default();
    let action = HandlerActionState {
        platform: &platform,
        snapshots: &state.snapshots,
    };

    // Act / Assert
    assert_eq!(action.geometry_available(42, None), Ok(true));
    assert_eq!(action.geometry_available(42, Some(7)), Ok(true));
    assert_eq!(action.geometry_available(42, Some(8)), Ok(false));
    assert_eq!(action.geometry_available(43, None), Ok(false));
}

#[test]
fn test_support_action_state_geometry_maps_window_list_error() {
    // Arrange
    let mut platform = cu_core::platform::MockProcessAndWindows::new();
    platform
        .expect_windows()
        .times(1)
        .return_const(Err(PlatformError::TimedOut));
    let state = EngineState::default();
    let action = HandlerActionState {
        platform: &platform,
        snapshots: &state.snapshots,
    };

    // Act
    let result = action.geometry_available(42, None);

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(PlatformError::TimedOut.to_string()))
    );
}

#[test]
fn test_support_pending_ladder_records_and_blocks_next_write() {
    // Arrange
    let platform = TestPlatform::new();
    let state = EngineState::default();
    let operation = Operation::Other;
    let initial = assess_pending(&platform, &state, 42, None, &operation);

    // Act
    let recorded = record_pending(&platform, &state, 42, None, operation.clone());
    let blocked = assess_pending(&platform, &state, 42, None, &operation);
    let has_pending = state.input.has_pending(42, None);

    // Assert
    assert_eq!(initial, Ok(()));
    assert_eq!(recorded, Ok(()));
    assert!(blocked.is_err());
    assert!(has_pending);
}

#[test]
fn test_support_record_pending_without_launch_date_refuses_typed() {
    // Arrange
    let platform = cu_core::platform::MockProcessAndWindows::new();
    let state = EngineState::default();

    // Act
    let result = record_pending(&platform, &state, 42, None, Operation::Other);

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(ERROR_PENDING_SCOPE_UNAVAILABLE))
    );
}

#[test]
fn test_support_shared_input_state_is_debug_and_records_click_release() {
    // Arrange
    let shared = SharedInputState::new();
    shared.release_public_click(9);

    // Act
    let debug = format!("{shared:?}");
    let released = shared.last_click_release();

    // Assert
    assert!(debug.contains("SharedInputState"));
    assert_eq!(released, Some(9));
}

#[test]
fn test_support_run_preflight_foreign_snapshot_id_returns_stale_binding_error() {
    let (state, _id) = bound_state(Some(0.0));
    let mut platform = platform_with_clock();
    platform
        .expect_windows()
        .times(0)
        .returning(|| Ok(Vec::new()));
    let inputs = PreflightInputs {
        pid: Some(42),
        app: None,
        window_id: None,
        screenshot_id: None,
        snapshot_id: Some("foreign"),
        index: Some(1),
        needs_geometry: false,
        needs_snapshot: true,
    };

    let result = run_preflight(&platform, &state, &inputs);

    assert_eq!(result, Err(ToolFailure::preflight(STALE_BINDING_ERROR)));
}

#[test]
fn test_support_run_preflight_app_mismatch_returns_stale_binding_error() {
    let (state, id) = bound_state(Some(0.0));
    let mut platform = platform_with_clock();
    platform
        .expect_windows()
        .times(0)
        .returning(|| Ok(Vec::new()));
    let inputs = PreflightInputs {
        pid: Some(42),
        app: Some("Mail"),
        window_id: None,
        screenshot_id: None,
        snapshot_id: Some(&id),
        index: None,
        needs_geometry: false,
        needs_snapshot: true,
    };

    let result = run_preflight(&platform, &state, &inputs);

    assert_eq!(result, Err(ToolFailure::preflight(STALE_BINDING_ERROR)));
}

#[test]
fn test_support_run_preflight_window_mismatch_returns_stale_binding_error() {
    let (state, id) = bound_state(None);
    let mut platform = platform_with_clock();
    platform
        .expect_windows()
        .times(0)
        .returning(|| Ok(Vec::new()));
    let inputs = PreflightInputs {
        pid: Some(42),
        app: None,
        window_id: Some(8),
        screenshot_id: None,
        snapshot_id: Some(&id),
        index: None,
        needs_geometry: false,
        needs_snapshot: true,
    };

    let result = run_preflight(&platform, &state, &inputs);

    assert_eq!(result, Err(ToolFailure::preflight(STALE_BINDING_ERROR)));
}

#[test]
fn test_support_run_preflight_expired_lease_returns_stale_binding_error() {
    let (state, id) = bound_state(Some(-60.0));
    let mut platform = platform_with_clock();
    platform
        .expect_windows()
        .times(0)
        .returning(|| Ok(Vec::new()));
    let inputs = PreflightInputs {
        pid: Some(42),
        app: None,
        window_id: None,
        screenshot_id: None,
        snapshot_id: Some(&id),
        index: None,
        needs_geometry: false,
        needs_snapshot: true,
    };

    let result = run_preflight(&platform, &state, &inputs);

    assert_eq!(result, Err(ToolFailure::preflight(STALE_BINDING_ERROR)));
}

#[test]
fn test_support_run_preflight_lease_at_60_second_boundary_returns_stale_binding_error() {
    let (state, id) = bound_state(Some(-59.5));
    let mut platform = platform_with_clock();
    platform
        .expect_windows()
        .times(0)
        .returning(|| Ok(Vec::new()));
    let inputs = PreflightInputs {
        pid: Some(42),
        app: None,
        window_id: None,
        screenshot_id: None,
        snapshot_id: Some(&id),
        index: None,
        needs_geometry: false,
        needs_snapshot: true,
    };

    let result = run_preflight(&platform, &state, &inputs);

    assert_eq!(result, Err(ToolFailure::preflight(STALE_BINDING_ERROR)));
}

#[test]
fn test_support_run_preflight_index_without_snapshot_returns_stale_binding_error() {
    let state = EngineState::default();
    let mut platform = platform_with_clock();
    platform
        .expect_windows()
        .times(0)
        .returning(|| Ok(Vec::new()));
    let inputs = PreflightInputs {
        pid: Some(42),
        app: None,
        window_id: None,
        screenshot_id: None,
        snapshot_id: None,
        index: Some(1),
        needs_geometry: false,
        needs_snapshot: false,
    };

    let result = run_preflight(&platform, &state, &inputs);

    assert_eq!(result, Err(ToolFailure::preflight(STALE_BINDING_ERROR)));
}

#[test]
fn test_support_run_preflight_matching_binding_is_accepted() {
    let (state, id) = bound_state(Some(0.0));
    let mut platform = platform_with_clock();
    platform.expect_windows().times(1).returning(|| {
        Ok(vec![PlatformWindow {
            window_id: 7,
            pid: 42,
            layer: 0,
            bounds: WindowBounds {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 50.0,
            },
            title: "Main".to_owned(),
        }])
    });
    let inputs = PreflightInputs {
        pid: Some(42),
        app: Some(" com.example.app "),
        window_id: Some(7),
        screenshot_id: None,
        snapshot_id: Some(&id),
        index: Some(1),
        needs_geometry: false,
        needs_snapshot: true,
    };

    let result = run_preflight(&platform, &state, &inputs);

    assert_eq!(result, Ok(42));
}

#[test]
fn test_support_run_preflight_window_only_skips_snapshot_binding_and_keeps_live_window() {
    // Arrange
    let state = EngineState::default();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform.expect_clock().times(0);
    platform.expect_windows().times(1).returning(|| {
        Ok(vec![PlatformWindow {
            window_id: 7,
            pid: 42,
            layer: 0,
            bounds: WindowBounds {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 50.0,
            },
            title: "Main".to_owned(),
        }])
    });
    let inputs = PreflightInputs {
        pid: Some(42),
        app: None,
        window_id: Some(7),
        screenshot_id: None,
        snapshot_id: None,
        index: None,
        needs_geometry: false,
        needs_snapshot: false,
    };

    // Act
    let result = run_preflight(&platform, &state, &inputs);

    // Assert
    assert_eq!(result, Ok(42));
}

#[test]
fn test_support_run_preflight_window_only_missing_window_refuses_live_window() {
    // Arrange
    let state = EngineState::default();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform.expect_clock().times(0);
    platform
        .expect_windows()
        .times(1)
        .returning(|| Ok(Vec::new()));
    let inputs = PreflightInputs {
        pid: Some(42),
        app: None,
        window_id: Some(8),
        screenshot_id: None,
        snapshot_id: None,
        index: None,
        needs_geometry: false,
        needs_snapshot: false,
    };

    // Act
    let result = run_preflight(&platform, &state, &inputs);

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight(
            "window_id 8 is no longer available for pid 42"
        ))
    );
}

#[test]
fn test_support_run_preflight_without_binding_fields_skips_binding_check() {
    let state = EngineState::default();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform.expect_clock().times(0);
    platform
        .expect_windows()
        .times(0)
        .returning(|| Ok(Vec::new()));
    let inputs = PreflightInputs {
        pid: Some(42),
        app: None,
        window_id: None,
        screenshot_id: None,
        snapshot_id: None,
        index: None,
        needs_geometry: false,
        needs_snapshot: false,
    };

    let result = run_preflight(&platform, &state, &inputs);

    assert_eq!(result, Ok(42));
}

#[test]
fn test_support_run_preflight_out_of_range_index_returns_typed_message() {
    let (state, _id) = bound_state(None);
    let mut platform = platform_with_clock();
    platform
        .expect_windows()
        .times(0)
        .returning(|| Ok(Vec::new()));
    let inputs = PreflightInputs {
        pid: Some(42),
        app: None,
        window_id: None,
        screenshot_id: None,
        snapshot_id: None,
        index: Some(9),
        needs_geometry: false,
        needs_snapshot: false,
    };

    let result = run_preflight(&platform, &state, &inputs);

    assert_eq!(
        result,
        Err(ToolFailure::preflight(
            "index 9 is out of range for 1 saved nodes"
        ))
    );
}

#[test]
fn test_support_run_preflight_binding_without_clock_returns_unavailable() {
    let state = EngineState::default();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform.expect_clock().times(1).returning(|| None);
    platform
        .expect_windows()
        .times(0)
        .returning(|| Ok(Vec::new()));
    let inputs = PreflightInputs {
        pid: Some(42),
        app: None,
        window_id: None,
        screenshot_id: None,
        snapshot_id: None,
        index: Some(1),
        needs_geometry: false,
        needs_snapshot: false,
    };

    let result = run_preflight(&platform, &state, &inputs);

    assert_eq!(
        result,
        Err(ToolFailure::preflight(
            PlatformError::Unavailable.to_string()
        ))
    );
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
fn test_support_shared_input_state_recovers_after_poisoned_pending_lock() {
    // Arrange
    let state = EngineState::default();
    poison(state.input.pending.as_ref());

    // Act
    let recorded = record_pending(&TestPlatform, &state, 42, None, Operation::Other);
    let has_pending = state.input.has_pending(42, None);

    // Assert
    assert_eq!(recorded, Ok(()));
    assert!(has_pending);
}

#[test]
fn test_support_shared_input_state_recovers_after_poisoned_click_release_lock() {
    // Arrange
    let shared = SharedInputState::new();
    poison(shared.click_release.as_ref());

    // Act
    shared.release_public_click(42);
    let released = shared.last_click_release();

    // Assert
    assert_eq!(released, Some(42));
}

#[test]
fn test_support_shared_input_state_recovers_after_poisoned_dropped_element_lock() {
    // Arrange
    let shared = SharedInputState::new();
    poison(shared.dropped_element.as_ref());

    // Act
    shared.drop_cached_ax_element(7);
    let dropped = shared.last_dropped_element();

    // Assert
    assert_eq!(dropped, Some(7));
}

#[test]
fn test_support_action_state_windowless_snapshot_matches_any_window() {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let id = state.snapshots.publish(SnapshotPublish {
        pid: 42,
        snapshot: AxSnapshot {
            pid: 42,
            app: "com.example.app".to_owned(),
            primary_window_id: None,
            ..AxSnapshot::default()
        },
        captured_at: Duration::ZERO,
    });
    let action = HandlerActionState {
        platform: &platform,
        snapshots: &state.snapshots,
    };

    // Act
    let available = action.snapshot_available(42, Some(7));
    let current = action.screenshot_current(42, Some(7), &id);

    // Assert
    assert_eq!((available, current), (Ok(true), Ok(true)));
}

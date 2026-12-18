// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the shared handler support seams.

use serde::Serialize;
use serde_json::json;

use cu_core::error::ToolFailure;
use cu_core::input::pending_writes::Operation;
use cu_core::input::preflight::ActionWindowState;
use cu_core::observation::snapshot::store::SnapshotPublish;
use cu_core::observation::snapshot::{AxSnapshot, WindowInfo, WindowRole};
use cu_core::platform::PlatformError;
use cu_core::test_platform::TestPlatform;

use super::super::EngineState;
use super::{
    ERROR_ENCODE_RESULT, ERROR_PENDING_SCOPE_UNAVAILABLE, HandlerActionState, PreflightInputs,
    SharedInputState, assess_pending, encode_body, encode_result, input_clock, record_pending,
    run_preflight, serialize_or_failure, should_record_pending,
};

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
        needs_geometry: false,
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

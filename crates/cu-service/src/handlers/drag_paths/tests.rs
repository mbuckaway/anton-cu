// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `drag_paths` handler at the engine edge (RE4 RT45).

use std::time::Duration;

use cu_core::clock::Clock;
use cu_core::input::drag_paths::DragPathsHost;
use cu_core::platform::{
    AppEntry, AppId, AppLabel, Permissions, PlatformError, PlatformWindow, ProcessAndWindows,
    SupplementalWindow,
};
use cu_core::test_platform::TestPlatform;
use serde_json::{Map, json};

use super::handle;
use crate::handlers::{EngineState, HandlerPlatform, dispatch};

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
            fn drag_paths_host<'a>(&'a self) -> Option<&'a dyn DragPathsHost>;
            fn clock<'a>(&'a self) -> Option<&'a dyn Clock>;
        }
    }
}

use mock_platform::MockPlatform;

fn drag_paths_arguments() -> Map<String, serde_json::Value> {
    Map::from_iter([
        ("pid".to_owned(), json!(42)),
        (
            "paths".to_owned(),
            json!([{"points": [[10.0, 20.0], [30.0, 40.0]]}]),
        ),
    ])
}

#[test]
fn test_handlers_drag_paths_bad_args_returns_the_decode_collapse() {
    // Arrange
    let arguments = Map::new();
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": false,
            "error": "bad args",
            "results": [],
            "delivered": 0,
            "total": 0,
            "ms": 0,
        })
    );
}

#[test]
fn test_handlers_drag_paths_invalid_paths_returns_the_validation_error() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        (
            "paths".to_owned(),
            json!([{"points": [[10.0, 20.0]], "hold_ms": 1001}]),
        ),
    ]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": false,
            "error": "paths[0]: points must contain 2...1024 points",
            "results": [false],
            "delivered": 0,
            "total": 1,
            "ms": 0,
        })
    );
}

#[test]
fn test_handlers_drag_paths_without_permissions_returns_unavailable() {
    // Arrange
    let arguments = drag_paths_arguments();
    let platform = cu_core::platform::MockProcessAndWindows::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": false,
            "error": "platform service unavailable",
            "results": [false],
            "delivered": 0,
            "total": 1,
            "ms": 0,
        })
    );
}

#[test]
fn test_handlers_drag_paths_unknown_app_returns_no_target_app() {
    // Arrange
    let mut arguments = drag_paths_arguments();
    arguments.remove("pid");
    arguments.insert("app".to_owned(), json!("Missing.app"));
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": false,
            "error": "no target app",
            "results": [false],
            "delivered": 0,
            "total": 1,
            "ms": 0,
        })
    );
}

#[test]
fn test_handlers_drag_paths_without_host_returns_unavailable() {
    // Arrange
    let arguments = drag_paths_arguments();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_drag_paths_host()
        .times(1)
        .returning(|| None);

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": false,
            "error": "platform service unavailable",
            "results": [false],
            "delivered": 0,
            "total": 1,
            "ms": 0,
        })
    );
}

#[test]
fn test_handlers_drag_paths_returns_the_bespoke_envelope() {
    // Arrange
    let arguments = drag_paths_arguments();
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "error": null,
            "results": [true],
            "delivered": 1,
            "total": 1,
            "ms": 0,
            "cursor_in_window": false,
        })
    );
}

#[test]
fn test_handlers_drag_paths_explicit_window_without_snapshot_is_accepted() {
    // Arrange
    let mut arguments = drag_paths_arguments();
    arguments.insert("window_id".to_owned(), json!(7));
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "error": null,
            "results": [true],
            "delivered": 1,
            "total": 1,
            "ms": 0,
            "cursor_in_window": false,
        })
    );
}

#[test]
fn test_handlers_drag_paths_dispatch_returns_the_envelope() {
    // Arrange
    let arguments = drag_paths_arguments();
    let platform = TestPlatform::new();
    let mut state = EngineState::default();

    // Act
    let result = dispatch("drag_paths", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": true,
            "error": null,
            "results": [true],
            "delivered": 1,
            "total": 1,
            "ms": 0,
            "cursor_in_window": false,
        }))
    );
}

#[test]
fn test_handlers_drag_paths_burst_cache_persists_across_requests()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("screenshot_id".to_owned(), json!("screenshot")),
        (
            "paths".to_owned(),
            json!([{"points": [[10.0, 20.0], [30.0, 40.0]]}]),
        ),
    ]);
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    state
        .snapshots
        .publish(cu_core::observation::snapshot::store::SnapshotPublish {
            pid: 42,
            snapshot: cu_core::observation::snapshot::AxSnapshot {
                pid: 42,
                ..cu_core::observation::snapshot::AxSnapshot::default()
            },
            captured_at: Duration::ZERO,
        });

    // Act
    let first = handle(&platform, &arguments, &mut state);
    let cached_after_first = state.input.burst_cache().any_snapshot().is_some();
    let second = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(first["ok"], json!(true));
    assert!(cached_after_first);
    assert_eq!(second["ok"], json!(true));
    Ok(())
}

#[test]
fn test_handlers_drag_paths_clock_error_returns_unavailable() {
    // Arrange
    let arguments = drag_paths_arguments();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_drag_paths_host()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn DragPathsHost));
    platform.expect_clock().times(1).returning(|| None);

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": false,
            "error": "platform service unavailable",
            "results": [false],
            "delivered": 0,
            "total": 1,
            "ms": 0,
        })
    );
}

#[test]
fn test_handlers_drag_paths_blocked_pending_write_returns_typed_refusal() {
    // Arrange
    let arguments = drag_paths_arguments();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_drag_paths_host()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn DragPathsHost));
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    let mut state = EngineState::default();
    let id = state.input.pending().record_unverified(
        cu_core::input::pending_writes::Scope {
            pid: 42,
            launch_date: cu_core::input::pending_writes::LaunchDate::from_bits(0),
            window: None,
        },
        cu_core::input::pending_writes::Operation::Other,
    );

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": false,
            "error": format!(
                "pending editor write {id} blocks this write; observe the field with get_app_state before retrying"
            ),
            "results": [false],
            "delivered": 0,
            "total": 1,
            "ms": 0,
        })
    );
}

#[test]
fn test_handlers_drag_paths_pending_aware_host_clear_anchor_delegates() {
    // Arrange
    let state = EngineState::default();
    let host = super::PendingAwareHost {
        inner: &TEST_PLATFORM,
        state: &state,
    };

    // Act
    let cleared = host.clear_anchor(42, Some(7));

    // Assert
    assert_eq!(cleared, Ok(()));
}

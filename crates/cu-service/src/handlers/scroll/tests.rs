// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `scroll` handler at the engine edge (RE4 RT40).

use std::time::Duration;

use cu_core::clock::Clock;
use cu_core::input::scroll::ScrollHost;
use cu_core::observation::snapshot::store::SnapshotPublish;
use cu_core::observation::snapshot::{AxNode, AxSnapshot};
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
            fn scroll_host<'a>(&'a self) -> Option<&'a dyn ScrollHost>;
            fn clock<'a>(&'a self) -> Option<&'a dyn Clock>;
        }
    }
}

use mock_platform::MockPlatform;

fn scroll_arguments() -> Map<String, serde_json::Value> {
    Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("index".to_owned(), json!(5)),
    ])
}

fn bound_state(index: i64) -> EngineState {
    let mut state = EngineState::default();
    state.snapshots.publish(SnapshotPublish {
        pid: 42,
        snapshot: AxSnapshot {
            pid: 42,
            app: "com.example.app".to_owned(),
            primary_window_id: Some(7),
            nodes: vec![AxNode {
                index,
                depth: 0,
                description: "node".to_owned(),
            }],
            ..AxSnapshot::default()
        },
        captured_at: Duration::ZERO,
    });
    state
}

#[test]
fn test_handlers_scroll_bad_args_returns_the_decode_collapse() {
    // Arrange
    let arguments = Map::from_iter([("pid".to_owned(), json!("not-int"))]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "bad args"}));
}

#[test]
fn test_handlers_scroll_without_permissions_returns_unavailable() {
    // Arrange
    let arguments = scroll_arguments();
    let platform = cu_core::platform::MockProcessAndWindows::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "platform service unavailable"})
    );
}

#[test]
fn test_handlers_scroll_unknown_app_returns_no_target_app() {
    // Arrange
    let arguments = Map::from_iter([
        ("app".to_owned(), json!("Missing.app")),
        ("index".to_owned(), json!(5)),
    ]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "no target app"}));
}

#[test]
fn test_handlers_scroll_without_host_returns_unavailable() {
    // Arrange
    let arguments = scroll_arguments();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform.expect_windows().times(1).returning(|| {
        Ok(vec![PlatformWindow {
            window_id: 7,
            pid: 42,
            layer: 0,
            bounds: cu_core::platform::WindowBounds {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 50.0,
            },
            title: "Example".to_owned(),
        }])
    });
    platform.expect_scroll_host().times(1).returning(|| None);
    let mut state = bound_state(5);

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "platform service unavailable"})
    );
}

#[test]
fn test_handlers_scroll_indexed_request_returns_the_unverifiable_envelope() {
    // Arrange
    let arguments = scroll_arguments();
    let platform = TestPlatform::new();
    let mut state = bound_state(5);

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "verified": false,
            "verification_required": "screenshot",
            "effect": "unverifiable",
        })
    );
}

#[test]
fn test_handlers_scroll_missing_target_returns_the_worker_error() {
    // Arrange
    let arguments = Map::from_iter([("pid".to_owned(), json!(42))]);
    let platform = TestPlatform::new();
    let mut state = bound_state(5);

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "scroll needs {index} or {x,y}"})
    );
}

#[test]
fn test_handlers_scroll_index_only_requires_live_geometry() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("index".to_owned(), json!(5)),
    ]);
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
        .expect_windows()
        .times(1)
        .returning(|| Ok(Vec::new()));
    let mut state = bound_state(5);

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": false,
            "error": "no cached geometry is available for pid 42; call get_app_state first",
        })
    );
}

#[test]
fn test_handlers_scroll_coordinate_without_snapshot_requires_snapshot() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("x".to_owned(), json!(10.0)),
        ("y".to_owned(), json!(20.0)),
    ]);
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform.expect_windows().times(0);
    let mut state = EngineState::default();

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": false,
            "error": "no snapshot is available for pid 42; call get_app_state first",
        })
    );
}

#[test]
fn test_handlers_scroll_complete_coordinates_skip_geometry_check() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("x".to_owned(), json!(10.0)),
        ("y".to_owned(), json!(20.0)),
    ]);
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform.expect_windows().times(0);
    platform.expect_scroll_host().times(1).returning(|| None);
    let mut state = bound_state(5);

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "platform service unavailable"})
    );
}

#[test]
fn test_handlers_scroll_partial_coordinate_requires_live_geometry() {
    // Arrange
    let arguments = Map::from_iter([("pid".to_owned(), json!(42)), ("x".to_owned(), json!(10.0))]);
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_windows()
        .times(1)
        .returning(|| Ok(Vec::new()));
    let mut state = bound_state(5);

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": false,
            "error": "no cached geometry is available for pid 42; call get_app_state first",
        })
    );
}

#[test]
fn test_handlers_scroll_dispatch_returns_the_envelope() {
    // Arrange
    let arguments = scroll_arguments();
    let platform = TestPlatform::new();
    let mut state = bound_state(5);

    // Act
    let result = dispatch("scroll", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": true,
            "verified": false,
            "verification_required": "screenshot",
            "effect": "unverifiable",
        }))
    );
}

#[test]
fn test_handlers_scroll_clock_error_returns_unavailable() {
    // Arrange
    let arguments = scroll_arguments();
    let mut sequence = mockall::Sequence::new();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_clock()
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform.expect_windows().times(1).returning(|| {
        Ok(vec![PlatformWindow {
            window_id: 7,
            pid: 42,
            layer: 0,
            bounds: cu_core::platform::WindowBounds {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 50.0,
            },
            title: "Example".to_owned(),
        }])
    });
    platform
        .expect_scroll_host()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn ScrollHost));
    platform
        .expect_clock()
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|| None);
    let mut state = bound_state(5);

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "platform service unavailable"})
    );
}

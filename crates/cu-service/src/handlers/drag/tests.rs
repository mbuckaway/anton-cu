// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `drag` handler at the engine edge (RE4 RT44).

use std::time::Duration;

use cu_core::input::drag::{DragHost, MESSAGE_SYNTHETIC};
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
            fn drag_host<'a>(&'a self) -> Option<&'a dyn DragHost>;
        }
    }
}

use mock_platform::MockPlatform;

fn drag_arguments() -> Map<String, serde_json::Value> {
    Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("from_x".to_owned(), json!(80.0)),
        ("from_y".to_owned(), json!(10.0)),
        ("to_x".to_owned(), json!(81.0)),
        ("to_y".to_owned(), json!(11.0)),
    ])
}

fn synthetic_envelope() -> serde_json::Value {
    json!({
        "ok": true,
        "verified": false,
        "verification_required": "screenshot",
        "used_backend": "background_targeted",
        "message": MESSAGE_SYNTHETIC,
    })
}

#[test]
fn test_handlers_drag_bad_args_returns_the_decode_collapse() {
    // Arrange
    let arguments = Map::new();
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "bad args"}));
}

#[test]
fn test_handlers_drag_without_permissions_returns_unavailable() {
    // Arrange
    let arguments = drag_arguments();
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
fn test_handlers_drag_unknown_app_returns_no_target_app() {
    // Arrange
    let arguments = Map::from_iter([
        ("app".to_owned(), json!("Missing.app")),
        ("from_x".to_owned(), json!(80.0)),
        ("from_y".to_owned(), json!(10.0)),
        ("to_x".to_owned(), json!(81.0)),
        ("to_y".to_owned(), json!(11.0)),
    ]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "no target app"}));
}

#[test]
fn test_handlers_drag_without_host_returns_unavailable() {
    // Arrange
    let arguments = drag_arguments();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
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
    platform.expect_drag_host().times(1).returning(|| None);

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "platform service unavailable"})
    );
}

#[test]
fn test_handlers_drag_returns_the_title_bar_moved_envelope() {
    // Arrange
    let arguments = drag_arguments();
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "verified": true,
            "message": cu_core::input::drag::MESSAGE_TITLE_BAR_MOVED,
        })
    );
}

#[test]
fn test_handlers_drag_explicit_window_without_snapshot_is_accepted() {
    // Arrange
    let mut arguments = drag_arguments();
    arguments.insert("window_id".to_owned(), json!(7));
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "verified": true,
            "message": cu_core::input::drag::MESSAGE_TITLE_BAR_MOVED,
        })
    );
}

#[test]
fn test_handlers_drag_corner_start_returns_the_synthetic_envelope() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("from_x".to_owned(), json!(10.0)),
        ("from_y".to_owned(), json!(10.0)),
        ("to_x".to_owned(), json!(11.0)),
        ("to_y".to_owned(), json!(11.0)),
    ]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, synthetic_envelope());
}

#[test]
fn test_handlers_drag_dispatch_returns_the_envelope() {
    // Arrange
    let arguments = drag_arguments();
    let platform = TestPlatform::new();
    let mut state = EngineState::default();

    // Act
    let result = dispatch("drag", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": true,
            "verified": true,
            "message": cu_core::input::drag::MESSAGE_TITLE_BAR_MOVED,
        }))
    );
}

#[test]
fn test_handlers_drag_clock_error_returns_unavailable() {
    // Arrange
    let arguments = drag_arguments();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_drag_host()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn DragHost));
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

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "platform service unavailable"})
    );
}

#[test]
fn test_handlers_drag_out_of_range_steps_returns_the_range_error() {
    // Arrange
    let mut arguments = drag_arguments();
    arguments.insert("steps".to_owned(), json!(501));
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "steps must be in 1...500"})
    );
}

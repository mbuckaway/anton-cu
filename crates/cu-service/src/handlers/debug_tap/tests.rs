// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `debug_tap` handler at the engine edge (RE10 RT97).

use std::time::Duration;

use cu_core::input::debug_tap::{DebugTapError, DebugTapHost, MockDebugTapHost};
use cu_core::platform::{
    AppEntry, AppId, AppLabel, PlatformError, PlatformWindow, ProcessAndWindows, SupplementalWindow,
};
use cu_core::test_platform::TestPlatform;
use cu_core::tools::debug_tap::{MOUSE_ONLY_ENV, debug_tap_mask};
use serde_json::{Map, json};

use super::{ERROR_PID_OR_APP_REQUIRED, handle};
use crate::handlers::HandlerPlatform;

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
            fn debug_tap_host<'a>(&'a self) -> Option<&'a dyn DebugTapHost>;
            fn env_value(&self, key: &str) -> Option<String>;
        }
    }
}

use mock_platform::MockPlatform;

fn pid_arguments() -> Map<String, serde_json::Value> {
    Map::from_iter([("pid".to_owned(), json!(42))])
}

fn host_platform(host: &'static MockDebugTapHost) -> MockPlatform {
    let mut platform = MockPlatform::new();
    platform
        .expect_debug_tap_host()
        .times(1)
        .returning(move || Some(host as &dyn DebugTapHost));
    platform
}

#[test]
fn test_handlers_debug_tap_bad_args_returns_the_decode_collapse() {
    // Arrange
    let arguments = Map::from_iter([("pid".to_owned(), json!("not-a-number"))]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments);

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "bad args"}));
}

#[test]
fn test_handlers_debug_tap_no_pid_or_app_returns_pid_or_app_required() {
    // Arrange
    let arguments = Map::new();
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments);

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": ERROR_PID_OR_APP_REQUIRED})
    );
}

#[test]
fn test_handlers_debug_tap_blank_app_returns_pid_or_app_required() {
    // Arrange
    let arguments = Map::from_iter([("app".to_owned(), json!("   "))]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments);

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": ERROR_PID_OR_APP_REQUIRED})
    );
}

#[test]
fn test_handlers_debug_tap_unresolved_app_returns_pid_or_app_required() {
    // Arrange
    let arguments = Map::from_iter([("app".to_owned(), json!("Missing"))]);
    let mut platform = MockPlatform::new();
    platform
        .expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    platform
        .expect_launch_app()
        .with(
            mockall::predicate::eq("Missing"),
            mockall::predicate::eq(Duration::from_secs(2)),
        )
        .times(1)
        .returning(|_, _| Ok(None));

    // Act
    let value = handle(&platform, &arguments);

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": ERROR_PID_OR_APP_REQUIRED})
    );
}

#[test]
fn test_handlers_debug_tap_platform_list_error_returns_the_platform_error() {
    // Arrange
    let arguments = Map::from_iter([("app".to_owned(), json!("Missing"))]);
    let mut platform = MockPlatform::new();
    platform
        .expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Err(PlatformError::Denied));

    // Act
    let value = handle(&platform, &arguments);

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "permission denied"}));
}

#[test]
fn test_handlers_debug_tap_running_app_resolves_its_pid() {
    // Arrange
    let arguments = Map::from_iter([("app".to_owned(), json!(" com.example.ada "))]);
    let mut host = MockDebugTapHost::new();
    host.expect_tap_for_pid()
        .with(
            mockall::predicate::eq(42),
            mockall::predicate::eq(debug_tap_mask(false)),
            mockall::predicate::eq(30.0),
        )
        .times(1)
        .return_const(Ok(()));
    let host: &'static MockDebugTapHost = Box::leak(Box::new(host));
    let mut platform = host_platform(host);
    platform
        .expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Ada", "com.example.ada", 42)]));
    platform
        .expect_env_value()
        .with(mockall::predicate::eq(MOUSE_ONLY_ENV))
        .times(1)
        .return_const(None);

    // Act
    let value = handle(&platform, &arguments);

    // Assert
    assert_eq!(value, json!({"ok": true}));
}

#[test]
fn test_handlers_debug_tap_launches_a_missing_app_and_uses_its_pid() {
    // Arrange
    let arguments = Map::from_iter([("app".to_owned(), json!("Missing"))]);
    let mut host = MockDebugTapHost::new();
    host.expect_tap_for_pid()
        .with(
            mockall::predicate::eq(77),
            mockall::predicate::eq(debug_tap_mask(false)),
            mockall::predicate::eq(30.0),
        )
        .times(1)
        .return_const(Ok(()));
    let host: &'static MockDebugTapHost = Box::leak(Box::new(host));
    let mut platform = host_platform(host);
    platform
        .expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    platform
        .expect_launch_app()
        .with(
            mockall::predicate::eq("Missing"),
            mockall::predicate::eq(Duration::from_secs(2)),
        )
        .times(1)
        .returning(|_, _| Ok(Some(77)));
    platform
        .expect_env_value()
        .with(mockall::predicate::eq(MOUSE_ONLY_ENV))
        .times(1)
        .return_const(None);

    // Act
    let value = handle(&platform, &arguments);

    // Assert
    assert_eq!(value, json!({"ok": true}));
}

#[test]
fn test_handlers_debug_tap_explicit_pid_success_returns_ok() {
    // Arrange
    let arguments = pid_arguments();
    let mut host = MockDebugTapHost::new();
    host.expect_tap_for_pid()
        .with(
            mockall::predicate::eq(42),
            mockall::predicate::eq(debug_tap_mask(false)),
            mockall::predicate::eq(30.0),
        )
        .times(1)
        .return_const(Ok(()));
    let host: &'static MockDebugTapHost = Box::leak(Box::new(host));
    let mut platform = host_platform(host);
    platform
        .expect_env_value()
        .with(mockall::predicate::eq(MOUSE_ONLY_ENV))
        .times(1)
        .return_const(None);

    // Act
    let value = handle(&platform, &arguments);

    // Assert
    assert_eq!(value, json!({"ok": true}));
}

#[test]
fn test_handlers_debug_tap_mouse_only_env_selects_the_mouse_mask() {
    // Arrange
    let arguments = pid_arguments();
    let mut host = MockDebugTapHost::new();
    host.expect_tap_for_pid()
        .with(
            mockall::predicate::eq(42),
            mockall::predicate::eq(debug_tap_mask(true)),
            mockall::predicate::eq(30.0),
        )
        .times(1)
        .return_const(Ok(()));
    let host: &'static MockDebugTapHost = Box::leak(Box::new(host));
    let mut platform = host_platform(host);
    platform
        .expect_env_value()
        .with(mockall::predicate::eq(MOUSE_ONLY_ENV))
        .times(1)
        .return_const(Some("1".to_owned()));

    // Act
    let value = handle(&platform, &arguments);

    // Assert
    assert_eq!(value, json!({"ok": true}));
}

#[test]
fn test_handlers_debug_tap_non_one_mouse_only_env_uses_the_full_mask() {
    // Arrange
    let arguments = pid_arguments();
    let mut host = MockDebugTapHost::new();
    host.expect_tap_for_pid()
        .with(
            mockall::predicate::eq(42),
            mockall::predicate::eq(debug_tap_mask(false)),
            mockall::predicate::eq(30.0),
        )
        .times(1)
        .return_const(Ok(()));
    let host: &'static MockDebugTapHost = Box::leak(Box::new(host));
    let mut platform = host_platform(host);
    platform
        .expect_env_value()
        .with(mockall::predicate::eq(MOUSE_ONLY_ENV))
        .times(1)
        .return_const(Some("0".to_owned()));

    // Act
    let value = handle(&platform, &arguments);

    // Assert
    assert_eq!(value, json!({"ok": true}));
}

#[test]
fn test_handlers_debug_tap_forwards_the_requested_seconds() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("seconds".to_owned(), json!(12.5)),
    ]);
    let mut host = MockDebugTapHost::new();
    host.expect_tap_for_pid()
        .with(
            mockall::predicate::eq(42),
            mockall::predicate::eq(debug_tap_mask(false)),
            mockall::predicate::eq(12.5),
        )
        .times(1)
        .return_const(Ok(()));
    let host: &'static MockDebugTapHost = Box::leak(Box::new(host));
    let mut platform = host_platform(host);
    platform
        .expect_env_value()
        .with(mockall::predicate::eq(MOUSE_ONLY_ENV))
        .times(1)
        .return_const(None);

    // Act
    let value = handle(&platform, &arguments);

    // Assert
    assert_eq!(value, json!({"ok": true}));
}

#[test]
fn test_handlers_debug_tap_without_host_returns_unavailable() {
    // Arrange
    let arguments = pid_arguments();
    let mut platform = MockPlatform::new();
    platform.expect_debug_tap_host().times(1).returning(|| None);
    platform
        .expect_env_value()
        .with(mockall::predicate::eq(MOUSE_ONLY_ENV))
        .times(1)
        .return_const(None);

    // Act
    let value = handle(&platform, &arguments);

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "platform service unavailable"})
    );
}

#[test]
fn test_handlers_debug_tap_host_failure_returns_the_exact_message() {
    // Arrange
    let arguments = pid_arguments();
    let mut host = MockDebugTapHost::new();
    host.expect_tap_for_pid()
        .with(
            mockall::predicate::eq(42),
            mockall::predicate::eq(debug_tap_mask(false)),
            mockall::predicate::eq(30.0),
        )
        .times(1)
        .return_const(Err(DebugTapError::TapCreateFailed { pid: 42 }));
    let host: &'static MockDebugTapHost = Box::leak(Box::new(host));
    let mut platform = host_platform(host);
    platform
        .expect_env_value()
        .with(mockall::predicate::eq(MOUSE_ONLY_ENV))
        .times(1)
        .return_const(None);

    // Act
    let value = handle(&platform, &arguments);

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "tapCreateForPid failed for pid 42"})
    );
}

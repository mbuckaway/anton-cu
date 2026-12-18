// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `type_text` handler at the engine edge (RE4 RT38).

use std::time::Duration;

use cu_core::input::type_text::{
    MESSAGE_DELIVERED_VERIFIED, MESSAGE_POSTCONDITION_UNVERIFIED, SUFFIX_SUBMIT_SKIPPED_REOBSERVE,
    TypeTextHost,
};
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
            fn type_text_host<'a>(&'a self) -> Option<&'a dyn TypeTextHost>;
        }
    }
}

use mock_platform::MockPlatform;

fn indexed_arguments() -> Map<String, serde_json::Value> {
    Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("text".to_owned(), json!("hello")),
        ("index".to_owned(), json!(1)),
    ])
}

#[test]
fn test_handlers_type_text_bad_args_returns_the_decode_collapse() {
    // Arrange
    let arguments = Map::new();
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "bad args"}));
}

#[test]
fn test_handlers_type_text_without_permissions_returns_unavailable() {
    // Arrange
    let arguments = indexed_arguments();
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
fn test_handlers_type_text_unknown_app_returns_no_target_app() {
    // Arrange
    let arguments = Map::from_iter([
        ("app".to_owned(), json!("Missing.app")),
        ("text".to_owned(), json!("hello")),
    ]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "no target app"}));
}

#[test]
fn test_handlers_type_text_without_host_returns_unavailable() {
    // Arrange
    let arguments = indexed_arguments();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform.expect_type_text_host().times(1).returning(|| None);

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "platform service unavailable"})
    );
}

#[test]
fn test_handlers_type_text_indexed_verifies_on_platform_fake() {
    // Arrange
    let arguments = indexed_arguments();
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "verified": true,
            "verification_required": "screenshot",
            "foreground_changed": false,
            "effect": "foreground_targeted",
            "message": MESSAGE_DELIVERED_VERIFIED,
            "used_backend": "ax_insert",
        })
    );
}

#[test]
fn test_handlers_type_text_coordinate_input_skips_submit_on_platform_fake() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("text".to_owned(), json!("hello")),
        ("x".to_owned(), json!(10.0)),
        ("y".to_owned(), json!(20.0)),
        ("submit".to_owned(), json!(true)),
    ]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "verified": false,
            "verification_required": "screenshot",
            "foreground_changed": false,
            "effect": "unverifiable",
            "message": format!("{MESSAGE_POSTCONDITION_UNVERIFIED}{SUFFIX_SUBMIT_SKIPPED_REOBSERVE}"),
            "used_backend": "ax_insert",
        })
    );
}

#[test]
fn test_handlers_type_text_dispatch_returns_the_envelope() {
    // Arrange
    let arguments = indexed_arguments();
    let platform = TestPlatform::new();
    let mut state = EngineState::default();

    // Act
    let result = dispatch("type_text", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": true,
            "verified": true,
            "verification_required": "screenshot",
            "foreground_changed": false,
            "effect": "foreground_targeted",
            "message": MESSAGE_DELIVERED_VERIFIED,
            "used_backend": "ax_insert",
        }))
    );
}

#[test]
fn test_handlers_type_text_missing_snapshot_id_preflight_refuses() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("text".to_owned(), json!("hello")),
        ("snapshot_id".to_owned(), json!("missing")),
    ]);
    let platform = TestPlatform::new();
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
fn test_handlers_type_text_blocked_pending_write_refuses_typed() {
    // Arrange
    let arguments = indexed_arguments();
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    state.input.pending().record_unverified(
        cu_core::input::pending_writes::Scope {
            pid: 42,
            launch_date: cu_core::input::pending_writes::LaunchDate::from_bits(0),
            window: None,
        },
        cu_core::input::pending_writes::Operation::Edit {
            text: "hello".to_owned(),
            clear: false,
            format: "text".to_owned(),
        },
    );

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(value["ok"], json!(false));
    assert!(
        value["error"]
            .as_str()
            .is_some_and(|error| error.contains("pending editor write"))
    );
}

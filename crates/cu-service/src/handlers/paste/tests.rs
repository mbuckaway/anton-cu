// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `paste` handler at the engine edge (RE4 RT43).

use std::time::Duration;

use cu_core::input::paste::PasteHost;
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
            fn paste_host<'a>(&'a self) -> Option<&'a dyn PasteHost>;
        }
    }
}

use mock_platform::MockPlatform;

fn paste_arguments() -> Map<String, serde_json::Value> {
    Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("text".to_owned(), json!("hello")),
    ])
}

fn pasted_envelope() -> serde_json::Value {
    json!({
        "ok": true,
        "verified": true,
        "verification_required": "screenshot",
        "effect": "unverifiable",
        "message": "pasted text hello",
    })
}

#[test]
fn test_handlers_paste_bad_args_returns_the_decode_collapse() {
    // Arrange
    let arguments = Map::new();
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "bad args"}));
}

#[test]
fn test_handlers_paste_without_permissions_returns_unavailable() {
    // Arrange
    let arguments = paste_arguments();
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
fn test_handlers_paste_unknown_app_returns_no_target_app() {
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
fn test_handlers_paste_without_host_returns_unavailable() {
    // Arrange
    let arguments = paste_arguments();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform.expect_paste_host().times(1).returning(|| None);

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "platform service unavailable"})
    );
}

#[test]
fn test_handlers_paste_unsupported_format_returns_exact_error() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("text".to_owned(), json!("hello")),
        ("format".to_owned(), json!("RTF")),
    ]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": false,
            "error": "paste format rtf is unsupported; use text, md, or html",
        })
    );
}

#[test]
fn test_handlers_paste_uppercase_format_is_normalized_to_lowercase() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("text".to_owned(), json!("hello")),
        ("format".to_owned(), json!("MD")),
    ]);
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
            "effect": "unverifiable",
            "message": "pasted md hello",
        })
    );
}

#[test]
fn test_handlers_paste_lowercase_format_is_passed_through() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("text".to_owned(), json!("hello")),
        ("format".to_owned(), json!("md")),
    ]);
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
            "effect": "unverifiable",
            "message": "pasted md hello",
        })
    );
}

#[test]
fn test_handlers_paste_empty_format_takes_text_default() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("text".to_owned(), json!("hello")),
        ("format".to_owned(), json!("")),
    ]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, pasted_envelope());
}

#[test]
fn test_handlers_paste_request_returns_the_prepared_envelope() {
    // Arrange
    let arguments = paste_arguments();
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, pasted_envelope());
}

#[test]
fn test_handlers_paste_explicit_window_without_snapshot_is_accepted() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("window_id".to_owned(), json!(7)),
        ("text".to_owned(), json!("hello")),
    ]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, pasted_envelope());
}

#[test]
fn test_handlers_paste_dispatch_returns_the_envelope() {
    // Arrange
    let arguments = paste_arguments();
    let platform = TestPlatform::new();
    let mut state = EngineState::default();

    // Act
    let result = dispatch("paste", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(result, Some(pasted_envelope()));
}

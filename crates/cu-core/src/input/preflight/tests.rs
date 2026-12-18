// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for input decode collapse, the AX permission gate and the
//! explicit-action window preflight.

use std::time::Duration;

use mockall::predicate::eq;
use serde::Deserialize;
use serde_json::{Map, json};

use crate::error::{ObservedErrorCode, PermissionRecovery, ToolFailure};
use crate::platform::{
    AppEntry, MockPermissions, MockProcessAndWindows, PermissionStatus, PlatformError,
};

use super::{
    GateContext, MockActionWindowState, PreflightRequest, decode_args, gate_ax, preflight,
    prepare_explicit_action_window,
};

#[derive(Debug, Deserialize, PartialEq)]
struct InputArgs {
    index: i64,
    text: Option<String>,
}

fn status(accessibility: bool, screen_recording: bool) -> PermissionStatus {
    PermissionStatus {
        accessibility,
        screen_recording,
    }
}

fn request<'a>(
    app: Option<&'a str>,
    window_id: Option<u32>,
    screenshot_id: Option<&'a str>,
    needs_snapshot: bool,
    needs_geometry: bool,
) -> PreflightRequest<'a> {
    PreflightRequest {
        pid: None,
        app,
        window_id,
        screenshot_id,
        needs_snapshot,
        needs_geometry,
    }
}

fn request_for_pid(
    pid: i32,
    window_id: Option<u32>,
    screenshot_id: Option<&str>,
    needs_snapshot: bool,
    needs_geometry: bool,
) -> PreflightRequest<'_> {
    PreflightRequest {
        pid: Some(pid),
        app: None,
        window_id,
        screenshot_id,
        needs_snapshot,
        needs_geometry,
    }
}

mod r#in {
    use super::*;

    #[test]
    fn in02_decode_and_gate() -> Result<(), Box<dyn std::error::Error>> {
        // Arrange
        let malformed = Map::new();
        let mut apps = MockProcessAndWindows::new();
        apps.expect_list_apps()
            .with(eq(true))
            .times(1)
            .returning(|_| Ok(vec![AppEntry::new("Notes", "com.apple.Notes", 42)]));
        apps.expect_launch_app()
            .with(eq("Notes"), eq(Duration::from_secs(2)))
            .times(0)
            .returning(|_, _| Ok(None));
        let mut allowed = MockPermissions::new();
        allowed
            .expect_status()
            .times(1)
            .returning(|| status(true, false));
        let gate_ok = GateContext {
            apps: &apps,
            permissions: &allowed,
        };
        let full_request = request(Some("Notes"), Some(7), Some("shot-1"), true, false);
        let mut state = MockActionWindowState::new();
        state
            .expect_window_exists()
            .with(eq(42), eq(7))
            .times(1)
            .return_const(Ok(true));
        state
            .expect_screenshot_current()
            .with(eq(42), eq(Some(7)), eq("shot-1"))
            .times(1)
            .return_const(Ok(true));
        state
            .expect_snapshot_available()
            .with(eq(42), eq(Some(7)))
            .times(1)
            .return_const(Ok(true));
        state
            .expect_geometry_available()
            .with(eq(42), eq(Some(7)))
            .times(0)
            .return_const(Ok(true));
        let mut denied = MockPermissions::new();
        denied
            .expect_status()
            .times(1)
            .returning(|| status(false, true));
        let gate_denied = GateContext {
            apps: &apps,
            permissions: &denied,
        };

        // Act
        let decode_result = decode_args::<InputArgs>(&malformed);
        let bad_args_value = serde_json::to_value(ToolFailure::BadArgs.into_result())?;
        let preflight_result = preflight(&full_request, &gate_ok, &state);
        let denied_result = gate_ax(Some(42), None, &gate_denied);
        let permission_value = serde_json::to_value(
            ToolFailure::Permission(PermissionRecovery::accessibility()).into_result(),
        )?;
        let observed_value = serde_json::to_value(
            ToolFailure::observed(
                ObservedErrorCode::StaleWindow,
                "window_id 7 is no longer available",
            )
            .into_result(),
        )?;

        // Assert
        assert_eq!(decode_result, Err(ToolFailure::BadArgs));
        assert_eq!(bad_args_value, json!({"ok": false, "error": "bad args"}));
        assert_eq!(preflight_result, Ok(42));
        assert_eq!(
            denied_result,
            Err(ToolFailure::Permission(PermissionRecovery::accessibility()))
        );
        assert_eq!(
            permission_value,
            json!({
                "ok": false,
                "error": "permission denied",
                "recovery": {
                    "permission": "accessibility",
                    "entrypoint": "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
                    "retry_after": "1",
                },
            })
        );
        assert_eq!(
            observed_value,
            json!({
                "ok": false,
                "error": "window_id 7 is no longer available",
                "error_code": "stale_window",
            })
        );
        assert_eq!(
            ObservedErrorCode::NativeSheetGuard.as_str(),
            "native_sheet_guard"
        );
        assert_eq!(ObservedErrorCode::AxWindowMove.as_str(), "ax_window_move");
        assert_eq!(ObservedErrorCode::Unverifiable.as_str(), "unverifiable");
        Ok(())
    }
}

#[test]
fn test_preflight_decode_args_accepts_valid_input() {
    // Arrange
    let mut arguments = Map::new();
    arguments.insert("index".to_owned(), json!(7));
    arguments.insert("text".to_owned(), json!("hello"));

    // Act
    let result = decode_args::<InputArgs>(&arguments);

    // Assert
    assert_eq!(
        result,
        Ok(InputArgs {
            index: 7,
            text: Some("hello".to_owned()),
        })
    );
}

#[test]
fn test_preflight_decode_args_missing_required_field_returns_bad_args() {
    // Arrange
    let arguments = Map::new();

    // Act
    let result = decode_args::<crate::tools::press_key::Args>(&arguments);

    // Assert
    assert_eq!(result, Err(ToolFailure::BadArgs));
}

#[test]
fn test_preflight_decode_args_wrong_type_returns_bad_args() {
    // Arrange
    let mut arguments = Map::new();
    arguments.insert("index".to_owned(), json!("seven"));

    // Act
    let result = decode_args::<InputArgs>(&arguments);

    // Assert
    assert_eq!(result, Err(ToolFailure::BadArgs));
}

#[test]
fn test_preflight_decode_args_null_optional_wrong_type_returns_bad_args() {
    // Arrange
    let mut arguments = Map::new();
    arguments.insert("index".to_owned(), json!(0));
    arguments.insert("text".to_owned(), json!(5));

    // Act
    let result = decode_args::<InputArgs>(&arguments);

    // Assert
    assert_eq!(result, Err(ToolFailure::BadArgs));
}

#[test]
fn test_preflight_gate_ax_explicit_pid_skips_app_lookup_and_returns_pid() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(eq(true))
        .times(0)
        .returning(|_| Ok(Vec::new()));
    apps.expect_frontmost_pid().times(0).returning(|| Some(7));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, true));
    let context = GateContext {
        apps: &apps,
        permissions: &permissions,
    };

    // Act
    let result = gate_ax(Some(42), Some("ignored"), &context);

    // Assert
    assert_eq!(result, Ok(42));
}

#[test]
fn test_preflight_gate_ax_missing_selectors_uses_frontmost_pid() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_frontmost_pid().times(1).return_const(Some(9));
    apps.expect_list_apps()
        .with(eq(true))
        .times(0)
        .returning(|_| Ok(Vec::new()));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, true));
    let context = GateContext {
        apps: &apps,
        permissions: &permissions,
    };

    // Act
    let result = gate_ax(None, None, &context);

    // Assert
    assert_eq!(result, Ok(9));
}

#[test]
fn test_preflight_gate_ax_unresolved_app_returns_no_target_app() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    apps.expect_launch_app()
        .with(eq("Ghost"), eq(Duration::from_secs(2)))
        .times(0)
        .returning(|_, _| Ok(None));
    let mut permissions = MockPermissions::new();
    permissions.expect_status().times(0);
    let context = GateContext {
        apps: &apps,
        permissions: &permissions,
    };

    // Act
    let result = gate_ax(None, Some("Ghost"), &context);

    // Assert
    assert_eq!(result, Err(ToolFailure::preflight("no target app")));
}

#[test]
fn test_preflight_gate_ax_platform_error_returns_platform_message() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(eq(true))
        .times(1)
        .returning(|_| Err(PlatformError::Unavailable));
    let mut permissions = MockPermissions::new();
    permissions.expect_status().times(0);
    let context = GateContext {
        apps: &apps,
        permissions: &permissions,
    };

    // Act
    let result = gate_ax(None, Some("Notes"), &context);

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::preflight("platform service unavailable"))
    );
}

#[test]
fn test_preflight_gate_ax_missing_accessibility_returns_permission_recovery() {
    // Arrange
    let apps = MockProcessAndWindows::new();
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(false, true));
    let context = GateContext {
        apps: &apps,
        permissions: &permissions,
    };

    // Act
    let result = gate_ax(Some(42), None, &context);

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::Permission(PermissionRecovery::accessibility()))
    );
    assert_eq!(
        PermissionRecovery::accessibility().permission,
        "accessibility"
    );
    assert_eq!(
        PermissionRecovery::accessibility().entrypoint,
        "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
    );
    assert_eq!(PermissionRecovery::accessibility().retry_after, "1");
}

#[test]
fn test_preflight_gate_ax_screen_recording_missing_keeps_ax_success() {
    // Arrange
    let apps = MockProcessAndWindows::new();
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, false));
    let context = GateContext {
        apps: &apps,
        permissions: &permissions,
    };

    // Act
    let result = gate_ax(Some(42), None, &context);

    // Assert
    assert_eq!(result, Ok(42));
}

#[test]
fn test_preflight_prepare_missing_window_returns_failure() {
    // Arrange
    let mut state = MockActionWindowState::new();
    state
        .expect_window_exists()
        .with(eq(42), eq(7))
        .times(1)
        .return_const(Ok(false));
    state
        .expect_screenshot_current()
        .with(eq(42), eq(Some(7)), eq("shot-1"))
        .times(0)
        .return_const(Ok(true));
    state
        .expect_snapshot_available()
        .with(eq(42), eq(Some(7)))
        .times(0)
        .return_const(Ok(true));
    state
        .expect_geometry_available()
        .with(eq(42), eq(Some(7)))
        .times(0)
        .return_const(Ok(true));
    let request = request_for_pid(42, Some(7), Some("shot-1"), true, true);

    // Act
    let result = prepare_explicit_action_window(42, &request, &state);

    // Assert
    assert_eq!(
        result,
        Some(ToolFailure::preflight(
            "window_id 7 is no longer available for pid 42"
        ))
    );
}

#[test]
fn test_preflight_prepare_stale_screenshot_returns_failure() {
    // Arrange
    let mut state = MockActionWindowState::new();
    state
        .expect_window_exists()
        .with(eq(42), eq(7))
        .times(1)
        .return_const(Ok(true));
    state
        .expect_screenshot_current()
        .with(eq(42), eq(Some(7)), eq("shot-1"))
        .times(1)
        .return_const(Ok(false));
    state
        .expect_snapshot_available()
        .with(eq(42), eq(Some(7)))
        .times(0)
        .return_const(Ok(true));
    state
        .expect_geometry_available()
        .with(eq(42), eq(Some(7)))
        .times(0)
        .return_const(Ok(true));
    let request = request_for_pid(42, Some(7), Some("shot-1"), true, true);

    // Act
    let result = prepare_explicit_action_window(42, &request, &state);

    // Assert
    assert_eq!(
        result,
        Some(ToolFailure::preflight(
            "screenshot_id shot-1 is stale; call get_app_state again"
        ))
    );
}

#[test]
fn test_preflight_prepare_missing_snapshot_returns_failure_when_needed() {
    // Arrange
    let mut state = MockActionWindowState::new();
    state
        .expect_window_exists()
        .with(eq(42), eq(7))
        .times(1)
        .return_const(Ok(true));
    state
        .expect_screenshot_current()
        .with(eq(42), eq(Some(7)), eq("shot-1"))
        .times(1)
        .return_const(Ok(true));
    state
        .expect_snapshot_available()
        .with(eq(42), eq(Some(7)))
        .times(1)
        .return_const(Ok(false));
    state
        .expect_geometry_available()
        .with(eq(42), eq(Some(7)))
        .times(0)
        .return_const(Ok(true));
    let request = request_for_pid(42, Some(7), Some("shot-1"), true, true);

    // Act
    let result = prepare_explicit_action_window(42, &request, &state);

    // Assert
    assert_eq!(
        result,
        Some(ToolFailure::preflight(
            "no snapshot is available for pid 42; call get_app_state first"
        ))
    );
}

#[test]
fn test_preflight_prepare_missing_geometry_returns_failure_when_needed() {
    // Arrange
    let mut state = MockActionWindowState::new();
    state
        .expect_window_exists()
        .with(eq(42), eq(7))
        .times(1)
        .return_const(Ok(true));
    state
        .expect_screenshot_current()
        .with(eq(42), eq(Some(7)), eq("shot-1"))
        .times(1)
        .return_const(Ok(true));
    state
        .expect_snapshot_available()
        .with(eq(42), eq(Some(7)))
        .times(1)
        .return_const(Ok(true));
    state
        .expect_geometry_available()
        .with(eq(42), eq(Some(7)))
        .times(1)
        .return_const(Ok(false));
    let request = request_for_pid(42, Some(7), Some("shot-1"), true, true);

    // Act
    let result = prepare_explicit_action_window(42, &request, &state);

    // Assert
    assert_eq!(
        result,
        Some(ToolFailure::preflight(
            "no cached geometry is available for pid 42; call get_app_state first"
        ))
    );
}

#[test]
fn test_preflight_prepare_not_needed_snapshot_and_geometry_skips_checks() {
    // Arrange
    let mut state = MockActionWindowState::new();
    state
        .expect_window_exists()
        .with(eq(42), eq(7))
        .times(1)
        .return_const(Ok(true));
    state
        .expect_screenshot_current()
        .with(eq(42), eq(Some(7)), eq("shot-1"))
        .times(1)
        .return_const(Ok(true));
    state
        .expect_snapshot_available()
        .with(eq(42), eq(Some(7)))
        .times(0)
        .return_const(Ok(false));
    state
        .expect_geometry_available()
        .with(eq(42), eq(Some(7)))
        .times(0)
        .return_const(Ok(false));
    let request = request_for_pid(42, Some(7), Some("shot-1"), false, false);

    // Act
    let result = prepare_explicit_action_window(42, &request, &state);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_preflight_prepare_all_checks_pass_returns_none() {
    // Arrange
    let mut state = MockActionWindowState::new();
    state
        .expect_window_exists()
        .with(eq(42), eq(7))
        .times(1)
        .return_const(Ok(true));
    state
        .expect_screenshot_current()
        .with(eq(42), eq(Some(7)), eq("shot-1"))
        .times(1)
        .return_const(Ok(true));
    state
        .expect_snapshot_available()
        .with(eq(42), eq(Some(7)))
        .times(1)
        .return_const(Ok(true));
    state
        .expect_geometry_available()
        .with(eq(42), eq(Some(7)))
        .times(1)
        .return_const(Ok(true));
    let request = request_for_pid(42, Some(7), Some("shot-1"), true, true);

    // Act
    let result = prepare_explicit_action_window(42, &request, &state);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_preflight_prepare_without_window_or_screenshot_skips_both_checks() {
    // Arrange
    let mut state = MockActionWindowState::new();
    state
        .expect_window_exists()
        .with(eq(42), eq(0))
        .times(0)
        .return_const(Ok(false));
    state
        .expect_screenshot_current()
        .with(eq(42), eq(None::<u32>), eq("shot-1"))
        .times(0)
        .return_const(Ok(false));
    state
        .expect_snapshot_available()
        .with(eq(42), eq(None::<u32>))
        .times(1)
        .return_const(Ok(true));
    state
        .expect_geometry_available()
        .with(eq(42), eq(None::<u32>))
        .times(0)
        .return_const(Ok(false));
    let request = request_for_pid(42, None, None, true, false);

    // Act
    let result = prepare_explicit_action_window(42, &request, &state);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_preflight_returns_gate_failure_verbatim() {
    // Arrange
    let apps = MockProcessAndWindows::new();
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(false, true));
    let gate = GateContext {
        apps: &apps,
        permissions: &permissions,
    };
    let mut state = MockActionWindowState::new();
    state
        .expect_window_exists()
        .with(eq(42), eq(7))
        .times(0)
        .return_const(Ok(true));
    state
        .expect_screenshot_current()
        .with(eq(42), eq(Some(7)), eq("shot-1"))
        .times(0)
        .return_const(Ok(true));
    state
        .expect_snapshot_available()
        .with(eq(42), eq(Some(7)))
        .times(0)
        .return_const(Ok(true));
    state
        .expect_geometry_available()
        .with(eq(42), eq(Some(7)))
        .times(0)
        .return_const(Ok(true));
    let request = request_for_pid(42, Some(7), Some("shot-1"), true, true);

    // Act
    let result = preflight(&request, &gate, &state);

    // Assert
    assert_eq!(
        result,
        Err(ToolFailure::Permission(PermissionRecovery::accessibility()))
    );
}

#[test]
fn test_preflight_returns_prepare_failure_verbatim() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(eq(true))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Notes", "com.apple.Notes", 42)]));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, true));
    let gate = GateContext {
        apps: &apps,
        permissions: &permissions,
    };
    let mut state = MockActionWindowState::new();
    state
        .expect_window_exists()
        .with(eq(42), eq(9))
        .times(1)
        .return_const(Ok(false));
    state
        .expect_screenshot_current()
        .with(eq(42), eq(Some(9)), eq("shot-1"))
        .times(0)
        .return_const(Ok(true));
    state
        .expect_snapshot_available()
        .with(eq(42), eq(Some(9)))
        .times(0)
        .return_const(Ok(true));
    state
        .expect_geometry_available()
        .with(eq(42), eq(Some(9)))
        .times(0)
        .return_const(Ok(true));
    let request = request(Some("Notes"), Some(9), Some("shot-1"), true, true);
    let expected = ToolFailure::preflight("window_id 9 is no longer available for pid 42");

    // Act
    let result = preflight(&request, &gate, &state);

    // Assert
    assert_eq!(result, Err(expected.clone()));
    assert_eq!(
        result.map_err(ToolFailure::into_result),
        Err(expected.into_result())
    );
}

#[test]
fn test_preflight_success_returns_resolved_pid() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(eq(true))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Notes", "com.apple.Notes", 42)]));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true, true));
    let gate = GateContext {
        apps: &apps,
        permissions: &permissions,
    };
    let mut state = MockActionWindowState::new();
    state
        .expect_window_exists()
        .with(eq(42), eq(7))
        .times(1)
        .return_const(Ok(true));
    state
        .expect_screenshot_current()
        .with(eq(42), eq(Some(7)), eq("shot-1"))
        .times(1)
        .return_const(Ok(true));
    state
        .expect_snapshot_available()
        .with(eq(42), eq(Some(7)))
        .times(1)
        .return_const(Ok(true));
    state
        .expect_geometry_available()
        .with(eq(42), eq(Some(7)))
        .times(1)
        .return_const(Ok(true));
    let request = request(Some("Notes"), Some(7), Some("shot-1"), true, true);

    // Act
    let result = preflight(&request, &gate, &state);

    // Assert
    assert_eq!(result, Ok(42));
}

#[test]
fn test_preflight_prepare_window_lookup_error_is_returned_verbatim() {
    // Arrange
    let mut state = MockActionWindowState::new();
    state
        .expect_window_exists()
        .with(eq(42), eq(7))
        .times(1)
        .return_const(Err(ToolFailure::preflight("window list unavailable")));
    let request = request_for_pid(42, Some(7), None, false, false);

    // Act
    let result = prepare_explicit_action_window(42, &request, &state);

    // Assert
    assert_eq!(
        result,
        Some(ToolFailure::preflight("window list unavailable"))
    );
}

#[test]
fn test_preflight_prepare_screenshot_lookup_error_is_returned_verbatim() {
    // Arrange
    let mut state = MockActionWindowState::new();
    state
        .expect_screenshot_current()
        .with(eq(42), eq(None::<u32>), eq("shot-1"))
        .times(1)
        .return_const(Err(ToolFailure::preflight("anchor unavailable")));
    let request = request_for_pid(42, None, Some("shot-1"), false, false);

    // Act
    let result = prepare_explicit_action_window(42, &request, &state);

    // Assert
    assert_eq!(result, Some(ToolFailure::preflight("anchor unavailable")));
}

#[test]
fn test_preflight_prepare_snapshot_lookup_error_is_returned_verbatim() {
    // Arrange
    let mut state = MockActionWindowState::new();
    state
        .expect_snapshot_available()
        .with(eq(42), eq(None::<u32>))
        .times(1)
        .return_const(Err(ToolFailure::preflight("snapshot store unavailable")));
    let request = request_for_pid(42, None, None, true, false);

    // Act
    let result = prepare_explicit_action_window(42, &request, &state);

    // Assert
    assert_eq!(
        result,
        Some(ToolFailure::preflight("snapshot store unavailable"))
    );
}

#[test]
fn test_preflight_prepare_geometry_lookup_error_is_returned_verbatim() {
    // Arrange
    let mut state = MockActionWindowState::new();
    state
        .expect_geometry_available()
        .with(eq(42), eq(None::<u32>))
        .times(1)
        .return_const(Err(ToolFailure::preflight("geometry unavailable")));
    let request = request_for_pid(42, None, None, false, true);

    // Act
    let result = prepare_explicit_action_window(42, &request, &state);

    // Assert
    assert_eq!(result, Some(ToolFailure::preflight("geometry unavailable")));
}

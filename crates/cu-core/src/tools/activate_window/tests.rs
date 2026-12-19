// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for `activate_window` target resolution, permissions and binding.

use std::collections::VecDeque;
use std::time::Duration;

use serde_json::{Map, json};

use crate::platform::{
    AppEntry, MockPermissions, MockProcessAndWindows, PermissionStatus, PlatformError,
    PlatformWindow, WindowBounds,
};
use crate::result::PermissionRecovery;

use super::{
    Args, ArgsError, ERROR_BAD_ARGS, ERROR_CODE_STALE_WINDOW, ERROR_NO_TARGET_APP,
    Result as ActivateResult, RunContext, USED_BACKEND_FOREGROUND_TARGETED, WindowBindings,
    from_arguments, run,
};

fn window(window_id: u32, pid: i32, title: &str) -> PlatformWindow {
    PlatformWindow {
        window_id,
        pid,
        layer: 0,
        bounds: WindowBounds {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 80.0,
        },
        title: title.to_owned(),
    }
}

fn front_pids(values: Vec<Option<i32>>) -> impl FnMut() -> Option<i32> {
    let mut values = values.into_iter();
    move || values.next().flatten()
}

fn window_rounds(
    rounds: Vec<Vec<PlatformWindow>>,
) -> impl FnMut() -> Result<Vec<PlatformWindow>, PlatformError> {
    let mut rounds: VecDeque<Vec<PlatformWindow>> = rounds.into();
    move || rounds.pop_front().ok_or(PlatformError::Unavailable)
}

fn status(accessibility: bool) -> PermissionStatus {
    PermissionStatus {
        accessibility,
        screen_recording: true,
    }
}

#[test]
fn test_activate_window_from_arguments_rejects_bad_types_with_bad_args() {
    // Arrange
    let arguments = Map::from_iter([("window_id".to_owned(), json!("7"))]);

    // Act
    let result = from_arguments(&arguments);

    // Assert
    assert_eq!(result, Err(ArgsError::BadArgs));
    assert_eq!(
        result.map_err(|error| error.to_string()),
        Err(ERROR_BAD_ARGS.to_owned())
    );
    assert_eq!(ERROR_BAD_ARGS, "bad args");
}

#[test]
fn test_activate_window_zero_window_id_returns_stale_without_platform_calls() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(0);
    let mut permissions = MockPermissions::new();
    permissions.expect_status().times(0);
    let mut bindings = WindowBindings::default();
    let args = Args {
        app: None,
        pid: None,
        window_id: Some(0),
    };
    let context = RunContext {
        apps: &apps,
        permissions: &permissions,
        bindings: &mut bindings,
    };

    // Act
    let result = run(context, &args);

    // Assert
    assert_eq!(
        result,
        ActivateResult {
            ok: false,
            message: None,
            used_backend: None,
            effect: None,
            verified: None,
            foreground_changed: None,
            error: Some(
                "window_id 0 is no longer available for this app — call list_windows again"
                    .to_owned()
            ),
            error_code: Some("stale_window".to_owned()),
            window_id: None,
            recovery: None,
        }
    );
    assert_eq!(ERROR_CODE_STALE_WINDOW, "stale_window");
}

#[test]
fn test_activate_window_missing_window_returns_stale_before_permission_gate() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(1).returning(|| Ok(Vec::new()));
    apps.expect_list_apps().times(0);
    let mut permissions = MockPermissions::new();
    permissions.expect_status().times(0);
    let mut bindings = WindowBindings::default();
    let args = Args {
        app: Some("Ada".to_owned()),
        pid: None,
        window_id: Some(7),
    };
    let context = RunContext {
        apps: &apps,
        permissions: &permissions,
        bindings: &mut bindings,
    };

    // Act
    let result = run(context, &args);

    // Assert
    assert_eq!(result.error_code.as_deref(), Some("stale_window"));
    assert_eq!(
        result.error.as_deref(),
        Some("window_id 7 is no longer available for this app — call list_windows again")
    );
}

#[test]
fn test_activate_window_pid_mismatch_returns_stale_without_launch() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, "Main")]));
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Other", "com.example.other", 99)]));
    apps.expect_launch_app().times(0);
    let mut permissions = MockPermissions::new();
    permissions.expect_status().times(0);
    let mut bindings = WindowBindings::default();
    let args = Args {
        app: Some("Other".to_owned()),
        pid: None,
        window_id: Some(7),
    };
    let context = RunContext {
        apps: &apps,
        permissions: &permissions,
        bindings: &mut bindings,
    };

    // Act
    let result = run(context, &args);

    // Assert
    assert_eq!(result.error_code.as_deref(), Some("stale_window"));
}

#[test]
fn test_activate_window_permission_denied_returns_recovery_record() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, "Main")]));
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Ada", "com.example.ada", 42)]));
    apps.expect_frontmost_pid().times(0);
    apps.expect_activate_application().times(0);
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(false));
    let mut bindings = WindowBindings::default();
    let args = Args {
        app: Some("Ada".to_owned()),
        pid: None,
        window_id: Some(7),
    };
    let context = RunContext {
        apps: &apps,
        permissions: &permissions,
        bindings: &mut bindings,
    };

    // Act
    let result = run(context, &args);

    // Assert
    assert_eq!(
        result,
        ActivateResult {
            ok: false,
            message: None,
            used_backend: None,
            effect: None,
            verified: None,
            foreground_changed: None,
            error: Some("permission denied".to_owned()),
            error_code: None,
            window_id: None,
            recovery: Some(PermissionRecovery::accessibility()),
        }
    );
}

#[test]
fn test_activate_window_window_mode_activates_binds_and_reports_foreground_change() {
    // Arrange
    let target = window(7, 42, "Main");
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, "Main")]));
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Ada", "com.example.ada", 42)]));
    apps.expect_launch_app().times(0);
    apps.expect_frontmost_pid()
        .times(2)
        .returning(front_pids(vec![Some(42), Some(99)]));
    apps.expect_activate_application()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Ok(()));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true));
    let mut bindings = WindowBindings::default();
    let args = Args {
        app: Some("Ada".to_owned()),
        pid: None,
        window_id: Some(7),
    };
    let context = RunContext {
        apps: &apps,
        permissions: &permissions,
        bindings: &mut bindings,
    };

    // Act
    let result = run(context, &args);

    // Assert
    assert_eq!(
        result,
        ActivateResult {
            ok: true,
            message: None,
            used_backend: Some(USED_BACKEND_FOREGROUND_TARGETED.to_owned()),
            effect: None,
            verified: Some(true),
            foreground_changed: Some(true),
            error: None,
            error_code: None,
            window_id: Some(7),
            recovery: None,
        }
    );
    assert_eq!(
        (bindings.keyboard(42), bindings.activation(42)),
        (Some(&target), Some(&target))
    );
}

#[test]
fn test_activate_window_pid_mode_launches_and_reports_unchanged_foreground() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(0);
    apps.expect_frontmost_pid()
        .times(2)
        .returning(front_pids(vec![Some(42), Some(42)]));
    apps.expect_activate_application()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(None))
        .times(1)
        .returning(|_, _| Ok(()));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true));
    let mut bindings = WindowBindings::default();
    let args = Args {
        app: None,
        pid: Some(42),
        window_id: None,
    };
    let context = RunContext {
        apps: &apps,
        permissions: &permissions,
        bindings: &mut bindings,
    };

    // Act
    let result = run(context, &args);

    // Assert
    assert!(result.ok);
    assert_eq!(result.foreground_changed, Some(false));
    assert_eq!(result.window_id, None);
    assert_eq!(
        (bindings.keyboard(42), bindings.activation(42)),
        (None, None)
    );
}

#[test]
fn test_activate_window_pid_mode_unresolved_app_returns_no_target_app() {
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
    let mut permissions = MockPermissions::new();
    permissions.expect_status().times(0);
    let mut bindings = WindowBindings::default();
    let args = Args {
        app: Some("Ghost".to_owned()),
        pid: None,
        window_id: None,
    };
    let context = RunContext {
        apps: &apps,
        permissions: &permissions,
        bindings: &mut bindings,
    };

    // Act
    let result = run(context, &args);

    // Assert
    assert_eq!(result, ActivateResult::failure(ERROR_NO_TARGET_APP));
}

#[test]
fn test_activate_window_activation_failure_rechecks_window_and_returns_stale() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(2)
        .returning(window_rounds(vec![vec![window(7, 42, "Main")], Vec::new()]));
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Ada", "com.example.ada", 42)]));
    apps.expect_frontmost_pid()
        .times(1)
        .returning(front_pids(vec![Some(42)]));
    apps.expect_activate_application()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Err(PlatformError::Denied));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true));
    let mut bindings = WindowBindings::default();
    let args = Args {
        app: Some("Ada".to_owned()),
        pid: None,
        window_id: Some(7),
    };
    let context = RunContext {
        apps: &apps,
        permissions: &permissions,
        bindings: &mut bindings,
    };

    // Act
    let result = run(context, &args);

    // Assert
    assert_eq!(result.error_code.as_deref(), Some("stale_window"));
}

#[test]
fn test_activate_window_activation_failure_with_window_present_returns_typed_error() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(2).returning(window_rounds(vec![
        vec![window(7, 42, "Main")],
        vec![window(7, 42, "Main")],
    ]));
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Ada", "com.example.ada", 42)]));
    apps.expect_frontmost_pid()
        .times(1)
        .returning(front_pids(vec![Some(42)]));
    apps.expect_activate_application()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Err(PlatformError::Denied));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true));
    let mut bindings = WindowBindings::default();
    let args = Args {
        app: Some("Ada".to_owned()),
        pid: None,
        window_id: Some(7),
    };
    let context = RunContext {
        apps: &apps,
        permissions: &permissions,
        bindings: &mut bindings,
    };

    // Act
    let result = run(context, &args);

    // Assert
    assert_eq!(result, ActivateResult::failure("window activation failed"));
    assert_eq!(result.error_code, None);
}

#[test]
fn test_activate_window_result_into_value_matches_wire_shape() {
    // Arrange
    let success = ActivateResult {
        ok: true,
        message: None,
        used_backend: Some(USED_BACKEND_FOREGROUND_TARGETED.to_owned()),
        effect: None,
        verified: Some(true),
        foreground_changed: Some(true),
        error: None,
        error_code: None,
        window_id: Some(7),
        recovery: None,
    };
    let denied = ActivateResult {
        ok: false,
        message: None,
        used_backend: None,
        effect: None,
        verified: None,
        foreground_changed: None,
        error: Some("permission denied".to_owned()),
        error_code: None,
        window_id: None,
        recovery: Some(PermissionRecovery::accessibility()),
    };

    // Act
    let success_value = success.into_value();
    let denied_value = denied.into_value();

    // Assert
    assert_eq!(
        success_value,
        json!({
            "ok": true,
            "used_backend": "foreground_targeted",
            "verified": true,
            "foreground_changed": true,
            "window_id": 7,
        })
    );
    assert_eq!(
        denied_value,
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
}

#[test]
fn test_activate_window_lookup_platform_error_returns_failure() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Err(PlatformError::Unavailable));
    let mut permissions = MockPermissions::new();
    permissions.expect_status().times(0);
    let mut bindings = WindowBindings::default();
    let args = Args {
        app: None,
        pid: None,
        window_id: Some(7),
    };
    let context = RunContext {
        apps: &apps,
        permissions: &permissions,
        bindings: &mut bindings,
    };

    // Act
    let result = run(context, &args);

    // Assert
    assert_eq!(
        result,
        ActivateResult::failure("platform service unavailable")
    );
}

#[test]
fn test_activate_window_pid_mode_lookup_platform_error_returns_failure() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Err(PlatformError::Unavailable));
    apps.expect_launch_app().times(0);
    let mut permissions = MockPermissions::new();
    permissions.expect_status().times(0);
    let mut bindings = WindowBindings::default();
    let args = Args {
        app: Some("Ada".to_owned()),
        pid: None,
        window_id: None,
    };
    let context = RunContext {
        apps: &apps,
        permissions: &permissions,
        bindings: &mut bindings,
    };

    // Act
    let result = run(context, &args);

    // Assert
    assert_eq!(
        result,
        ActivateResult::failure("platform service unavailable")
    );
}

#[test]
fn test_activate_window_activation_failure_windows_error_returns_failure() {
    let mut apps = MockProcessAndWindows::new();
    let mut rounds: VecDeque<Result<Vec<PlatformWindow>, PlatformError>> = vec![
        Ok(vec![window(7, 42, "Main")]),
        Err(PlatformError::Unavailable),
    ]
    .into();
    apps.expect_windows()
        .times(2)
        .returning(move || rounds.pop_front().unwrap_or(Err(PlatformError::Denied)));
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Ada", "com.example.ada", 42)]));
    apps.expect_frontmost_pid()
        .times(1)
        .returning(front_pids(vec![Some(42)]));
    apps.expect_activate_application()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Err(PlatformError::Denied));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true));
    let mut bindings = WindowBindings::default();
    let args = Args {
        app: Some("Ada".to_owned()),
        pid: None,
        window_id: Some(7),
    };
    let context = RunContext {
        apps: &apps,
        permissions: &permissions,
        bindings: &mut bindings,
    };

    let result = run(context, &args);

    assert_eq!(
        result,
        ActivateResult::failure("platform service unavailable")
    );
    assert_eq!(result.error_code, None);
}

#[test]
fn test_activate_window_result_into_value_includes_every_optional_field() {
    let result = crate::tools::activate_window::Result {
        ok: true,
        message: Some("activated".to_owned()),
        used_backend: Some("ax".to_owned()),
        effect: Some("content_mismatch".to_owned()),
        verified: Some(false),
        foreground_changed: Some(true),
        error: Some("warn".to_owned()),
        error_code: Some("code".to_owned()),
        window_id: Some(7),
        recovery: Some(crate::result::PermissionRecovery::accessibility()),
    };

    let value = result.into_value();

    assert_eq!(value["effect"], serde_json::json!("content_mismatch"));
    assert_eq!(value["verified"], serde_json::json!(false));
    assert_eq!(value["foreground_changed"], serde_json::json!(true));
    assert_eq!(value["error_code"], serde_json::json!("code"));
    assert_eq!(value["window_id"], serde_json::json!(7));
    assert_eq!(
        value["recovery"],
        serde_json::json!({
            "permission": "accessibility",
            "entrypoint": "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
            "retry_after": "1",
        })
    );
}

#[test]
fn test_activate_window_result_serde_omits_absent_effect() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let result = ActivateResult {
        ok: true,
        message: None,
        used_backend: None,
        effect: None,
        verified: None,
        foreground_changed: Some(true),
        error: None,
        error_code: None,
        window_id: None,
        recovery: None,
    };

    // Act
    let value = serde_json::to_value(&result)?;

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "foreground_changed": true,
        })
    );
    Ok(())
}

#[test]
fn test_activate_window_result_serde_emits_present_effect() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let result = ActivateResult {
        ok: true,
        message: None,
        used_backend: None,
        effect: Some("content_mismatch".to_owned()),
        verified: None,
        foreground_changed: Some(true),
        error: None,
        error_code: None,
        window_id: None,
        recovery: None,
    };

    // Act
    let value = serde_json::to_value(&result)?;

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "effect": "content_mismatch",
            "foreground_changed": true,
        })
    );
    Ok(())
}

#[test]
fn test_activate_window_result_serde_omits_absent_verified()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let result = ActivateResult::failure("failed");

    // Act
    let value = serde_json::to_value(&result)?;

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": false,
            "error": "failed",
        })
    );
    assert!(value.get("verified").is_none());
    Ok(())
}

#[test]
fn test_activate_window_result_serde_emits_present_verified()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let result = ActivateResult {
        ok: true,
        message: None,
        used_backend: Some(USED_BACKEND_FOREGROUND_TARGETED.to_owned()),
        effect: None,
        verified: Some(true),
        foreground_changed: Some(false),
        error: None,
        error_code: None,
        window_id: None,
        recovery: None,
    };

    // Act
    let value = serde_json::to_value(&result)?;

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "used_backend": "foreground_targeted",
            "verified": true,
            "foreground_changed": false,
        })
    );
    Ok(())
}

#[test]
fn test_activate_window_success_value_matches_runtime_fixture_shape() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(0);
    apps.expect_frontmost_pid()
        .times(2)
        .returning(front_pids(vec![Some(42), Some(42)]));
    apps.expect_activate_application()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(None))
        .times(1)
        .returning(|_, _| Ok(()));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true));
    let mut bindings = WindowBindings::default();
    let args = Args {
        app: None,
        pid: Some(42),
        window_id: None,
    };
    let context = RunContext {
        apps: &apps,
        permissions: &permissions,
        bindings: &mut bindings,
    };

    // Act
    let value = run(context, &args).into_value();

    // Assert
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["verified"], json!(true));
    assert_eq!(
        value["used_backend"],
        json!(USED_BACKEND_FOREGROUND_TARGETED)
    );
    assert_eq!(value["foreground_changed"], json!(false));
    assert!(value.get("effect").is_none());
    assert_eq!(
        value,
        json!({
            "ok": true,
            "used_backend": "foreground_targeted",
            "verified": true,
            "foreground_changed": false,
        })
    );
}

#[test]
fn test_activate_window_failure_paths_leave_verified_none() {
    // Arrange
    let failure = ActivateResult::failure("failed");
    let stale = ActivateResult::stale(7);
    let permission = ActivateResult::permission_failure(
        PermissionRecovery::accessibility(),
        "permission denied",
    );

    // Assert
    assert_eq!(failure.verified, None);
    assert_eq!(stale.verified, None);
    assert_eq!(permission.verified, None);
    assert_eq!(USED_BACKEND_FOREGROUND_TARGETED, "foreground_targeted");
}

#[test]
fn test_activate_window_run_context_debug_redacts_dyn_traits() {
    // Arrange
    let apps = MockProcessAndWindows::new();
    let permissions = MockPermissions::new();
    let mut bindings = WindowBindings::default();
    let context = RunContext {
        apps: &apps,
        permissions: &permissions,
        bindings: &mut bindings,
    };

    // Act
    let debug = format!("{context:?}");

    // Assert
    assert_eq!(
        debug,
        "RunContext { apps: \"<dyn ProcessAndWindows>\", permissions: \"<dyn Permissions>\", bindings: WindowBindings { windows: {} } }"
    );
}

#[test]
fn test_activate_window_activation_failure_without_window_id_returns_typed_error() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(0);
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Ada", "com.example.ada", 42)]));
    apps.expect_frontmost_pid()
        .times(1)
        .returning(front_pids(vec![Some(42)]));
    apps.expect_activate_application()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(None))
        .times(1)
        .returning(|_, _| Err(PlatformError::Denied));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| status(true));
    let mut bindings = WindowBindings::default();
    let args = Args {
        app: Some("Ada".to_owned()),
        pid: None,
        window_id: None,
    };
    let context = RunContext {
        apps: &apps,
        permissions: &permissions,
        bindings: &mut bindings,
    };

    // Act
    let result = run(context, &args);

    // Assert
    assert_eq!(result, ActivateResult::failure("window activation failed"));
}

#[test]
fn test_activate_window_window_mode_resolve_error_returns_failure() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, "Main")]));
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Err(PlatformError::Unavailable));
    apps.expect_frontmost_pid().times(0);
    apps.expect_activate_application().times(0);
    let mut permissions = MockPermissions::new();
    permissions.expect_status().times(0);
    let mut bindings = WindowBindings::default();
    let args = Args {
        app: Some("Ada".to_owned()),
        pid: None,
        window_id: Some(7),
    };
    let context = RunContext {
        apps: &apps,
        permissions: &permissions,
        bindings: &mut bindings,
    };

    // Act
    let result = run(context, &args);

    // Assert
    assert_eq!(
        result,
        ActivateResult::failure(PlatformError::Unavailable.to_string())
    );
}

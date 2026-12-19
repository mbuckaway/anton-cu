// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for `get_window` validation, lookup and stale-window errors.

use serde_json::{Map, json};

use crate::platform::{
    AppEntry, AppLabel, MockProcessAndWindows, PlatformError, PlatformWindow, WindowBounds,
};

use super::{
    Args, ERROR_CODE_STALE_WINDOW, ERROR_NO_TARGET_APP, ERROR_RESOLVE_APP_LITERAL,
    ERROR_WINDOW_ID_REQUIRED, Result as GetWindowResult, WindowEntry, WindowIdError,
    from_arguments, run, stale_window_message, validate_window_id,
};

fn window(window_id: u32, pid: i32, width: f64, height: f64, title: &str) -> PlatformWindow {
    PlatformWindow {
        window_id,
        pid,
        layer: 0,
        bounds: WindowBounds {
            x: 0.0,
            y: 0.0,
            width,
            height,
        },
        title: title.to_owned(),
    }
}

fn label(bundle_id: Option<&str>, name: Option<&str>) -> AppLabel {
    AppLabel {
        bundle_id: bundle_id.map(str::to_owned),
        name: name.map(str::to_owned),
    }
}

fn entry(app: &str, pid: i32, window_id: u32, title: Option<&str>) -> WindowEntry {
    WindowEntry {
        app: app.to_owned(),
        pid,
        window_id,
        title: title.map(str::to_owned),
    }
}

#[test]
fn test_get_window_from_arguments_rejects_missing_or_bad_window_id()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let missing = Map::new();
    let mut wrong_type = Map::new();
    wrong_type.insert("window_id".to_owned(), json!("7"));

    // Act
    let missing_result = from_arguments(&missing);
    let wrong_result = from_arguments(&wrong_type);

    // Assert
    assert_eq!(
        (missing_result, wrong_result),
        (Err(WindowIdError::Required), Err(WindowIdError::Required))
    );
    assert_eq!(ERROR_WINDOW_ID_REQUIRED.len(), 40);
    Ok(())
}

#[test]
fn test_get_window_validate_window_id_rejects_zero_and_accepts_one() {
    // Act
    let zero = validate_window_id(0);
    let one = validate_window_id(1);
    let max = validate_window_id(u32::MAX);

    // Assert
    assert_eq!(
        (zero, one, max),
        (Err(WindowIdError::Required), Ok(()), Ok(()))
    );
}

#[test]
fn test_get_window_zero_window_id_returns_the_shared_40_byte_error() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(0);
    let args = Args {
        app: None,
        pid: None,
        window_id: 0,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(result, GetWindowResult::failure(ERROR_WINDOW_ID_REQUIRED));
    assert_eq!(
        serde_json::to_value(&result).unwrap_or_default(),
        json!({"ok": false, "error": "get_window requires a non-zero window_id"})
    );
}

#[test]
fn test_get_window_without_app_lists_all_windows_and_ignores_pid() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps().times(0);
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Some(label(Some("com.example.ada"), Some("Ada"))));
    let args = Args {
        app: None,
        pid: Some(99),
        window_id: 7,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(
        result,
        GetWindowResult {
            ok: true,
            window: Some(entry("com.example.ada", 42, 7, Some("Main"))),
            error: None,
            error_code: None,
        }
    );
}

#[test]
fn test_get_window_app_filter_resolves_without_launching() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Ada", "com.example.ada", 42)]));
    apps.expect_launch_app().times(0);
    apps.expect_windows().times(1).returning(|| {
        Ok(vec![
            window(7, 42, 100.0, 100.0, "Main"),
            window(8, 99, 200.0, 200.0, "Other"),
        ])
    });
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Some(label(Some("com.example.ada"), Some("Ada"))));
    let args = Args {
        app: Some("Ada".to_owned()),
        pid: None,
        window_id: 7,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(
        result.window,
        Some(entry("com.example.ada", 42, 7, Some("Main")))
    );
}

#[test]
fn test_get_window_app_filter_unresolved_returns_no_target_app() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    apps.expect_launch_app().times(0);
    apps.expect_windows().times(0);
    let args = Args {
        app: Some("Ghost".to_owned()),
        pid: None,
        window_id: 7,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(result, GetWindowResult::failure(ERROR_NO_TARGET_APP));
    assert_eq!(ERROR_NO_TARGET_APP, "no target app");
}

#[test]
fn test_get_window_match_requires_both_extents_strictly_over_one() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(1).returning(|| {
        Ok(vec![
            window(7, 42, 1.0, 50.0, "unit-width"),
            window(8, 42, 50.0, 1.0, "unit-height"),
            window(9, 42, 0.5, 50.0, "small-width"),
        ])
    });
    let args = Args {
        app: None,
        pid: None,
        window_id: 7,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(
        result,
        GetWindowResult {
            ok: false,
            window: None,
            error: Some(stale_window_message(7)),
            error_code: Some(ERROR_CODE_STALE_WINDOW.to_owned()),
        }
    );
}

#[test]
fn test_get_window_miss_returns_stale_window_code_and_em_dash_message() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(8, 42, 100.0, 100.0, "Main")]));
    let args = Args {
        app: None,
        pid: None,
        window_id: 7,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(
        result,
        GetWindowResult {
            ok: false,
            window: None,
            error: Some(
                "window_id 7 is no longer available for this app — call list_windows again"
                    .to_owned()
            ),
            error_code: Some("stale_window".to_owned()),
        }
    );
    assert_eq!(ERROR_CODE_STALE_WINDOW, "stale_window");
}

#[test]
fn test_get_window_label_falls_back_to_localized_name_and_empty_title_is_none() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 100.0, 100.0, "")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Some(label(Some(""), Some("Ada"))));
    let args = Args {
        app: None,
        pid: None,
        window_id: 7,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(
        result,
        GetWindowResult {
            ok: true,
            window: Some(entry("Ada", 42, 7, None)),
            error: None,
            error_code: None,
        }
    );
}

#[test]
fn test_get_window_missing_app_label_returns_literal_backslash_error() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| None);
    let args = Args {
        app: None,
        pid: None,
        window_id: 7,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(result, GetWindowResult::failure(ERROR_RESOLVE_APP_LITERAL));
    assert_eq!(
        ERROR_RESOLVE_APP_LITERAL,
        "could not resolve app for window_id \\(args.window_id)"
    );
    assert_eq!(ERROR_RESOLVE_APP_LITERAL.len(), 53);
    assert_eq!(result.error_code, None);
}

#[test]
fn test_get_window_platform_error_returns_failure_without_error_code() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Err(PlatformError::TimedOut));
    let args = Args {
        app: None,
        pid: None,
        window_id: 7,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(result, GetWindowResult::failure("platform call timed out"));
}

#[test]
fn test_get_window_result_into_value_matches_wire_keys() {
    // Arrange
    let success = GetWindowResult {
        ok: true,
        window: Some(entry("com.example.ada", 42, 7, Some("Main"))),
        error: None,
        error_code: None,
    };
    let stale = GetWindowResult {
        ok: false,
        window: None,
        error: Some(stale_window_message(7)),
        error_code: Some(ERROR_CODE_STALE_WINDOW.to_owned()),
    };

    // Act
    let success_value = success.into_value();
    let stale_value = stale.into_value();

    // Assert
    assert_eq!(
        success_value,
        json!({
            "ok": true,
            "window": {
                "app": "com.example.ada",
                "pid": 42,
                "window_id": 7,
                "title": "Main",
            }
        })
    );
    assert_eq!(
        stale_value,
        json!({
            "ok": false,
            "error": "window_id 7 is no longer available for this app — call list_windows again",
            "error_code": "stale_window",
        })
    );
}

#[test]
fn test_get_window_app_lookup_platform_error_returns_failure() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Err(PlatformError::Unavailable));
    apps.expect_launch_app().times(0);
    apps.expect_windows().times(0);
    let args = Args {
        app: Some("Ada".to_owned()),
        pid: None,
        window_id: 7,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(
        result,
        GetWindowResult::failure("platform service unavailable")
    );
}

#[test]
fn test_get_window_pid_filter_skips_foreign_pid_window() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Ada", "com.example.ada", 42)]));
    apps.expect_windows().times(1).returning(|| {
        Ok(vec![
            window(7, 43, 100.0, 80.0, "Foreign"),
            window(7, 42, 100.0, 80.0, "Target"),
        ])
    });
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| {
            Some(AppLabel {
                bundle_id: Some("com.example.ada".to_owned()),
                name: Some("Ada".to_owned()),
            })
        });
    let args = Args {
        app: Some("Ada".to_owned()),
        pid: None,
        window_id: 7,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(
        result,
        GetWindowResult {
            ok: true,
            window: Some(entry("com.example.ada", 42, 7, Some("Target"))),
            error: None,
            error_code: None,
        }
    );
    Ok(())
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `launch_app` success, failure and guard behavior.

use std::time::Duration;

use serde_json::{Map, json};

use crate::platform::{AppEntry, MockProcessAndWindows, PlatformError};

use super::{Args, ArgsError, ERROR_REQUIRES_APP, Result as LaunchResult, from_arguments, run};

#[test]
fn test_launch_app_from_arguments_rejects_missing_and_bad_app() {
    // Arrange
    let missing = Map::new();
    let mut wrong_type = Map::new();
    wrong_type.insert("app".to_owned(), json!(7));

    // Act
    let missing_result = from_arguments(&missing);
    let wrong_result = from_arguments(&wrong_type);

    // Assert
    assert_eq!(
        (missing_result, wrong_result),
        (Err(ArgsError::RequiresApp), Err(ArgsError::RequiresApp))
    );
    assert_eq!(ERROR_REQUIRES_APP, "launch_app requires app");
    assert_eq!(ERROR_REQUIRES_APP.len(), 23);
}

#[test]
fn test_launch_app_empty_app_returns_requires_app_without_platform_calls() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps().times(0);
    apps.expect_launch_app().times(0);
    let args = Args {
        app: String::new(),
        wait_for_window: false,
        timeout_ms: super::TIMEOUT_MS_DEFAULT,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(result, LaunchResult::failure(ERROR_REQUIRES_APP));
}

#[test]
fn test_launch_app_already_running_returns_success_without_launching() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Safari", "com.apple.Safari", 42)]));
    apps.expect_launch_app().times(0);
    let args = Args {
        app: "Safari".to_owned(),
        wait_for_window: false,
        timeout_ms: super::TIMEOUT_MS_DEFAULT,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(
        result,
        LaunchResult {
            ok: true,
            message: Some("launched Safari".to_owned()),
            used_backend: Some("launch_services".to_owned()),
            foreground_changed: Some(false),
            error: None,
        }
    );
}

#[test]
fn test_launch_app_not_running_launches_with_two_second_timeout() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    apps.expect_launch_app()
        .with(
            mockall::predicate::eq("Safari"),
            mockall::predicate::eq(Duration::from_secs(2)),
        )
        .times(1)
        .returning(|_, _| Ok(Some(42)));
    let args = Args {
        app: "Safari".to_owned(),
        wait_for_window: true,
        timeout_ms: 50,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert!(result.ok);
    assert_eq!(result.message.as_deref(), Some("launched Safari"));
    assert_eq!(result.used_backend.as_deref(), Some("launch_services"));
    assert_eq!(result.foreground_changed, Some(false));
}

#[test]
fn test_launch_app_launch_failure_returns_the_typed_error_string() {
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
    let args = Args {
        app: "Ghost".to_owned(),
        wait_for_window: false,
        timeout_ms: super::TIMEOUT_MS_DEFAULT,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(
        result,
        LaunchResult::failure("could not launch or resolve app: Ghost")
    );
}

#[test]
fn test_launch_app_platform_error_returns_the_same_typed_failure() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Err(PlatformError::Unavailable));
    apps.expect_launch_app().times(0);
    let args = Args {
        app: "Ghost".to_owned(),
        wait_for_window: false,
        timeout_ms: super::TIMEOUT_MS_DEFAULT,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(
        result,
        LaunchResult::failure("could not launch or resolve app: Ghost")
    );
}

#[test]
fn test_launch_app_result_into_value_matches_the_wire_shape() {
    // Arrange
    let success = LaunchResult {
        ok: true,
        message: Some("launched Safari".to_owned()),
        used_backend: Some("launch_services".to_owned()),
        foreground_changed: Some(false),
        error: None,
    };
    let failure = LaunchResult::failure("could not launch or resolve app: Ghost");

    // Act
    let success_value = success.into_value();
    let failure_value = failure.into_value();

    // Assert
    assert_eq!(
        success_value,
        json!({
            "ok": true,
            "message": "launched Safari",
            "used_backend": "launch_services",
            "foreground_changed": false,
        })
    );
    assert_eq!(
        failure_value,
        json!({
            "ok": false,
            "error": "could not launch or resolve app: Ghost",
        })
    );
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the core platform types and the generated mocks.

use super::{
    AppEntry, AppId, AppLister, MockAppLister, MockObservation, MockSecurityAndInstallation,
    Observation, PlatformError, SecurityAndInstallation, Snapshot,
};

#[test]
fn test_app_id_as_str_returns_bundle_id() {
    // Arrange
    let app = AppId::new("com.example.app");

    // Act
    let bundle_id = app.as_str();

    // Assert
    assert_eq!(bundle_id, "com.example.app");
}

#[test]
fn test_observation_mock_returns_configured_snapshot() {
    // Arrange
    let app = AppId::new("com.example.app");
    let mut observation = MockObservation::new();
    observation
        .expect_snapshot()
        .with(mockall::predicate::eq(AppId::new("com.example.app")))
        .times(1)
        .returning(|_| Ok(Snapshot { node_count: 2 }));

    // Act
    let result = observation.snapshot(&app);

    // Assert
    assert_eq!(result, Ok(Snapshot { node_count: 2 }));
}

#[test]
fn test_security_mock_rejects_unverified_peer() {
    // Arrange
    let token = [0_u8; 32];
    let mut security = MockSecurityAndInstallation::new();
    security
        .expect_verify_peer()
        .with(mockall::predicate::eq([0_u8; 32]))
        .times(1)
        .returning(|_| Err(PlatformError::Denied));

    // Act
    let result = security.verify_peer(&token);

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
}

#[test]
fn test_platform_error_unavailable_display_returns_message() {
    assert_eq!(
        PlatformError::Unavailable.to_string(),
        "platform service unavailable"
    );
}

#[test]
fn test_platform_error_denied_display_returns_message() {
    assert_eq!(PlatformError::Denied.to_string(), "permission denied");
}

#[test]
fn test_platform_error_timed_out_display_returns_message() {
    assert_eq!(
        PlatformError::TimedOut.to_string(),
        "platform call timed out"
    );
}

#[test]
fn test_app_entry_new_running_pid_sets_is_running() {
    // Act
    let entry = AppEntry::new("Ada", "com.example.ada", 42);

    // Assert
    assert_eq!(entry.pid, 42);
    assert!(entry.is_running, "a non-zero pid marks a running app");
}

#[test]
fn test_app_entry_new_zero_pid_is_not_running() {
    // Act
    let entry = AppEntry::new("Ada", "com.example.ada", 0);

    // Assert
    assert_eq!(entry.pid, 0);
    assert!(!entry.is_running, "pid 0 marks a not-running app");
}

#[test]
fn test_app_entry_serializes_the_wire_keys() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let entry = AppEntry::new("Ada", "com.example.ada", 42);

    // Act
    let value = serde_json::to_value(&entry)?;

    // Assert
    assert_eq!(
        value,
        serde_json::json!({
            "name": "Ada",
            "bundle_id": "com.example.ada",
            "pid": 42,
            "is_running": true,
        })
    );
    Ok(())
}

#[test]
fn test_app_lister_mock_returns_configured_apps() {
    // Arrange
    let entry = AppEntry::new("Ada", "com.example.ada", 42);
    let expected = vec![entry.clone()];
    let mut apps = MockAppLister::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(move |_| Ok(vec![entry.clone()]));

    // Act
    let result = apps.list_apps(true);

    // Assert
    assert_eq!(result, Ok(expected));
}

#[test]
fn test_app_lister_mock_returns_platform_error() {
    // Arrange
    let mut apps = MockAppLister::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(false))
        .times(1)
        .returning(|_| Err(PlatformError::Unavailable));

    // Act
    let result = apps.list_apps(false);

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
}

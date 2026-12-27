// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the core platform types and the generated mocks.

use std::time::Duration;

use crate::observation::snapshot::AxSnapshot;

use super::{
    AppClassification, AppEntry, AppId, AppLabel, AppUsage, AxError, CaptureRequest, InputEvent,
    MockEventBoundary, MockObservation, MockObservationProvider, MockProcessAndWindows,
    MockSecurityAndInstallation, NodeAttrs, NodeRef, Observation, ObservationProvider,
    PlatformError, PlatformWindow, ProcessAndWindows, SecurityAndInstallation, Snapshot,
    SupplementalWindow, WindowBounds, post_event_to_pid,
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
fn test_platform_app_usage_default_returns_none() {
    // Arrange
    let platform = crate::test_platform::TestPlatform::new();

    // Act
    let usage = platform.app_usage("com.example.app");

    // Assert
    assert_eq!(usage, None);
}

#[test]
fn test_platform_app_entry_new_leaves_usage_none() {
    // Act
    let entry = AppEntry::new("Ada", "com.example.ada", 42);

    // Assert
    assert_eq!((entry.last_used_date, entry.use_count), (None, None));
}

#[test]
fn test_platform_app_entry_with_usage_serializes_six_keys() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let entry = AppEntry::new("Ada", "com.example.ada", 42).with_usage(AppUsage {
        last_used_date: Some("2026-12-27T12:34:56Z".to_owned()),
        use_count: Some(7),
    });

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
            "last_used_date": "2026-12-27T12:34:56Z",
            "use_count": 7,
        })
    );
    Ok(())
}

#[test]
fn test_platform_app_entry_with_usage_omits_absent_keys() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let entry = AppEntry::new("Ada", "com.example.ada", 42).with_usage(AppUsage {
        last_used_date: None,
        use_count: Some(3),
    });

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
            "use_count": 3,
        })
    );
    Ok(())
}

#[test]
fn test_platform_app_entry_deserializes_old_payload_without_usage()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let payload = serde_json::json!({
        "name": "Ada",
        "bundle_id": "com.example.ada",
        "pid": 42,
        "is_running": true,
    });

    // Act
    let entry: AppEntry = serde_json::from_value(payload)?;

    // Assert
    assert_eq!(entry, AppEntry::new("Ada", "com.example.ada", 42));
    Ok(())
}

#[test]
fn test_platform_app_usage_mock_returns_configured_usage() {
    // Arrange
    let expected = AppUsage {
        last_used_date: Some("2026-12-27T12:34:56Z".to_owned()),
        use_count: Some(7),
    };
    let mut apps = MockProcessAndWindows::new();
    apps.expect_app_usage()
        .with(mockall::predicate::eq("com.example.ada"))
        .times(1)
        .returning({
            let expected = expected.clone();
            move |_| Some(expected.clone())
        });

    // Act
    let usage = apps.app_usage("com.example.ada");

    // Assert
    assert_eq!(usage, Some(expected));
}

#[test]
fn test_process_and_windows_mock_list_apps_returns_configured_apps() {
    // Arrange
    let entry = AppEntry::new("Ada", "com.example.ada", 42);
    let expected = vec![entry.clone()];
    let mut apps = MockProcessAndWindows::new();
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
fn test_process_and_windows_mock_list_apps_returns_platform_error() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(false))
        .times(1)
        .returning(|_| Err(PlatformError::Unavailable));

    // Act
    let result = apps.list_apps(false);

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
}

#[test]
fn test_node_ref_new_keeps_the_index() {
    // Act
    let node = NodeRef::new(7);

    // Assert
    assert_eq!(node.index(), 7);
}

#[test]
fn test_ax_error_display_returns_each_message() {
    // Act
    let messages = (
        AxError::SingleAttribute.to_string(),
        AxError::MultiAttribute.to_string(),
    );

    // Assert
    assert_eq!(
        messages,
        (
            "single-attribute accessibility read failed".to_owned(),
            "multi-attribute accessibility read failed".to_owned()
        )
    );
}

#[test]
fn test_observation_provider_mock_returns_configured_attributes() {
    // Arrange
    let node = NodeRef::new(3);
    let attrs = NodeAttrs {
        role: Some("AXButton".to_owned()),
        actions: vec!["AXPress".to_owned()],
        ..NodeAttrs::default()
    };
    let expected = attrs.clone();
    let mut provider = MockObservationProvider::new();
    provider
        .expect_read_node_attrs()
        .with(mockall::predicate::eq(NodeRef::new(3)))
        .times(1)
        .returning(move |_| Ok(attrs.clone()));

    // Act
    let result = provider.read_node_attrs(&node);

    // Assert
    assert_eq!(result, Ok(expected));
}

#[test]
fn test_observation_provider_mock_returns_a_typed_error() {
    // Arrange
    let node = NodeRef::new(4);
    let mut provider = MockObservationProvider::new();
    provider
        .expect_read_node_attrs()
        .with(mockall::predicate::eq(NodeRef::new(4)))
        .times(1)
        .returning(|_| Err(AxError::MultiAttribute));

    // Act
    let result = provider.read_node_attrs(&node);

    // Assert
    assert_eq!(result, Err(AxError::MultiAttribute));
}

#[test]
fn test_platform_ax_messaging_timeout_is_0_2_seconds() {
    assert_eq!(super::AX_MESSAGING_TIMEOUT_SECONDS.to_bits(), 0x3e4c_cccd);
}

#[test]
fn test_platform_app_classification_needs_chromium_prime_for_each_flag() {
    assert!(!AppClassification::default().needs_chromium_prime());
    assert!(
        AppClassification {
            is_electron: true,
            has_cef: false,
            has_chromium_input_surface: false,
        }
        .needs_chromium_prime()
    );
    assert!(
        AppClassification {
            is_electron: false,
            has_cef: true,
            has_chromium_input_surface: false,
        }
        .needs_chromium_prime()
    );
    assert!(
        AppClassification {
            is_electron: false,
            has_cef: false,
            has_chromium_input_surface: true,
        }
        .needs_chromium_prime()
    );
}

#[test]
fn test_platform_app_label_preferred_name_prefers_non_empty_bundle_id() {
    let bundle = AppLabel {
        bundle_id: Some("com.example.ada".to_owned()),
        name: Some("Ada".to_owned()),
    };
    let fallback = AppLabel {
        bundle_id: Some(String::new()),
        name: Some("Ada".to_owned()),
    };
    let empty = AppLabel {
        bundle_id: None,
        name: Some(String::new()),
    };

    assert_eq!(
        (
            bundle.preferred_name(),
            fallback.preferred_name(),
            empty.preferred_name()
        ),
        (Some("com.example.ada"), Some("Ada"), None)
    );
}

#[test]
fn test_process_and_windows_mock_returns_configured_windows() {
    // Arrange
    let window = PlatformWindow {
        window_id: 7,
        pid: 42,
        layer: 0,
        bounds: WindowBounds {
            x: 1.0,
            y: 2.0,
            width: 300.0,
            height: 200.0,
        },
        title: "Main".to_owned(),
    };
    let expected = vec![window.clone()];
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(move || Ok(vec![window.clone()]));

    // Act
    let result = apps.windows();

    // Assert
    assert_eq!(result, Ok(expected));
}

#[test]
fn test_process_and_windows_mock_returns_configured_supplemental_windows() {
    // Arrange
    let supplemental = SupplementalWindow {
        window_id: 8,
        subrole: "AXStandardWindow".to_owned(),
        title: "Supplement".to_owned(),
        bounds: WindowBounds {
            x: 0.0,
            y: 0.0,
            width: 120.0,
            height: 80.0,
        },
    };
    let expected = vec![supplemental.clone()];
    let mut apps = MockProcessAndWindows::new();
    apps.expect_supplemental_windows()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(0.2_f32))
        .times(1)
        .returning(move |_, _| Ok(vec![supplemental.clone()]));

    // Act
    let result = apps.supplemental_windows(42, 0.2);

    // Assert
    assert_eq!(result, Ok(expected));
}

#[test]
fn test_process_and_windows_mock_returns_configured_app_label() {
    // Arrange
    let label = AppLabel {
        bundle_id: Some("com.example.ada".to_owned()),
        name: Some("Ada".to_owned()),
    };
    let expected = label.clone();
    let mut apps = MockProcessAndWindows::new();
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(move |_| Some(label.clone()));

    // Act
    let result = apps.app_label(42);

    // Assert
    assert_eq!(result, Some(expected));
}

#[test]
fn test_process_and_windows_mock_returns_configured_launch_and_frontmost() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_launch_app()
        .with(
            mockall::predicate::eq("Ada"),
            mockall::predicate::eq(Duration::from_secs(2)),
        )
        .times(1)
        .returning(|_, _| Ok(Some(42)));
    apps.expect_frontmost_pid().times(1).returning(|| Some(42));
    apps.expect_activate_application()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Ok(()));

    // Act
    let launched = apps.launch_app("Ada", Duration::from_secs(2));
    let front = apps.frontmost_pid();
    let activated = apps.activate_application(42, Some(7));

    // Assert
    assert_eq!(launched, Ok(Some(42)));
    assert_eq!(front, Some(42));
    assert_eq!(activated, Ok(()));
}

#[test]
fn test_observation_provider_mock_records_classification_and_prime_calls() {
    // Arrange
    let classification = AppClassification {
        is_electron: true,
        has_cef: true,
        has_chromium_input_surface: true,
    };
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(move |_| classification);
    provider
        .expect_prime_chromium_ax()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| {});

    // Act
    let classified = provider.classify_app(42);
    provider.prime_chromium_ax(42);

    // Assert
    assert_eq!(classified, classification);
}

#[test]
fn test_observation_provider_mock_captures_reads_back_and_monitors() {
    // Arrange
    let request = CaptureRequest {
        pid: 42,
        window_id: Some(7),
    };
    let snapshot = AxSnapshot {
        pid: 42,
        node_count: 1,
        ..AxSnapshot::default()
    };
    let expected = snapshot.clone();
    let mut provider = MockObservationProvider::new();
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(request.clone()))
        .times(1)
        .returning(move |_| Ok(snapshot.clone()));
    provider
        .expect_readback_capture()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Ok(()));

    // Act
    let monitored = provider.acquire_monitor(42);
    let captured = provider.capture_snapshot(&request);
    let readback = provider.readback_capture(42, Some(7));

    // Assert
    assert_eq!(
        (monitored, captured, readback),
        (Ok(()), Ok(expected), Ok(()))
    );
}

const KEY_EVENT: InputEvent = InputEvent::Key { code: 36 };

#[test]
fn test_platform_post_event_to_pid_posts_once_to_the_target_pid() {
    // Arrange
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid()
        .with(
            mockall::predicate::eq(42),
            mockall::predicate::eq(KEY_EVENT),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    boundary
        .expect_post_global()
        .with(mockall::predicate::eq(KEY_EVENT))
        .times(0)
        .returning(|_| Err(PlatformError::Denied));

    // Act
    let result = post_event_to_pid(&boundary, 42, &KEY_EVENT);

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn test_platform_post_event_to_pid_accepts_the_smallest_positive_pid() {
    // Arrange
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid()
        .with(mockall::predicate::eq(1), mockall::predicate::eq(KEY_EVENT))
        .times(1)
        .returning(|_, _| Ok(()));

    // Act
    let result = post_event_to_pid(&boundary, 1, &KEY_EVENT);

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn test_platform_post_event_to_pid_zero_pid_returns_denied_without_posting() {
    // Arrange
    let boundary = MockEventBoundary::new();

    // Act
    let result = post_event_to_pid(&boundary, 0, &KEY_EVENT);

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
}

#[test]
fn test_platform_post_event_to_pid_negative_pid_returns_denied_without_posting() {
    // Arrange
    let boundary = MockEventBoundary::new();

    // Act
    let result = post_event_to_pid(&boundary, -1, &KEY_EVENT);

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
}

#[test]
fn test_platform_post_event_to_pid_propagates_the_boundary_error() {
    // Arrange
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid()
        .with(
            mockall::predicate::eq(42),
            mockall::predicate::eq(KEY_EVENT),
        )
        .times(1)
        .returning(|_, _| Err(PlatformError::TimedOut));

    // Act
    let result = post_event_to_pid(&boundary, 42, &KEY_EVENT);

    // Assert
    assert_eq!(result, Err(PlatformError::TimedOut));
}

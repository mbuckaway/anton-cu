// SPDX-License-Identifier: LicenseRef-Proprietary

//! Prove that the fake satisfies every platform trait object.

use std::path::PathBuf;
use std::time::Duration;

use super::TestPlatform;
use crate::clock::Clock;
use crate::observation::snapshot::AxSnapshot;
use crate::paths::Paths;
use crate::platform::{
    AppClassification, AppEntry, AppId, AppLabel, Capture, CaptureRequest, Input, InputEvent,
    NodeAttrs, NodeRef, Observation, ObservationProvider, PeerIdentity, PermissionStatus,
    Permissions, PlatformWindow, ProcessAndWindows, SecurityAndInstallation, Snapshot,
    WindowBounds,
};
use crate::screenshot::{CaptureResult, ScreenshotRequest};

#[test]
fn test_test_platform_satisfies_every_trait_object() {
    // Arrange
    let platform = TestPlatform::new();
    let app = AppId::new("com.example.app");
    let event = InputEvent::Key { code: 36 };
    let token = [0_u8; 32];
    let node = NodeRef::new(9);
    let observation: &dyn Observation = &platform;
    let capture: &dyn Capture = &platform;
    let input: &dyn Input = &platform;
    let permissions: &dyn Permissions = &platform;
    let process: &dyn ProcessAndWindows = &platform;
    let security: &dyn SecurityAndInstallation = &platform;
    let provider: &dyn ObservationProvider = &platform;
    let clock: &dyn Clock = &platform;
    let paths: &dyn Paths = &platform;

    // Act
    let request = ScreenshotRequest::default();
    let answers = (
        observation.snapshot(&app),
        capture.capture(&request),
        input.post_event(&app, &event),
        permissions.status(),
        process.running_apps(),
        process.list_apps(false),
        security.verify_peer(&token),
        provider.read_node_attrs(&node),
        clock.now(),
        paths.state_root(),
        paths.runtime_socket(),
    );

    // Assert
    assert_eq!(
        answers,
        (
            Ok(Snapshot { node_count: 1 }),
            Ok(CaptureResult {
                image_data: vec![0xFF, 0xD8],
                pixel_width: 1,
                pixel_height: 1,
                sampled_rect_in_window: None,
                is_blank: false,
                frame_readiness_failure: None,
            }),
            Ok(()),
            PermissionStatus {
                accessibility: true,
                screen_recording: true,
            },
            Ok(vec![AppId::new("com.example.app")]),
            Ok(vec![AppEntry::new("Example", "com.example.app", 42)]),
            Ok(PeerIdentity { pid: 42 }),
            Ok(NodeAttrs::default()),
            Duration::from_millis(500),
            PathBuf::from("/tmp/anton-cu-state"),
            PathBuf::from("/tmp/anton-cu-state/runtime.sock"),
        )
    );
}

#[test]
fn test_test_platform_set_messaging_timeout_is_a_no_op() {
    // Arrange
    let provider = TestPlatform::new();
    let node = NodeRef::new(1);
    let before = provider.read_node_attrs(&node);

    // Act
    provider.set_messaging_timeout(0.2);
    let after = provider.read_node_attrs(&node);

    // Assert
    assert_eq!(
        (before, after),
        (Ok(NodeAttrs::default()), Ok(NodeAttrs::default()))
    );
}

#[test]
fn test_test_platform_window_operations_are_deterministic() {
    // Arrange
    let platform = TestPlatform::new();
    let expected_window = PlatformWindow {
        window_id: 7,
        pid: 42,
        layer: 0,
        bounds: WindowBounds {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
        },
        title: "Example".to_owned(),
    };

    // Act
    let windows = platform.windows();
    let supplemental = platform.supplemental_windows(42, 0.2);
    let label = platform.app_label(42);
    let missing_label = platform.app_label(7);
    let launched = platform.launch_app("Example", Duration::from_secs(2));
    let front = platform.frontmost_pid();
    let activated = platform.activate_application(42, Some(7));

    // Assert
    assert_eq!(windows, Ok(vec![expected_window]));
    assert_eq!(supplemental, Ok(Vec::new()));
    assert_eq!(
        label,
        Some(AppLabel {
            bundle_id: Some("com.example.app".to_owned()),
            name: Some("Example".to_owned()),
        })
    );
    assert_eq!(missing_label, None);
    assert_eq!(launched, Ok(Some(42)));
    assert_eq!(front, Some(42));
    assert_eq!(activated, Ok(()));
}

#[test]
fn test_test_platform_observation_runtime_is_deterministic() {
    // Arrange
    let platform = TestPlatform::new();
    let request = CaptureRequest {
        pid: 42,
        window_id: Some(7),
    };

    // Act
    let classification = platform.classify_app(42);
    platform.prime_chromium_ax(42);
    let monitor = platform.acquire_monitor(42);
    let captured = platform.capture_snapshot(&request);
    let readback = platform.readback_capture(42, Some(7));

    // Assert
    assert_eq!(classification, AppClassification::default());
    assert_eq!(monitor, Ok(()));
    assert_eq!(
        captured,
        Ok(AxSnapshot {
            pid: 42,
            app: "com.example.app".to_owned(),
            node_count: 1,
            nodes: vec![crate::observation::snapshot::AxNode {
                index: 1,
                depth: 0,
                description: "Example window".to_owned(),
            }],
            ..AxSnapshot::default()
        })
    );
    assert_eq!(readback, Ok(()));
}

#[test]
fn test_test_platform_event_boundary_is_pid_scoped_and_refuses_global_post() {
    // Arrange
    let platform = TestPlatform::new();
    let event = InputEvent::Click { x: 1, y: 2 };

    // Act
    let scoped = crate::platform::EventBoundary::post_to_pid(&platform, 42, &event);
    let global = crate::platform::EventBoundary::post_global(&platform, &event);

    // Assert
    assert_eq!(scoped, Ok(()));
    assert_eq!(global, Err(crate::platform::PlatformError::Denied));
}

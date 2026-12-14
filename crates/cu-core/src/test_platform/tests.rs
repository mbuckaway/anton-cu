// SPDX-License-Identifier: LicenseRef-Proprietary

//! Prove that the fake satisfies every platform trait object.

use std::path::PathBuf;
use std::time::Duration;

use super::TestPlatform;
use crate::clock::Clock;
use crate::paths::Paths;
use crate::platform::{
    AppId, Capture, Frame, Input, InputEvent, Observation, PeerIdentity, PermissionStatus,
    Permissions, ProcessAndWindows, SecurityAndInstallation, Snapshot,
};

#[test]
fn test_test_platform_satisfies_every_trait_object() {
    // Arrange
    let platform = TestPlatform::new();
    let app = AppId::new("com.example.app");
    let event = InputEvent::Key { code: 36 };
    let token = [0_u8; 32];
    let observation: &dyn Observation = &platform;
    let capture: &dyn Capture = &platform;
    let input: &dyn Input = &platform;
    let permissions: &dyn Permissions = &platform;
    let process: &dyn ProcessAndWindows = &platform;
    let security: &dyn SecurityAndInstallation = &platform;
    let clock: &dyn Clock = &platform;
    let paths: &dyn Paths = &platform;

    // Act
    let answers = (
        observation.snapshot(&app),
        capture.capture(&app),
        input.post_event(&app, &event),
        permissions.status(),
        process.running_apps(),
        security.verify_peer(&token),
        clock.now(),
        paths.state_root(),
        paths.runtime_socket(),
    );

    // Assert
    assert_eq!(
        answers,
        (
            Ok(Snapshot { node_count: 1 }),
            Ok(Frame {
                bytes: vec![0xFF, 0xD8]
            }),
            Ok(()),
            PermissionStatus {
                accessibility: true,
                screen_recording: true,
            },
            Ok(vec![AppId::new("com.example.app")]),
            Ok(PeerIdentity { pid: 42 }),
            Duration::from_millis(500),
            PathBuf::from("/tmp/anton-cu-state"),
            PathBuf::from("/tmp/anton-cu-state/runtime.sock"),
        )
    );
}

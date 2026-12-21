// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the lifecycle hook seam (RT70).

use super::{LifecycleHook, NoRecordingHook};

#[test]
fn test_lifecycle_no_recording_hook_is_a_noop() {
    // Arrange
    let mut hook = NoRecordingHook;

    // Act
    hook.on_startup();
    hook.on_shutdown();

    // Assert
    assert_eq!(hook, NoRecordingHook);
}

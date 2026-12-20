// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the lifecycle hook seam (RT70).

use mockall::Sequence;

use super::{LifecycleHook, MockLifecycleHook, NoRecordingHook};

#[test]
fn test_lifecycle_mock_receives_startup_then_shutdown() {
    // Arrange
    let mut hook = MockLifecycleHook::new();
    let mut sequence = Sequence::new();
    hook.expect_on_startup()
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|| ());
    hook.expect_on_shutdown()
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|| ());

    // Act
    hook.on_startup();
    hook.on_shutdown();

    // Assert
    hook.checkpoint();
}

#[test]
fn test_lifecycle_no_recording_hook_is_a_noop() {
    // Arrange
    let mut hook = NoRecordingHook;

    // Act
    hook.on_startup();
    hook.on_shutdown();

    // Assert
    assert_eq!(std::mem::size_of::<NoRecordingHook>(), 0);
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `debug_tap` host seam.

use super::DebugTapError;

#[test]
fn test_input_debug_tap_error_display_formats_the_tap_create_failure() {
    // Arrange
    let error = DebugTapError::TapCreateFailed { pid: 42 };

    // Act
    let text = error.to_string();

    // Assert
    assert_eq!(text, "tapCreateForPid failed for pid 42");
}

#[test]
fn test_input_debug_tap_error_display_formats_the_timer_unavailable_failure() {
    // Arrange
    let error = DebugTapError::TimerUnavailable { pid: 42 };

    // Act
    let text = error.to_string();

    // Assert
    assert_eq!(text, "tap expiry timer could not be started for pid 42");
}

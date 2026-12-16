// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `debug_tap` availability gate.

use super::available;

#[cfg(not(feature = "debug-tap"))]
#[test]
fn test_debug_tap_available_is_false_by_default() {
    // Act
    let result = available();

    // Assert
    assert!(!result);
}

#[cfg(feature = "debug-tap")]
#[test]
fn test_debug_tap_available_is_true_with_the_debug_tap_feature() {
    // Act
    let result = available();

    // Assert
    assert!(result);
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `debug_tap` availability gate and event mask.

use super::{FULL_EVENT_TYPES, MOUSE_ONLY_ENV, MOUSE_ONLY_EVENT_TYPES, available, debug_tap_mask};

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

#[test]
fn test_debug_tap_mask_mouse_only_returns_the_two_mouse_event_types() {
    // Act
    let mask = debug_tap_mask(true);

    // Assert
    assert_eq!(mask, MOUSE_ONLY_EVENT_TYPES.as_slice());
    assert_eq!(mask, [1_u8, 2].as_slice());
}

#[test]
fn test_debug_tap_mask_full_returns_the_eleven_event_types() {
    // Act
    let mask = debug_tap_mask(false);

    // Assert
    assert_eq!(mask, FULL_EVENT_TYPES.as_slice());
    assert_eq!(mask, [1_u8, 2, 3, 4, 5, 6, 7, 22, 10, 11, 12].as_slice());
}

#[test]
fn test_debug_tap_mask_selector_reads_the_pinned_environment_key() {
    // Act
    let key = MOUSE_ONLY_ENV;

    // Assert
    assert_eq!(key, "ANTON_CU_TAP_MOUSE_ONLY");
}

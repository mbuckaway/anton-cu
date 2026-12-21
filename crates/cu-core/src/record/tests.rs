// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the recording module exports.

use super::{ConsentDecision, RECORDINGS_DIR};

#[test]
fn test_record_recordings_dir_is_frozen() {
    // Arrange
    let expected = "recordings";

    // Act
    let actual = RECORDINGS_DIR;

    // Assert
    assert_eq!(actual, expected);
}

#[test]
fn test_record_reexports_consent_decision() {
    // Arrange
    let decision = ConsentDecision::Granted;

    // Act
    let granted = decision.is_granted();

    // Assert
    assert!(granted);
}

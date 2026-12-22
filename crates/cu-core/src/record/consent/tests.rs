// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the recording consent gate.

use serde_json::{Value, json};

use super::ConsentDecision;

#[test]
fn test_consent_from_value_true_returns_granted() {
    // Arrange
    let value = Value::Bool(true);

    // Act
    let decision = ConsentDecision::from_value(Some(&value));

    // Assert
    assert_eq!(decision, ConsentDecision::Granted);
    assert!(decision.is_granted());
}

#[test]
fn test_consent_from_value_false_returns_denied() {
    // Arrange
    let value = Value::Bool(false);

    // Act
    let decision = ConsentDecision::from_value(Some(&value));

    // Assert
    assert_eq!(decision, ConsentDecision::Denied);
    assert!(!decision.is_granted());
}

#[test]
fn test_consent_from_value_missing_returns_denied() {
    // Act
    let decision = ConsentDecision::from_value(None);

    // Assert
    assert_eq!(decision, ConsentDecision::Denied);
}

#[test]
fn test_consent_from_value_non_bool_returns_denied() {
    // Arrange
    let value = json!("true");

    // Act
    let decision = ConsentDecision::from_value(Some(&value));

    // Assert
    assert_eq!(decision, ConsentDecision::Denied);
}

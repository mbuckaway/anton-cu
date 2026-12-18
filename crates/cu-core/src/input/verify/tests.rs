// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the shared verification outcome and no-auto-repeat rule.

use serde_json::json;

use super::{
    EFFECT_UNVERIFIABLE, VERIFICATION_SCREENSHOT, is_unverifiable, normalize_delivery,
    should_retry, unverifiable,
};

#[test]
fn test_verify_unverifiable_sets_the_shared_contract_fields() {
    // Arrange / Act
    let result = unverifiable();

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(false));
    assert_eq!(result.effect.as_deref(), Some(EFFECT_UNVERIFIABLE));
    assert_eq!(
        result.verification_required.as_deref(),
        Some(VERIFICATION_SCREENSHOT)
    );
    assert_eq!(result.error, None);
    assert_eq!(result.error_code, None);
    assert_eq!(result.message, None);
    assert_eq!(result.recovery, None);
    assert_eq!(result.window_id, None);
}

#[test]
fn test_verify_unverifiable_serializes_only_the_contract_fields()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let result = unverifiable();

    // Act
    let value = serde_json::to_value(&result)?;

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "verified": false,
            "verification_required": "screenshot",
            "effect": "unverifiable",
        })
    );
    assert_eq!(EFFECT_UNVERIFIABLE.len(), 12);
    assert_eq!(VERIFICATION_SCREENSHOT.len(), 10);
    Ok(())
}

#[test]
fn test_verify_normalize_delivery_marks_unverified_zero_effect_result() {
    // Arrange
    let mut result = unverifiable();
    result.verification_required = None;
    result.effect = None;

    // Act
    let normalized = normalize_delivery(result);

    // Assert
    assert_eq!(normalized.verified, Some(false));
    assert_eq!(normalized.effect.as_deref(), Some(EFFECT_UNVERIFIABLE));
    assert_eq!(
        normalized.verification_required.as_deref(),
        Some(VERIFICATION_SCREENSHOT)
    );
}

#[test]
fn test_verify_normalize_delivery_keeps_existing_verification_channel() {
    // Arrange
    let mut result = unverifiable();
    result.effect = None;
    result.verification_required = Some("custom".to_owned());

    // Act
    let normalized = normalize_delivery(result);

    // Assert
    assert_eq!(normalized.effect.as_deref(), Some(EFFECT_UNVERIFIABLE));
    assert_eq!(normalized.verification_required.as_deref(), Some("custom"));
}

#[test]
fn test_verify_normalize_delivery_keeps_existing_effect() {
    // Arrange
    let mut result = unverifiable();
    result.effect = Some("background_targeted".to_owned());

    // Act
    let normalized = normalize_delivery(result);

    // Assert
    assert_eq!(normalized.effect.as_deref(), Some("background_targeted"));
}

#[test]
fn test_verify_normalize_delivery_keeps_failed_and_verified_results() {
    // Arrange
    let mut failed = unverifiable();
    failed.ok = false;
    failed.verified = Some(false);
    failed.effect = None;
    let mut verified = unverifiable();
    verified.verified = Some(true);
    verified.effect = None;
    let mut unmeasured = unverifiable();
    unmeasured.verified = None;
    unmeasured.effect = None;

    // Act
    let failed_result = normalize_delivery(failed);
    let verified_result = normalize_delivery(verified);
    let unmeasured_result = normalize_delivery(unmeasured);

    // Assert
    assert!(!failed_result.ok);
    assert_eq!(failed_result.effect, None);
    assert_eq!(verified_result.effect, None);
    assert_eq!(unmeasured_result.effect, None);
}

#[test]
fn test_verify_is_unverifiable_recognizes_both_markers() {
    // Arrange
    let shared = unverifiable();
    let mut effect_only = unverifiable();
    effect_only.verified = None;
    let mut verified_false = unverifiable();
    verified_false.effect = None;
    let mut verified = unverifiable();
    verified.verified = Some(true);
    verified.effect = Some("background_targeted".to_owned());

    // Act / Assert
    assert!(is_unverifiable(&shared));
    assert!(is_unverifiable(&effect_only));
    assert!(is_unverifiable(&verified_false));
    assert!(!is_unverifiable(&verified));
}

#[test]
fn test_verify_never_retries_automatically() {
    // Arrange
    let outcome = unverifiable();
    let mut verified = unverifiable();
    verified.verified = Some(true);
    verified.effect = Some("background_targeted".to_owned());

    // Act / Assert
    assert!(!should_retry(&outcome));
    assert!(!should_retry(&verified));
}

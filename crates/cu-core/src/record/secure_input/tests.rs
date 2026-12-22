// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the secure-input probe contract and no-text rule (RT80).

use std::fs;
use std::path::Path;

use mockall::predicate::eq;
use serde_json::Value;

use crate::record::event::EventKind;

use super::{
    MockSecureInputProbe, SECURE_INPUT_PID_KEY, SecureInputProbe, secure_input_key_payload,
    secure_input_text_payload,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn fixture() -> Result<Value, Box<dyn std::error::Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/kimicu-0.7.10/recording/secure-input.json");
    let text = fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

#[test]
fn test_secure_input_pid_key_matches_fixture() -> TestResult {
    // Arrange
    let fixture = fixture()?;

    // Act
    let key = fixture["observed"]["probe_key"].as_str();

    // Assert
    assert_eq!(key, Some(SECURE_INPUT_PID_KEY));
    assert_eq!(SECURE_INPUT_PID_KEY, "kCGSSessionSecureInputPID");
    Ok(())
}

#[test]
fn test_secure_input_fixture_pins_no_text_rule() -> TestResult {
    // Arrange
    let fixture = fixture()?;

    // Act
    let privacy_rule = fixture["observed"]["privacy_rule"].as_str();
    let event_field = fixture["observed"]["event_field"].as_str();

    // Assert
    assert!(
        privacy_rule.is_some_and(|rule| rule.contains("carries no text value")),
        "fixture privacy rule names the no-text rule"
    );
    assert_eq!(event_field, Some("RecordedEvent.secureInput: Bool?"));
    Ok(())
}

#[test]
fn test_secure_input_probe_owner_pid_returns_the_owner() {
    // Arrange
    let mut probe = MockSecureInputProbe::new();
    probe.expect_owner_pid().times(1).return_const(Some(4242));

    // Act
    let owner = probe.owner_pid();

    // Assert
    assert_eq!(owner, Some(4242));
}

#[test]
fn test_secure_input_probe_owner_pid_returns_none_when_unowned() {
    // Arrange
    let mut probe = MockSecureInputProbe::new();
    probe.expect_owner_pid().times(1).return_const(None);

    // Act
    let owner = probe.owner_pid();

    // Assert
    assert_eq!(owner, None);
}

#[test]
fn test_secure_input_probe_is_owner_matches_the_pid() {
    // Arrange
    let mut probe = MockSecureInputProbe::new();
    probe
        .expect_is_secure_input_owner()
        .with(eq(4242))
        .times(1)
        .return_const(true);

    // Act
    let owned = probe.is_secure_input_owner(4242);

    // Assert
    assert!(owned);
}

#[test]
fn test_secure_input_probe_is_owner_rejects_other_pid() {
    // Arrange
    let mut probe = MockSecureInputProbe::new();
    probe
        .expect_is_secure_input_owner()
        .with(eq(7))
        .times(1)
        .return_const(false);

    // Act
    let owned = probe.is_secure_input_owner(7);

    // Assert
    assert!(!owned);
}

#[test]
fn test_secure_input_text_payload_drops_secure_text_input() {
    // Arrange
    let value = Some("hunter2".to_owned());

    // Act
    let payload = secure_input_text_payload(EventKind::KeyboardTextInput, Some(true), value);

    // Assert
    assert_eq!(payload, None);
}

#[test]
fn test_secure_input_text_payload_keeps_non_secure_text_input() {
    // Arrange
    let value = Some("hello".to_owned());

    // Act
    let payload = secure_input_text_payload(EventKind::KeyboardTextInput, Some(false), value);

    // Assert
    assert_eq!(payload, Some("hello".to_owned()));
}

#[test]
fn test_secure_input_text_payload_keeps_text_when_flag_missing() {
    // Arrange
    let value = Some("hello".to_owned());

    // Act
    let payload = secure_input_text_payload(EventKind::KeyboardTextInput, None, value);

    // Assert
    assert_eq!(payload, Some("hello".to_owned()));
}

#[test]
fn test_secure_input_text_payload_keeps_non_text_input_kinds() {
    // Arrange
    let value = Some("selected".to_owned());

    // Act
    let payload = secure_input_text_payload(EventKind::SelectionChanged, Some(true), value);

    // Assert
    assert_eq!(payload, Some("selected".to_owned()));
}

#[test]
fn test_secure_input_text_payload_drops_secure_submit() {
    // Arrange
    let value = Some("hunter2".to_owned());

    // Act
    let payload = secure_input_text_payload(EventKind::KeyboardSubmit, Some(true), value);

    // Assert
    assert_eq!(payload, None);
}

#[test]
fn test_secure_input_text_payload_drops_secure_shortcut() {
    // Arrange
    let value = Some("hunter2".to_owned());

    // Act
    let payload = secure_input_text_payload(EventKind::KeyboardShortcut, Some(true), value);

    // Assert
    assert_eq!(payload, None);
}

#[test]
fn test_secure_input_text_payload_drops_secure_key_down() {
    // Arrange
    let value = Some("hunter2".to_owned());

    // Act
    let payload = secure_input_text_payload(EventKind::KeyDown, Some(true), value);

    // Assert
    assert_eq!(payload, None);
}

#[test]
fn test_secure_input_text_payload_drops_secure_key_up() {
    // Arrange
    let value = Some("hunter2".to_owned());

    // Act
    let payload = secure_input_text_payload(EventKind::KeyUp, Some(true), value);

    // Assert
    assert_eq!(payload, None);
}

#[test]
fn test_secure_input_key_payload_drops_secure_shortcut_key() {
    // Arrange
    let key = Some("cmd+s".to_owned());

    // Act
    let payload = secure_input_key_payload(EventKind::KeyboardShortcut, Some(true), key);

    // Assert
    assert_eq!(payload, None);
}

#[test]
fn test_secure_input_key_payload_keeps_non_secure_shortcut_key() {
    // Arrange
    let key = Some("cmd+s".to_owned());

    // Act
    let payload = secure_input_key_payload(EventKind::KeyboardShortcut, Some(false), key);

    // Assert
    assert_eq!(payload, Some("cmd+s".to_owned()));
}

#[test]
fn test_secure_input_key_payload_keeps_non_keyboard_kind() {
    // Arrange
    let key = Some("selected".to_owned());

    // Act
    let payload = secure_input_key_payload(EventKind::SelectionChanged, Some(true), key);

    // Assert
    assert_eq!(payload, Some("selected".to_owned()));
}

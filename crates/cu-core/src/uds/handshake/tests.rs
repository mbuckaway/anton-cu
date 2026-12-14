// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the constant-time token compare.

use super::{secure_eq, secure_eq_visiting};

#[test]
fn uds10_token_compare() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let token = b"01234567-89ab-cdef-0123-456789abcdef";
    let mut visited = Vec::new();

    // Act
    let equal = secure_eq_visiting(token, token, &mut |index| visited.push(index));

    // Assert
    assert!(equal);
    assert_eq!(visited, (0..token.len()).collect::<Vec<_>>());
    Ok(())
}

#[test]
fn test_handshake_secure_eq_equal_slices_return_true() {
    // Arrange
    let left = b"KimiCU-UDS-1";
    let right = b"KimiCU-UDS-1";

    // Act
    let equal = secure_eq(left, right);

    // Assert
    assert!(equal);
}

#[test]
fn test_handshake_secure_eq_one_byte_difference_returns_false() {
    // Arrange
    let left = b"01234567-89ab-cdef-0123-456789abcdef";
    let right = b"01234567-89ab-cdef-0123-456789abcdee";

    // Act
    let equal = secure_eq(left, right);

    // Assert
    assert!(!equal);
}

#[test]
fn test_handshake_secure_eq_first_byte_difference_visits_every_byte() {
    // Arrange
    let left = b"01234567-89ab-cdef-0123-456789abcdef";
    let mut right = *left;
    right[0] = b'f';
    let mut visited = Vec::new();

    // Act
    let equal = secure_eq_visiting(left, &right, &mut |index| visited.push(index));

    // Assert
    assert!(!equal);
    assert_eq!(visited, (0..left.len()).collect::<Vec<_>>());
}

#[test]
fn test_handshake_secure_eq_length_difference_returns_false() {
    // Arrange
    let left = b"0123456789abcdef";
    let right = b"0123456789abcde";

    // Act
    let equal = secure_eq(left, right);

    // Assert
    assert!(!equal);
}

#[test]
fn test_handshake_secure_eq_length_difference_visits_no_byte() {
    // Arrange
    let left = b"0123456789abcdef";
    let right = b"0123456789abcde";
    let mut visited = Vec::new();

    // Act
    let equal = secure_eq_visiting(left, right, &mut |index| visited.push(index));

    // Assert
    assert!(!equal);
    assert_eq!(visited.len(), 0);
}

#[test]
fn test_handshake_secure_eq_empty_slices_return_true() {
    // Arrange
    let left: &[u8] = &[];
    let right: &[u8] = &[];

    // Act
    let equal = secure_eq(left, right);

    // Assert
    assert!(equal);
}

#[test]
fn test_handshake_secure_eq_empty_and_non_empty_return_false() {
    // Arrange
    let left: &[u8] = &[];
    let right = b"a";

    // Act
    let equal = secure_eq(left, right);

    // Assert
    assert!(!equal);
}

#[test]
fn test_uds10_capture_matches_the_token_compare() -> Result<(), Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/kimicu-0.7.10/uds/hello-token-compare.json"
    );
    let doc: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    assert_eq!(
        doc["observed"]["function"].as_str(),
        Some("RuntimeSocketConnection.secureEqual(_:_:)")
    );
    let algorithm = doc["observed"]["algorithm"].as_str().unwrap_or("");
    assert!(
        algorithm.contains("constant-time"),
        "algorithm: {algorithm}"
    );
    assert_eq!(
        doc["runtime_probe"]["bad_token_hello"]["error_code"].as_str(),
        Some("unauthorized")
    );
    assert_eq!(
        doc["runtime_probe"]["connection_closed_after"].as_bool(),
        Some(true)
    );
    Ok(())
}

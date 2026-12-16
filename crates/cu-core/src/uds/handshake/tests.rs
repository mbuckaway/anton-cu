// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the handshake helpers: token compare and service identity.

use super::{executable_sha256, file_sha256, secure_eq, secure_eq_visiting, sha256_hex};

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

#[test]
fn test_handshake_sha256_empty_bytes_returns_the_known_digest() {
    // Arrange
    let expected = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    // Act
    let digest = sha256_hex(&[]);

    // Assert
    assert_eq!(digest, expected);
    assert_eq!(digest.len(), 64);
}

#[test]
fn test_handshake_sha256_abc_returns_the_known_digest() {
    // Arrange
    let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    // Act
    let digest = sha256_hex(b"abc");

    // Assert
    assert_eq!(digest, expected);
    assert_eq!(digest.len(), 64);
}

#[test]
fn test_handshake_file_sha256_reads_a_file_digest() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let path = std::env::temp_dir().join(format!("cu-core-file-sha256-{}.txt", std::process::id()));
    std::fs::write(&path, b"hello")?;

    // Act
    let digest = file_sha256(&path);
    let removed = std::fs::remove_file(&path);

    // Assert
    removed?;
    assert_eq!(
        digest,
        Some("2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824".to_owned())
    );
    Ok(())
}

#[test]
fn test_handshake_file_sha256_missing_file_returns_none() {
    // Arrange
    let path = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/no-such-sha256-input"));

    // Act
    let digest = file_sha256(path);

    // Assert
    assert_eq!(digest, None);
}

#[test]
fn test_handshake_executable_sha256_returns_a_64_hex_digest()
-> Result<(), Box<dyn std::error::Error>> {
    // Act
    let digest =
        executable_sha256().ok_or_else(|| std::io::Error::other("no executable digest"))?;

    // Assert
    assert_eq!(digest.len(), 64);
    assert!(digest.bytes().all(|byte| byte.is_ascii_hexdigit()));
    Ok(())
}

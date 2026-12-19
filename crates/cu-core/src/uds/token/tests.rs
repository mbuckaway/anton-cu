// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the 36-byte runtime token.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use super::{TOKEN_LEN, Token, TokenError, TokenFileError, load};

const TOKEN_TEXT: &str = "01234567-89ab-cdef-0123-456789abcdef";

#[test]
fn test_token_parse_accepts_uuid() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let bytes = TOKEN_TEXT.as_bytes();

    // Act
    let token = Token::parse(bytes)?;

    // Assert
    assert_eq!(token.as_bytes().as_slice(), bytes);
    Ok(())
}

#[test]
fn test_token_parse_accepts_uppercase_hex() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let bytes = b"01234567-89AB-CDEF-0123-456789ABCDEF";

    // Act
    let token = Token::parse(bytes)?;

    // Assert
    assert_eq!(token.as_bytes(), bytes);
    Ok(())
}

#[test]
fn test_token_parse_rejects_trailing_data() {
    // Arrange
    let mut bytes = TOKEN_TEXT.as_bytes().to_vec();
    bytes.push(b'x');

    // Act
    let result = Token::parse(&bytes);

    // Assert
    assert_eq!(
        result,
        Err(TokenError::TrailingData {
            found: TOKEN_LEN + 1
        })
    );
}

#[test]
fn test_token_parse_rejects_short_input() {
    // Arrange
    let bytes = b"0123";

    // Act
    let result = Token::parse(bytes);

    // Assert
    assert_eq!(result, Err(TokenError::Short { found: 4 }));
}

#[test]
fn test_token_parse_rejects_hyphen_in_wrong_position() {
    // Arrange
    let bytes = b"012345678-9ab-cdef-0123-456789abcdef";

    // Act
    let result = Token::parse(bytes);

    // Assert
    assert_eq!(result, Err(TokenError::NotUuid));
}

#[test]
fn test_token_parse_rejects_non_hex_digit() {
    // Arrange
    let bytes = b"01234567-89ab-cdef-0123-456789abcdeg";

    // Act
    let result = Token::parse(bytes);

    // Assert
    assert_eq!(result, Err(TokenError::NotUuid));
}

#[test]
fn test_token_debug_redacts_contents() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let token = Token::parse(TOKEN_TEXT.as_bytes())?;

    // Act
    let debug = format!("{token:?}");

    // Assert
    assert_eq!(debug, "Token(\"<redacted>\")");
    assert!(!debug.contains(TOKEN_TEXT));
    Ok(())
}

#[test]
fn test_token_error_display_returns_each_message() {
    // Arrange
    let short = TokenError::Short { found: 4 };
    let trailing = TokenError::TrailingData { found: 37 };
    let not_uuid = TokenError::NotUuid;

    // Act
    let short_message = short.to_string();
    let trailing_message = trailing.to_string();
    let not_uuid_message = not_uuid.to_string();

    // Assert
    assert_eq!(
        short_message,
        "the token holds 4 bytes, fewer than the 36-byte UUID"
    );
    assert_eq!(
        trailing_message,
        "the token holds 37 bytes; trailing data after the 36-byte UUID"
    );
    assert_eq!(
        not_uuid_message,
        "the token is not a UUID in 8-4-4-4-12 form"
    );
}

#[test]
fn test_token_new_returns_a_parsable_uuid() -> Result<(), Box<dyn std::error::Error>> {
    // Act
    let token = Token::new();

    // Assert
    assert_eq!(token.as_bytes().len(), TOKEN_LEN);
    assert_eq!(Token::parse(token.as_bytes())?, token);
    Ok(())
}

#[test]
fn test_uds_new_uuid_returns_a_parsable_uuid() -> Result<(), Box<dyn std::error::Error>> {
    // Act
    let value = crate::uds::new_uuid();

    // Assert
    assert_eq!(value.len(), TOKEN_LEN);
    assert_eq!(Token::parse(value.as_bytes())?.as_bytes().len(), TOKEN_LEN);
    Ok(())
}

#[test]
fn test_token_default_returns_a_parsable_uuid() -> Result<(), Box<dyn std::error::Error>> {
    // Act
    let token = Token::default();

    // Assert
    assert_eq!(Token::parse(token.as_bytes())?, token);
    Ok(())
}

fn temp_token_path(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "anton-cu-token-{label}-{}-{serial}",
        std::process::id()
    ))
}

#[test]
fn test_token_load_returns_file_bytes_verbatim() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let path = temp_token_path("verbatim");
    let bytes = b"01234567-89AB-cdef-0123-456789ABCDEF";
    fs::write(&path, bytes)?;

    // Act
    let token = load(&path)?;

    // Assert
    assert_eq!(token.as_bytes().as_slice(), bytes);
    assert_eq!(token, Token::parse(bytes)?);
    fs::remove_file(&path)?;
    Ok(())
}

#[test]
fn test_token_load_missing_file_returns_io_not_found() {
    // Arrange
    let path = temp_token_path("missing");

    // Act
    let result = load(&path);

    // Assert
    assert_eq!(
        result,
        Err(TokenFileError::Io(std::io::ErrorKind::NotFound))
    );
}

#[test]
fn test_token_load_short_bytes_returns_the_token_error() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let path = temp_token_path("short");
    fs::write(&path, b"not-a-uuid")?;

    // Act
    let result = load(&path);

    // Assert
    assert_eq!(
        result,
        Err(TokenFileError::Token(TokenError::Short { found: 10 }))
    );
    fs::remove_file(&path)?;
    Ok(())
}

#[test]
fn test_token_load_trailing_data_returns_the_token_error() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let path = temp_token_path("trailing");
    let mut bytes = TOKEN_TEXT.as_bytes().to_vec();
    bytes.push(b'x');
    fs::write(&path, &bytes)?;

    // Act
    let result = load(&path);

    // Assert
    assert_eq!(
        result,
        Err(TokenFileError::Token(TokenError::TrailingData {
            found: TOKEN_LEN + 1
        }))
    );
    fs::remove_file(&path)?;
    Ok(())
}

#[test]
fn test_token_load_non_uuid_bytes_returns_the_token_error() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let path = temp_token_path("not-uuid");
    fs::write(&path, b"01234567-89ab-cdef-0123-456789abcdeg")?;

    // Act
    let result = load(&path);

    // Assert
    assert_eq!(result, Err(TokenFileError::Token(TokenError::NotUuid)));
    fs::remove_file(&path)?;
    Ok(())
}

#[test]
fn test_token_file_error_display_returns_each_message() {
    // Arrange
    let io = TokenFileError::Io(std::io::ErrorKind::PermissionDenied);
    let token = TokenFileError::Token(TokenError::NotUuid);

    // Act
    let io_message = io.to_string();
    let token_message = token.to_string();

    // Assert
    assert_eq!(
        io_message,
        "the token file could not be read: PermissionDenied"
    );
    assert_eq!(
        token_message,
        "the token file is invalid: the token is not a UUID in 8-4-4-4-12 form"
    );
}

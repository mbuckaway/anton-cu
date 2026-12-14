// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the length-prefixed frame codec.

use std::io::Cursor;

use super::{FrameCodec, FrameError, HEADER_LEN, MAX_BODY};

fn artifact() -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../artifacts/kimicu-uds-protocol.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

#[test]
fn uds01_frame_header_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let artifact = artifact()?;
    let body = serde_json::to_vec(&artifact["framing"])?;
    let cap = artifact["framing"]["maxBodyBytes"]
        .as_u64()
        .ok_or_else(|| std::io::Error::other("maxBodyBytes"))?;
    let cap = usize::try_from(cap)?;
    let declared = u32::try_from(body.len())?;

    // Act
    let frame = FrameCodec::encode(&body)?;
    let header = frame
        .get(..HEADER_LEN)
        .ok_or_else(|| std::io::Error::other("header"))?;
    let decoded = FrameCodec::decode(&frame)?;

    // Assert
    assert_eq!(cap, MAX_BODY);
    assert_eq!(header, declared.to_le_bytes());
    assert_eq!(decoded.body, body.as_slice());
    assert_eq!(decoded.rest.len(), 0);
    Ok(())
}

#[test]
fn test_frame_short_header_returns_typed_error() {
    // Arrange
    let buffer = [0_u8; HEADER_LEN - 1];

    // Act
    let result = FrameCodec::decode(&buffer);

    // Assert
    assert_eq!(
        result,
        Err(FrameError::ShortHeader {
            available: HEADER_LEN - 1
        })
    );
}

#[test]
fn test_frame_empty_body_returns_typed_error() {
    // Arrange
    let buffer = 0_u32.to_le_bytes();

    // Act
    let result = FrameCodec::decode(&buffer);

    // Assert
    assert_eq!(result, Err(FrameError::EmptyBody));
}

#[test]
fn test_frame_huge_declared_length_returns_typed_error() {
    // Arrange
    let buffer = u32::MAX.to_le_bytes();

    // Act
    let result = FrameCodec::decode(&buffer);

    // Assert
    assert_eq!(result, Err(FrameError::BodyTooLarge { declared: u32::MAX }));
}

#[test]
fn test_frame_incomplete_body_returns_typed_error() {
    // Arrange
    let mut buffer = 10_u32.to_le_bytes().to_vec();
    buffer.extend_from_slice(&[1, 2, 3]);

    // Act
    let result = FrameCodec::decode(&buffer);

    // Assert
    assert_eq!(
        result,
        Err(FrameError::IncompleteBody {
            declared: 10,
            available: 3
        })
    );
}

#[test]
fn test_frame_exactly_max_body_is_accepted() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let body = vec![b'a'; MAX_BODY];

    // Act
    let frame = FrameCodec::encode(&body)?;
    let decoded = FrameCodec::decode(&frame)?;

    // Assert
    assert_eq!(decoded.body.len(), MAX_BODY);
    Ok(())
}

#[test]
fn test_frame_max_body_plus_one_returns_typed_error() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let declared = u32::try_from(MAX_BODY + 1)?;
    let mut buffer = declared.to_le_bytes().to_vec();
    buffer.push(0);

    // Act
    let result = FrameCodec::decode(&buffer);

    // Assert
    assert_eq!(result, Err(FrameError::BodyTooLarge { declared }));
    Ok(())
}

#[test]
fn test_frame_encode_over_cap_returns_typed_error() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let body = vec![0_u8; MAX_BODY + 1];
    let declared = u32::try_from(body.len())?;

    // Act
    let result = FrameCodec::encode(&body);

    // Assert
    assert_eq!(result, Err(FrameError::BodyTooLarge { declared }));
    Ok(())
}

#[test]
fn test_frame_encode_empty_body_returns_typed_error() {
    // Arrange
    let body = [];

    // Act
    let result = FrameCodec::encode(&body);

    // Assert
    assert_eq!(result, Err(FrameError::EmptyBody));
}

#[test]
fn test_frame_decode_keeps_trailing_bytes_in_rest() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let body = b"{}";
    let mut buffer = FrameCodec::encode(body)?;
    buffer.extend_from_slice(&[0xAA, 0xBB]);

    // Act
    let decoded = FrameCodec::decode(&buffer)?;

    // Assert
    assert_eq!(decoded.body, body.as_slice());
    assert_eq!(decoded.rest, &[0xAA, 0xBB]);
    Ok(())
}

#[test]
fn test_frame_read_frame_returns_declared_body() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let body = b"{\"type\":\"hello\"}";
    let mut reader = Cursor::new(FrameCodec::encode(body)?);

    // Act
    let read = FrameCodec::read_frame(&mut reader)?;

    // Assert
    assert_eq!(read, body);
    Ok(())
}

#[test]
fn test_frame_read_frame_short_header_returns_typed_io_error() {
    // Arrange
    let mut reader = Cursor::new(vec![0_u8; HEADER_LEN - 1]);

    // Act
    let result = FrameCodec::read_frame(&mut reader);

    // Assert
    assert_eq!(
        result,
        Err(FrameError::Io(std::io::ErrorKind::UnexpectedEof))
    );
}

#[test]
fn test_frame_read_frame_over_cap_returns_typed_error() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let declared = u32::try_from(MAX_BODY + 1)?;
    let mut reader = Cursor::new(declared.to_le_bytes().to_vec());

    // Act
    let result = FrameCodec::read_frame(&mut reader);

    // Assert
    assert_eq!(result, Err(FrameError::BodyTooLarge { declared }));
    Ok(())
}

#[test]
fn test_frame_error_closes_without_reply_only_over_cap() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let over_cap = FrameError::BodyTooLarge {
        declared: u32::try_from(MAX_BODY + 1)?,
    };
    let short = FrameError::ShortHeader { available: 0 };

    // Act
    let over_cap_closes = over_cap.closes_without_reply();
    let short_closes = short.closes_without_reply();

    // Assert
    assert!(over_cap_closes);
    assert!(!short_closes);
    Ok(())
}

#[test]
fn test_frame_error_display_names_the_cap() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let declared = u32::try_from(MAX_BODY + 1)?;
    let error = FrameError::BodyTooLarge { declared };

    // Act
    let message = error.to_string();

    // Assert
    assert_eq!(
        message,
        format!("the declared body length {declared} exceeds the {MAX_BODY}-byte cap")
    );
    Ok(())
}

#[test]
fn test_frame_read_frame_short_body_returns_typed_io_error() {
    // Arrange
    let mut bytes = 4_u32.to_le_bytes().to_vec();
    bytes.extend_from_slice(&[0x7B, 0x7D]);
    let mut reader = Cursor::new(bytes);

    // Act
    let result = FrameCodec::read_frame(&mut reader);

    // Assert
    assert_eq!(
        result,
        Err(FrameError::Io(std::io::ErrorKind::UnexpectedEof))
    );
}

#[test]
fn test_frame_error_display_returns_each_message() {
    // Arrange
    let short = FrameError::ShortHeader { available: 2 };
    let empty = FrameError::EmptyBody;
    let incomplete = FrameError::IncompleteBody {
        declared: 4,
        available: 1,
    };
    let io = FrameError::Io(std::io::ErrorKind::UnexpectedEof);

    // Act
    let short_message = short.to_string();
    let empty_message = empty.to_string();
    let incomplete_message = incomplete.to_string();
    let io_message = io.to_string();

    // Assert
    assert_eq!(
        short_message,
        "the buffer holds 2 bytes, fewer than the 4-byte header"
    );
    assert_eq!(empty_message, "the declared body length is zero");
    assert_eq!(
        incomplete_message,
        "the buffer holds 1 body bytes, fewer than the declared 4"
    );
    assert_eq!(io_message, "the connection read failed: UnexpectedEof");
}

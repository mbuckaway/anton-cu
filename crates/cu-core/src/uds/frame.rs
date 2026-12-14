// SPDX-License-Identifier: LicenseRef-Proprietary

//! The length-prefixed frame codec.
//!
//! A frame is a 4-byte little-endian body length and then the JSON body. The
//! body carries no tag byte and no padding (`DESIGN.md` §6.1).

use std::fmt;
use std::io::{self, Read};

/// The number of bytes in the length prefix.
pub const HEADER_LEN: usize = 4;

/// The largest body the protocol admits, in bytes: 8 MiB.
pub const MAX_BODY: usize = 8_388_608;

/// The body cap as the `u32` the length prefix carries.
const MAX_BODY_PREFIX: u32 = 8_388_608;

/// Encode and decode the `ANTON-CU-UDS-1` frame.
pub struct FrameCodec;

/// One frame split out of an accumulated buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedFrame<'a> {
    /// The frame body.
    pub body: &'a [u8],
    /// The bytes after the frame, which may hold the next frame.
    pub rest: &'a [u8],
}

impl FrameCodec {
    /// Encode `body` as a length-prefixed frame.
    ///
    /// # Errors
    ///
    /// Return `FrameError::EmptyBody` for an empty body and
    /// `FrameError::BodyTooLarge` when `body` is over the cap.
    pub fn encode(body: &[u8]) -> Result<Vec<u8>, FrameError> {
        let prefix = u32::try_from(body.len())
            .map_err(|_| FrameError::BodyTooLarge { declared: u32::MAX })?;
        let declared = checked_declared(prefix)?;
        let mut frame = Vec::with_capacity(HEADER_LEN + declared);
        frame.extend_from_slice(&prefix.to_le_bytes());
        frame.extend_from_slice(body);
        Ok(frame)
    }

    /// Decode one frame from the front of `buffer`.
    ///
    /// # Errors
    ///
    /// Return a typed `FrameError` for a short header, an empty body, a
    /// declared length over the cap, or a body shorter than its declared
    /// length.
    pub fn decode(buffer: &[u8]) -> Result<DecodedFrame<'_>, FrameError> {
        let (header, rest) =
            buffer
                .split_first_chunk::<HEADER_LEN>()
                .ok_or(FrameError::ShortHeader {
                    available: buffer.len(),
                })?;
        let declared = checked_declared(u32::from_le_bytes(*header))?;
        let (body, rest) = rest
            .split_at_checked(declared)
            .ok_or(FrameError::IncompleteBody {
                declared,
                available: rest.len(),
            })?;
        Ok(DecodedFrame { body, rest })
    }

    /// Read one frame body from `reader`.
    ///
    /// The cap is checked before the body is allocated, so an over-cap
    /// declaration never buffers a body.
    ///
    /// # Errors
    ///
    /// Return `FrameError::Io` when the reader fails, and the typed errors of
    /// `FrameCodec::decode` for a malformed frame.
    pub fn read_frame(reader: &mut impl Read) -> Result<Vec<u8>, FrameError> {
        let mut header = [0_u8; HEADER_LEN];
        read_exact(reader, &mut header)?;
        let declared = checked_declared(u32::from_le_bytes(header))?;
        let mut body = vec![0_u8; declared];
        read_exact(reader, &mut body)?;
        Ok(body)
    }
}

/// Validate a declared body length against the cap.
fn checked_declared(declared: u32) -> Result<usize, FrameError> {
    match declared {
        0 => Err(FrameError::EmptyBody),
        length if length > MAX_BODY_PREFIX => Err(FrameError::BodyTooLarge { declared: length }),
        length => Ok(length as usize),
    }
}

/// Fill `buffer` from `reader`, mapping a short read to a typed error.
fn read_exact(reader: &mut impl Read, buffer: &mut [u8]) -> Result<(), FrameError> {
    reader
        .read_exact(buffer)
        .map_err(|error| FrameError::Io(error.kind()))
}

/// A typed frame failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
    /// The buffer held fewer than four header bytes.
    ShortHeader { available: usize },
    /// The declared body length was zero.
    EmptyBody,
    /// The declared body length was above the cap.
    BodyTooLarge { declared: u32 },
    /// The buffer held fewer body bytes than the header declared.
    IncompleteBody { declared: usize, available: usize },
    /// The reader failed.
    Io(io::ErrorKind),
}

impl FrameError {
    /// Return true when the connection must close without sending a reply.
    #[must_use]
    pub const fn closes_without_reply(&self) -> bool {
        matches!(self, Self::BodyTooLarge { .. })
    }
}

impl fmt::Display for FrameError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ShortHeader { available } => write!(
                formatter,
                "the buffer holds {available} bytes, fewer than the {HEADER_LEN}-byte header"
            ),
            Self::EmptyBody => formatter.write_str("the declared body length is zero"),
            Self::BodyTooLarge { declared } => write!(
                formatter,
                "the declared body length {declared} exceeds the {MAX_BODY}-byte cap"
            ),
            Self::IncompleteBody {
                declared,
                available,
            } => write!(
                formatter,
                "the buffer holds {available} body bytes, fewer than the declared {declared}"
            ),
            Self::Io(kind) => write!(formatter, "the connection read failed: {kind:?}"),
        }
    }
}

impl std::error::Error for FrameError {}

#[cfg(test)]
mod tests;

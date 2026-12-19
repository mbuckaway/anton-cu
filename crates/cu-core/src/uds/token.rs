// SPDX-License-Identifier: LicenseRef-Proprietary

//! The 36-byte UUID runtime token.

use std::fmt;
use std::io;
use std::path::Path;

/// The number of bytes in a runtime token: a UUID in 8-4-4-4-12 text form.
pub const TOKEN_LEN: usize = 36;

/// The hyphen positions of a UUID in text form.
const HYPHEN_POSITIONS: [usize; 4] = [8, 13, 18, 23];

/// A 36-byte UUID runtime token.
///
/// The token is a credential. `Debug` redacts it, and the type implements
/// neither `Display` nor `Serialize`, so it cannot reach a log or a reply.
#[derive(Clone, PartialEq, Eq)]
pub struct Token([u8; TOKEN_LEN]);

impl Token {
    /// Create a random 36-byte UUID token.
    #[must_use]
    pub fn new() -> Self {
        let text = super::new_uuid();
        let mut bytes = [0_u8; TOKEN_LEN];
        for (slot, byte) in bytes.iter_mut().zip(text.as_bytes()) {
            *slot = *byte;
        }
        Self(bytes)
    }

    /// Parse the 36-byte UUID text.
    ///
    /// # Errors
    ///
    /// Return `TokenError::Short` or `TokenError::TrailingData` for the wrong
    /// length, and `TokenError::NotUuid` for a byte that is not part of a UUID
    /// in 8-4-4-4-12 form.
    pub fn parse(bytes: &[u8]) -> Result<Self, TokenError> {
        let Some(token) = bytes.first_chunk::<TOKEN_LEN>() else {
            return Err(TokenError::Short { found: bytes.len() });
        };
        if bytes.len() != TOKEN_LEN {
            return Err(TokenError::TrailingData { found: bytes.len() });
        }
        let shape = token.iter().enumerate().all(|(index, byte)| {
            if HYPHEN_POSITIONS.contains(&index) {
                *byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        });
        if !shape {
            return Err(TokenError::NotUuid);
        }
        Ok(Self(*token))
    }

    /// Return the raw token bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; TOKEN_LEN] {
        &self.0
    }
}

impl Default for Token {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Token(\"<redacted>\")")
    }
}

/// A typed token failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenError {
    /// The input held fewer than 36 bytes.
    Short { found: usize },
    /// The input held bytes after the 36-byte token.
    TrailingData { found: usize },
    /// The bytes were not a UUID in 8-4-4-4-12 form.
    NotUuid,
}

impl fmt::Display for TokenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Short { found } => write!(
                formatter,
                "the token holds {found} bytes, fewer than the {TOKEN_LEN}-byte UUID"
            ),
            Self::TrailingData { found } => write!(
                formatter,
                "the token holds {found} bytes; trailing data after the {TOKEN_LEN}-byte UUID"
            ),
            Self::NotUuid => formatter.write_str("the token is not a UUID in 8-4-4-4-12 form"),
        }
    }
}

impl std::error::Error for TokenError {}

/// Load the token verbatim from a file.
///
/// The returned token holds the file bytes unchanged. The loader applies no
/// trim, case change or derivation.
///
/// # Errors
///
/// Return [`TokenFileError::Io`] when the file cannot be read and
/// [`TokenFileError::Token`] when the bytes are not a 36-byte UUID.
pub fn load(path: &Path) -> Result<Token, TokenFileError> {
    let bytes = std::fs::read(path).map_err(|error| TokenFileError::Io(error.kind()))?;
    Token::parse(&bytes).map_err(TokenFileError::Token)
}

/// A typed token-file load failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenFileError {
    /// The file could not be read.
    Io(io::ErrorKind),
    /// The file bytes were not a 36-byte UUID.
    Token(TokenError),
}

impl fmt::Display for TokenFileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(kind) => write!(formatter, "the token file could not be read: {kind:?}"),
            Self::Token(error) => write!(formatter, "the token file is invalid: {error}"),
        }
    }
}

impl std::error::Error for TokenFileError {}

#[cfg(test)]
mod tests;

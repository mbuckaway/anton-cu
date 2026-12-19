// SPDX-License-Identifier: LicenseRef-Proprietary

//! The approval gate and the distinct approval secret.
//!
//! `requires_approval_token` is on by default (D-25/RD-25). When it is true,
//! every tool except `list_apps` and `get_app_state` must present the distinct
//! approval secret under a constant-time compare. `get_window_state` is not
//! exempt while `DESIGN.md` Q14 is unanswered.

use std::fmt;

use super::dispatch::{ERROR_APPROVAL, ProtocolError};
use super::handshake::secure_eq_visiting;
use super::token::{Token, TokenError};

/// The number of bytes in an approval secret: a UUID in 8-4-4-4-12 text form.
pub const APPROVAL_SECRET_LEN: usize = 36;

/// The tools that need no approval token when the policy requires one.
pub const EXEMPT_TOOLS: [&str; 2] = ["list_apps", "get_app_state"];

/// The runtime approval policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApprovalPolicy {
    requires_approval_token: bool,
}

impl ApprovalPolicy {
    /// The default policy: the approval token is required.
    pub const DEFAULT: Self = Self {
        requires_approval_token: true,
    };

    /// Build a policy with an explicit `requires_approval_token` flag.
    #[must_use]
    pub const fn new(requires_approval_token: bool) -> Self {
        Self {
            requires_approval_token,
        }
    }

    /// Return whether non-exempt tools need the approval token.
    #[must_use]
    pub const fn requires_approval_token(&self) -> bool {
        self.requires_approval_token
    }
}

impl Default for ApprovalPolicy {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Return true when `method` is exempt from the approval token.
#[must_use]
pub fn is_exempt(method: &str) -> bool {
    EXEMPT_TOOLS.contains(&method)
}

/// Compare a provided approval token against the distinct secret.
///
/// The comparison delegates to the constant-time token compare: a different
/// length fails without reading any byte, and an equal length visits every
/// byte whatever the contents. The `visit` callback lets a test prove both
/// properties.
pub(crate) fn provided_matches(
    provided: Option<&[u8]>,
    secret: &[u8],
    visit: &mut impl FnMut(usize),
) -> bool {
    match provided {
        Some(token) => secure_eq_visiting(token, secret, visit),
        None => false,
    }
}

/// Check the approval gate for one invoke method.
///
/// # Errors
///
/// Return `approval_required` with `approval_token is invalid or missing`
/// when the policy requires the token, the method is not exempt, and the
/// provided token does not match the distinct approval secret.
pub fn check(
    method: &str,
    requires_approval_token: bool,
    provided: Option<&[u8]>,
    approval_token_secret: &[u8],
) -> Result<(), ProtocolError> {
    if !requires_approval_token || is_exempt(method) {
        return Ok(());
    }
    if provided_matches(provided, approval_token_secret, &mut |_| {}) {
        Ok(())
    } else {
        Err(ProtocolError::approval_required(ERROR_APPROVAL))
    }
}

/// A 36-byte approval secret, distinct from the handshake runtime token.
///
/// `Debug` redacts the bytes, and the type implements neither `Display` nor
/// `Serialize`, so the secret cannot reach a log or a reply.
#[derive(Clone, PartialEq, Eq)]
pub struct ApprovalSecret([u8; APPROVAL_SECRET_LEN]);

impl ApprovalSecret {
    /// Create a random 36-byte UUID approval secret.
    #[must_use]
    pub fn new() -> Self {
        let token = Token::new();
        Self(*token.as_bytes())
    }

    /// Parse a 36-byte UUID approval secret.
    ///
    /// # Errors
    ///
    /// Return `ApprovalSecretError::Short` or
    /// `ApprovalSecretError::TrailingData` for the wrong length, and
    /// `ApprovalSecretError::NotUuid` for a byte that is not part of a UUID
    /// in 8-4-4-4-12 form.
    pub fn parse(bytes: &[u8]) -> Result<Self, ApprovalSecretError> {
        let token = Token::parse(bytes).map_err(ApprovalSecretError::from)?;
        Ok(Self(*token.as_bytes()))
    }

    /// Build a secret from 36 explicit bytes.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; APPROVAL_SECRET_LEN]) -> Self {
        Self(bytes)
    }

    /// Return the raw approval-secret bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; APPROVAL_SECRET_LEN] {
        &self.0
    }
}

impl Default for ApprovalSecret {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for ApprovalSecret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ApprovalSecret(\"<redacted>\")")
    }
}

/// A typed approval-secret failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalSecretError {
    /// The input held fewer than 36 bytes.
    Short { found: usize },
    /// The input held bytes after the 36-byte secret.
    TrailingData { found: usize },
    /// The bytes were not a UUID in 8-4-4-4-12 form.
    NotUuid,
}

impl From<TokenError> for ApprovalSecretError {
    fn from(error: TokenError) -> Self {
        match error {
            TokenError::Short { found } => Self::Short { found },
            TokenError::TrailingData { found } => Self::TrailingData { found },
            TokenError::NotUuid => Self::NotUuid,
        }
    }
}

impl fmt::Display for ApprovalSecretError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Short { found } => write!(
                formatter,
                "the approval secret holds {found} bytes, fewer than the {APPROVAL_SECRET_LEN}-byte UUID"
            ),
            Self::TrailingData { found } => write!(
                formatter,
                "the approval secret holds {found} bytes; trailing data after the {APPROVAL_SECRET_LEN}-byte UUID"
            ),
            Self::NotUuid => {
                formatter.write_str("the approval secret is not a UUID in 8-4-4-4-12 form")
            }
        }
    }
}

impl std::error::Error for ApprovalSecretError {}

#[cfg(test)]
mod tests;

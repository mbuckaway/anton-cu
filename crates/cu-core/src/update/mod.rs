// SPDX-License-Identifier: LicenseRef-Proprietary

//! Update intake, verification, staging, recovery and apply (RE9 RT93).
//!
//! The module is pure: no network client and no platform framework. The
//! service composes the GitHub Releases source and the macOS platform
//! implementation. Verification is in-process against an injected minisign
//! public key; a signature or checksum mismatch aborts typed before any state
//! or staging write.

use std::fmt;

pub mod apply;
pub mod check;
pub mod env;
#[cfg(any(test, feature = "test-platform"))]
pub mod fake;
pub mod fence;
pub mod state;
pub mod verify;

/// A typed update failure with its stable wire `error_code`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateError {
    /// The minisign signature did not verify against the embedded public key.
    SignatureMismatch,
    /// The per-asset digest did not match the verified checksum line or asset.
    ChecksumMismatch,
    /// A release download failed or returned malformed data.
    DownloadFailed,
    /// The candidate could not be staged or the recovery journal not written.
    StagingFailed,
    /// The apply state machine failed and rolled back.
    ApplyFailed,
    /// A state file or recovery journal could not be read.
    SchemaUnreadable,
    /// A live recording blocks the update.
    BlockedRecording,
    /// An in-flight operation blocks the update.
    BlockedOperation,
    /// No prepared recovery journal exists for apply.
    NotPrepared,
}

impl UpdateError {
    /// Return the exact wire error code.
    #[must_use]
    pub const fn error_code(self) -> &'static str {
        match self {
            Self::SignatureMismatch => "update_signature_mismatch",
            Self::ChecksumMismatch => "update_checksum_mismatch",
            Self::DownloadFailed => "update_download_failed",
            Self::StagingFailed => "update_staging_failed",
            Self::ApplyFailed => "update_apply_failed",
            Self::SchemaUnreadable => "update_schema_unreadable",
            Self::BlockedRecording => "update_blocked_recording",
            Self::BlockedOperation => "update_blocked_operation",
            Self::NotPrepared => "update_not_prepared",
        }
    }

    /// Return the human-readable error text.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::SignatureMismatch => "the update signature did not verify",
            Self::ChecksumMismatch => "the update checksum did not match",
            Self::DownloadFailed => "the update download failed",
            Self::StagingFailed => "the update could not be staged",
            Self::ApplyFailed => "the update could not be applied",
            Self::SchemaUnreadable => "the update state schema could not be read",
            Self::BlockedRecording => "a recording is live; the update is blocked",
            Self::BlockedOperation => "an operation is in flight; the update is blocked",
            Self::NotPrepared => "no prepared update exists",
        }
    }
}

impl fmt::Display for UpdateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())
    }
}

impl std::error::Error for UpdateError {}

#[cfg(test)]
mod tests;

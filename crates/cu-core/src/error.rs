// SPDX-License-Identifier: LicenseRef-Proprietary

//! Shared input-preflight failures and observed error codes (RE4 RT36).
//!
//! U-19 (RE10 `res08`) owns the full `error_code` catalogue. This module
//! carries only observed literals; a failure without an observed code keeps
//! its message in `error` and leaves `error_code` absent.

use std::fmt;

use crate::result::OkResult;

pub use crate::result::PermissionRecovery;

/// The exact lossy decode-failure text.
pub const ERROR_BAD_ARGS: &str = "bad args";

/// The exact permission-refusal text.
pub const ERROR_PERMISSION_DENIED: &str = "permission denied";

/// An `error_code` literal observed in the 0.7.10 input plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObservedErrorCode {
    /// A target blocked by an attached child sheet.
    NativeSheetGuard,
    /// A window reference that is no longer available.
    StaleWindow,
    /// A delivered action whose effect was not observed.
    Unverifiable,
    /// A synthetic window move failure.
    AxWindowMove,
}

impl ObservedErrorCode {
    /// Return the exact wire literal.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NativeSheetGuard => "native_sheet_guard",
            Self::StaleWindow => "stale_window",
            Self::Unverifiable => "unverifiable",
            Self::AxWindowMove => "ax_window_move",
        }
    }
}

/// Report one input-preflight refusal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolFailure {
    /// A decode failure collapsed to `{ok:false,error:"bad args"}`.
    BadArgs,
    /// A missing permission carrying its recovery record.
    Permission(PermissionRecovery),
    /// Any other preflight refusal.
    Preflight {
        /// The failure text, carried verbatim.
        error: String,
        /// An observed error code, when the source emits one.
        error_code: Option<ObservedErrorCode>,
    },
}

impl ToolFailure {
    /// Build a preflight failure without an observed error code.
    #[must_use]
    pub fn preflight(error: impl Into<String>) -> Self {
        Self::Preflight {
            error: error.into(),
            error_code: None,
        }
    }

    /// Build a preflight failure with an observed error code.
    #[must_use]
    pub fn observed(code: ObservedErrorCode, error: impl Into<String>) -> Self {
        Self::Preflight {
            error: error.into(),
            error_code: Some(code),
        }
    }

    /// Convert the failure to the shared wire result envelope.
    #[must_use]
    pub fn into_result(self) -> OkResult {
        match self {
            Self::BadArgs => failure_result(ERROR_BAD_ARGS.to_owned(), None, None),
            Self::Permission(recovery) => {
                failure_result(ERROR_PERMISSION_DENIED.to_owned(), None, Some(recovery))
            }
            Self::Preflight { error, error_code } => {
                failure_result(error, error_code.map(|code| code.as_str().to_owned()), None)
            }
        }
    }
}

impl fmt::Display for ToolFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadArgs => formatter.write_str(ERROR_BAD_ARGS),
            Self::Permission(_) => formatter.write_str(ERROR_PERMISSION_DENIED),
            Self::Preflight { error, .. } => formatter.write_str(error),
        }
    }
}

impl std::error::Error for ToolFailure {}

/// A typed recording failure (`DESIGN.md` §7.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordingError {
    /// Another recording session is live.
    SessionBusy,
    /// The requested session id is not the live session.
    InvalidSession,
    /// The caller did not assert `consent: true` on `recording.start`.
    ConsentRequired,
    /// A recording file operation failed.
    WriteFailure,
    /// The recording time limit expired.
    LimitExpired,
    /// The action journal reached its cap.
    JournalCap,
    /// A session id tried to escape the recordings root.
    Traversal,
}

impl RecordingError {
    /// Return the exact wire error code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SessionBusy => "session_busy",
            Self::InvalidSession => "invalid_session",
            Self::ConsentRequired => "consent_required",
            Self::WriteFailure => "write_failure",
            Self::LimitExpired => "limit_expired",
            Self::JournalCap => "journal_cap",
            Self::Traversal => "traversal",
        }
    }

    /// Return the human-readable error message.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::SessionBusy => "another recording session is live",
            Self::InvalidSession => "the recording session is not live",
            Self::ConsentRequired => "recording.start requires consent: true",
            Self::WriteFailure => "the recording files could not be written",
            Self::LimitExpired => "the recording time limit expired",
            Self::JournalCap => "the action journal reached its cap",
            Self::Traversal => "the session id escapes the recordings root",
        }
    }
}

impl fmt::Display for RecordingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())
    }
}

impl std::error::Error for RecordingError {}

fn failure_result(
    error: String,
    error_code: Option<String>,
    recovery: Option<PermissionRecovery>,
) -> OkResult {
    OkResult {
        error_code,
        recovery,
        ax_error: None,
        ok: false,
        error: Some(error),
        editor_write_diagnosis: None,
        selected_text: None,
        occluded: None,
        verified: None,
        verification_required: None,
        effect: None,
        message: None,
        used_backend: None,
        foreground_changed: None,
        user_intervened: None,
        window_id: None,
        window_ready: None,
        reused_existing: None,
    }
}

#[cfg(test)]
mod tests;

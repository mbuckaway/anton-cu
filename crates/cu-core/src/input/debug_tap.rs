// SPDX-License-Identifier: LicenseRef-Proprietary

//! The platform seam for the `debug_tap` session event tap (RE10 RT97).

use std::fmt;

/// Report why a `debug_tap` event tap could not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugTapError {
    /// The session tap or its run-loop source could not be created for `pid`.
    TapCreateFailed {
        /// The target process id.
        pid: i32,
    },
    /// The tap expiry timer could not be started for `pid`.
    TimerUnavailable {
        /// The target process id.
        pid: i32,
    },
}

impl fmt::Display for DebugTapError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TapCreateFailed { pid } => {
                write!(formatter, "tapCreateForPid failed for pid {pid}")
            }
            Self::TimerUnavailable { pid } => {
                write!(
                    formatter,
                    "tap expiry timer could not be started for pid {pid}"
                )
            }
        }
    }
}

impl std::error::Error for DebugTapError {}

/// The platform boundary of one `debug_tap` call.
///
/// The method crosses an I/O boundary, so unit tests mock this trait.
#[cfg_attr(any(test, feature = "test-platform"), mockall::automock)]
pub trait DebugTapHost {
    /// Start a listen-only session event tap for `pid` over `mask` for `seconds`.
    ///
    /// # Errors
    ///
    /// Return [`DebugTapError::TapCreateFailed`] when the tap or its run-loop
    /// source cannot be created, or [`DebugTapError::TimerUnavailable`] when
    /// its expiry timer cannot be started.
    fn tap_for_pid(&self, pid: i32, mask: &[u8], seconds: f64) -> Result<(), DebugTapError>;
}

#[cfg(test)]
mod tests;

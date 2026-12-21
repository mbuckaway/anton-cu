// SPDX-License-Identifier: LicenseRef-Proprietary

//! The recording time limit (RT83; `DESIGN.md` §6.5; Q9).
//!
//! [`RecordingTimeLimit`] enforces the per-session cap on the monotonic clock
//! from [`crate::clock::Clock`]. The caller supplies the start time and the
//! clock reading, and the limit fires once. No wall-clock call exists here.

use std::time::Duration;

use super::event::RecordingEndReason;

/// The default recording limit in seconds (1800 s, D-17).
pub const DEFAULT_RECORDING_LIMIT_SECS: u64 = 1800;

/// The default recording limit (1800 s, D-17).
pub const DEFAULT_RECORDING_LIMIT: Duration = Duration::from_secs(DEFAULT_RECORDING_LIMIT_SECS);

/// The end reason a recording time limit writes to `session.json`.
pub type EndReason = RecordingEndReason;

/// A one-shot recording time limit on the monotonic clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordingTimeLimit {
    limit: Duration,
    fired: bool,
}

impl RecordingTimeLimit {
    /// Create a limit that fires after `limit` has elapsed.
    #[must_use]
    pub const fn new(limit: Duration) -> Self {
        Self {
            limit,
            fired: false,
        }
    }

    /// Return the configured limit.
    #[must_use]
    pub const fn limit(&self) -> Duration {
        self.limit
    }

    /// Check the elapsed time and return the end reason once.
    ///
    /// Return [`RecordingEndReason::MaxDuration`] on the first call where
    /// `now` is at least `limit` after `started_at`. Return `None` before the
    /// limit, when `now` is before `started_at`, and on every later call.
    pub fn check(&mut self, started_at: Duration, now: Duration) -> Option<EndReason> {
        if self.fired {
            return None;
        }
        if now.saturating_sub(started_at) < self.limit {
            return None;
        }
        self.fired = true;
        Some(RecordingEndReason::MaxDuration)
    }
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The service-side consent gate for `recording.start` (D-16).
//!
//! The service refuses a start without an explicit `consent: true` assertion,
//! so a caller cannot start a recording by skipping the MCP front-end.

use serde_json::Value;

/// The outcome of the service consent check for a `recording.start` request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsentDecision {
    /// The caller asserted `consent: true`.
    Granted,
    /// The caller did not assert `consent: true`.
    Denied,
}

impl ConsentDecision {
    /// Evaluate the `args.consent` value from a `recording.start` request.
    ///
    /// Only the JSON boolean `true` grants consent; a missing value, `false`
    /// or another type denies it.
    #[must_use]
    pub fn from_value(value: Option<&Value>) -> Self {
        match value {
            Some(Value::Bool(true)) => Self::Granted,
            _ => Self::Denied,
        }
    }

    /// Return whether the caller granted consent.
    #[must_use]
    pub const fn is_granted(self) -> bool {
        matches!(self, Self::Granted)
    }
}

#[cfg(test)]
mod tests;

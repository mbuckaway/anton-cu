// SPDX-License-Identifier: LicenseRef-Proprietary

//! The service-side consent gate for `recording.start` (D-16).
//!
//! The service refuses a start without an explicit `consent: true` assertion,
//! so a caller cannot start a recording by skipping the MCP front-end.

use std::str::FromStr;

use serde_json::Value;

use super::event::EventError;

/// The outcome of the service consent check for a `recording.start` request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsentDecision {
    /// The caller asserted `consent: true`.
    Granted,
    /// The caller did not assert `consent: true`.
    Denied,
}

impl ConsentDecision {
    /// Every variant in declaration order.
    pub const ALL: &'static [Self] = &[Self::Granted, Self::Denied];

    /// Return the exact raw wire string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Granted => "accept",
            Self::Denied => "decline",
        }
    }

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

impl FromStr for ConsentDecision {
    type Err = EventError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        match raw {
            "accept" => Ok(Self::Granted),
            "decline" => Ok(Self::Denied),
            _ => Err(EventError::UnknownRawValue {
                enum_name: "ConsentDecision",
                raw: raw.to_owned(),
            }),
        }
    }
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Pure verdict for the RT156 real-TCC re-identity proof.
//!
//! The granted harness is the signed bundle `ca.buckaway.anton-cu.harness`
//! that holds the host grants. The resigned copy is the same bundle id
//! re-signed ad hoc with a new CDHash and designated requirement; a grant
//! must not carry across the signature change.

use super::PermissionValues;

/// The verdict of the granted-harness and resigned-copy probe results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReidentityVerdict {
    /// The granted harness holds both grants and the resigned copy holds none.
    Pass,
    /// The granted harness reports false for at least one probe.
    HostGrantMissing,
    /// The probe pair shows a relation other than a clean re-identity.
    Fail,
}

impl ReidentityVerdict {
    /// Return the snake-case verdict token for the combined JSON.
    #[must_use]
    pub const fn token(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::HostGrantMissing => "HOST_GRANT_MISSING",
            Self::Fail => "FAIL",
        }
    }

    /// Return the human-readable classification label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::HostGrantMissing => "HOST GRANT MISSING",
            Self::Fail => "FAIL",
        }
    }
}

/// Classify the granted-harness and resigned-copy probe results.
///
/// `HostGrantMissing` wins whenever the granted harness reports false for
/// Accessibility or Screen Recording. Otherwise the outcome is `Pass` only
/// when the resigned copy holds neither grant, and `Fail` for any other
/// relation.
#[must_use]
pub fn classify(
    granted_harness: PermissionValues,
    resigned_copy: PermissionValues,
) -> ReidentityVerdict {
    if !granted_harness.accessibility || !granted_harness.screen_recording {
        return ReidentityVerdict::HostGrantMissing;
    }
    if !resigned_copy.accessibility && !resigned_copy.screen_recording {
        return ReidentityVerdict::Pass;
    }
    ReidentityVerdict::Fail
}

#[cfg(test)]
mod tests;

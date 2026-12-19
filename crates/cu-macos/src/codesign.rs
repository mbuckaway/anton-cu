// SPDX-License-Identifier: LicenseRef-Proprietary

//! The safe accept-time peer gate and audit-token signature policy.
//!
//! All platform calls live in [`crate::ffi`] (RS-7). This module holds only
//! the decision logic and receives the platform facts through injected
//! callbacks, so tests drive every branch without TCC or a signed peer.

use std::collections::BTreeSet;
use std::os::fd::RawFd;

/// The team identifier of the signed Anton-CU app identity.
pub const APP_TEAM_ID: &str = "XYXZZT45G4";

/// The bundle identifier of the signed Anton-CU app identity.
pub const APP_BUNDLE_ID: &str = "io.github.mbuckaway.anton-cu";

/// The policy env key for the allowed team ids.
pub const ALLOWED_TEAM_IDS_ENV: &str = "ANTON_CU_RUNTIME_ALLOWED_TEAM_IDS";

/// The policy env key for the allowed bundle ids.
pub const ALLOWED_BUNDLE_IDS_ENV: &str = "ANTON_CU_RUNTIME_ALLOWED_BUNDLE_IDS";

/// The policy env key for the designated requirement.
pub const DESIGNATED_REQUIREMENT_ENV: &str = "ANTON_CU_RUNTIME_DESIGNATED_REQUIREMENT";

/// The policy env key that forces the peer-token check.
pub const REQUIRE_PEER_TOKEN_ENV: &str = "ANTON_CU_RUNTIME_REQUIRE_PEER_TOKEN";

/// The `SOL_LOCAL` getsockopt level.
pub const SOL_LOCAL: i32 = 0;

/// The `LOCAL_PEERTOKEN` getsockopt option name.
pub const LOCAL_PEERTOKEN: i32 = 6;

/// The size of one peer audit token in bytes.
pub const AUDIT_TOKEN_LEN: usize = 32;

/// The byte length compared against the kernel's returned option length.
const AUDIT_TOKEN_LEN_U32: u32 = 32;

/// One 32-byte peer audit token.
pub type AuditToken = [u8; AUDIT_TOKEN_LEN];

/// The authorization tier of an admitted peer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PeerTier {
    /// The signed peer satisfies the app-identity policy.
    Admin,
    /// The peer is admitted for tool calls only.
    #[default]
    Tool,
}

/// Why the accept gate refused a peer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerRejection {
    /// The peer uid did not match, or `getpeereid` failed (`0` is logged).
    Uid(u32),
    /// The peer audit token or code-signing identity failed the policy.
    Identity,
}

impl PeerRejection {
    /// Return the stderr log line for this rejection.
    #[must_use]
    pub fn log_line(self) -> String {
        match self {
            Self::Uid(uid) => format!("anton-cu runtime: rejected peer uid={uid}\n"),
            Self::Identity => "anton-cu runtime: rejected peer identity\n".to_owned(),
        }
    }
}

/// The verdict of the accept-time peer gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerVerdict {
    /// Admit the peer at the given tier.
    Accepted(PeerTier),
    /// Log the rejection and close the connection with no reply.
    Rejected(PeerRejection),
}

/// The parsed peer policy (`DESIGN.md` §3.5, D-02/D-13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerPolicy {
    /// The allowed Developer ID team identifiers (uppercased).
    pub allowed_team_ids: BTreeSet<String>,
    /// The allowed signing bundle identifiers (case preserved).
    pub allowed_bundle_ids: BTreeSet<String>,
    /// The optional designated-requirement text.
    pub designated_requirement: Option<String>,
    /// Whether the peer audit token is required.
    pub require_peer_token: bool,
}

impl Default for PeerPolicy {
    fn default() -> Self {
        Self::app_identity()
    }
}

impl PeerPolicy {
    /// Return the built-in Anton-CU app-identity policy (DEC-2).
    #[must_use]
    pub fn app_identity() -> Self {
        Self {
            allowed_team_ids: BTreeSet::from([APP_TEAM_ID.to_owned()]),
            allowed_bundle_ids: BTreeSet::from([APP_BUNDLE_ID.to_owned()]),
            designated_requirement: None,
            require_peer_token: true,
        }
    }

    /// Parse the policy from a name-to-value lookup.
    ///
    /// The truthy flag values are `1`, `true`, `yes` and `on`; the derived
    /// flag is `explicit || !teams || !bundles || designated.is_some()`.
    #[must_use]
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let allowed_team_ids =
            lookup(ALLOWED_TEAM_IDS_ENV).map_or_else(BTreeSet::new, |raw| parse_list(&raw, true));
        let allowed_bundle_ids = lookup(ALLOWED_BUNDLE_IDS_ENV)
            .map_or_else(BTreeSet::new, |raw| parse_list(&raw, false));
        let designated_requirement = lookup(DESIGNATED_REQUIREMENT_ENV).and_then(|raw| {
            let trimmed = raw.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_owned())
        });
        let explicit = lookup(REQUIRE_PEER_TOKEN_ENV).is_some_and(|value| is_truthy(&value));
        let require_peer_token = explicit
            || !allowed_team_ids.is_empty()
            || !allowed_bundle_ids.is_empty()
            || designated_requirement.is_some();
        Self {
            allowed_team_ids,
            allowed_bundle_ids,
            designated_requirement,
            require_peer_token,
        }
    }

    /// Parse the runtime policy and include the built-in app identity (DEC-2).
    #[must_use]
    pub fn runtime_from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let mut policy = Self::from_lookup(lookup);
        policy.allowed_team_ids.insert(APP_TEAM_ID.to_owned());
        policy.allowed_bundle_ids.insert(APP_BUNDLE_ID.to_owned());
        policy.require_peer_token = true;
        policy
    }

    /// Parse the runtime policy from the process environment.
    #[must_use]
    pub fn from_env() -> Self {
        Self::runtime_from_lookup(cu_core::config::env_value)
    }
}

/// Build the runtime peer policy from the process environment.
#[must_use]
pub fn from_env() -> PeerPolicy {
    PeerPolicy::from_env()
}

fn parse_list(raw: &str, uppercase: bool) -> BTreeSet<String> {
    raw.split(|character: char| character == ',' || character == ';' || character.is_whitespace())
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| {
            if uppercase {
                item.to_uppercase()
            } else {
                item.to_owned()
            }
        })
        .collect()
}

fn is_truthy(value: &str) -> bool {
    matches!(value.to_lowercase().as_str(), "1" | "true" | "yes" | "on")
}

/// The code-signing identity read from one peer audit token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerIdentity {
    /// The Developer ID team identifier, uppercased.
    pub team_id: Option<String>,
    /// The signing bundle identifier.
    pub bundle_id: Option<String>,
    /// The designated requirement text.
    pub designated_requirement: Option<String>,
}

impl PeerIdentity {
    /// Build an identity, uppercasing the team identifier.
    #[must_use]
    pub fn new(
        team_id: Option<String>,
        bundle_id: Option<String>,
        designated_requirement: Option<String>,
    ) -> Self {
        Self {
            team_id: team_id.map(|team| team.to_uppercase()),
            bundle_id,
            designated_requirement,
        }
    }
}

/// Match one signed identity against the policy.
///
/// Return `Some(Admin)` when every configured criterion matches,
/// `Some(Tool)` for an unconstrained policy or a partial match, and `None`
/// when no configured criterion matches.
#[must_use]
pub fn evaluate(identity: &PeerIdentity, policy: &PeerPolicy) -> Option<PeerTier> {
    let team_configured = !policy.allowed_team_ids.is_empty();
    let bundle_configured = !policy.allowed_bundle_ids.is_empty();
    let requirement_configured = policy.designated_requirement.is_some();
    if !team_configured && !bundle_configured && !requirement_configured {
        return Some(PeerTier::Tool);
    }
    let team_match = !team_configured
        || identity
            .team_id
            .as_ref()
            .is_some_and(|team| policy.allowed_team_ids.contains(&team.to_uppercase()));
    let bundle_match = !bundle_configured
        || identity
            .bundle_id
            .as_ref()
            .is_some_and(|bundle| policy.allowed_bundle_ids.contains(bundle));
    let requirement_match = !requirement_configured
        || identity.designated_requirement.as_deref() == policy.designated_requirement.as_deref();
    if team_match && bundle_match && requirement_match {
        return Some(PeerTier::Admin);
    }
    let partial_match = (team_configured && team_match)
        || (bundle_configured && bundle_match)
        || (requirement_configured && requirement_match);
    partial_match.then_some(PeerTier::Tool)
}

/// The platform facts injected into the accept gate.
pub struct PeerProbe<'a> {
    /// Return the peer effective uid, or `None` when `getpeereid` fails.
    pub peer_uid: &'a dyn Fn(RawFd) -> Option<u32>,
    /// Return the real user id (`getuid`, not `geteuid`).
    pub current_uid: &'a dyn Fn() -> u32,
    /// Read the 32-byte peer audit token for an accepted socket.
    pub audit_token: &'a dyn Fn(RawFd) -> Option<AuditToken>,
    /// Resolve the code-signing identity for one audit token.
    pub identity: &'a dyn Fn(&AuditToken) -> Option<PeerIdentity>,
    /// Allow an unsigned same-user peer in a development build.
    pub allow_unsigned: bool,
}

/// Read the 32-byte peer audit token through the FFI module.
#[must_use]
pub fn audit_token(fd: RawFd) -> Option<AuditToken> {
    let (status, length, mut buffer) = crate::ffi::peer_audit_token_raw(fd);
    audit_token_from_result(status, length, &mut buffer)
}

/// Apply the audit-token failure predicate and zero the payload on failure.
#[must_use]
pub fn audit_token_from_result(
    status: i32,
    length: u32,
    buffer: &mut AuditToken,
) -> Option<AuditToken> {
    if status != 0 || length < AUDIT_TOKEN_LEN_U32 {
        *buffer = [0_u8; AUDIT_TOKEN_LEN];
        return None;
    }
    Some(*buffer)
}

/// Evaluate one accepted socket against the policy through the real FFI bindings.
#[must_use]
pub fn accepts(fd: RawFd, policy: &PeerPolicy) -> PeerVerdict {
    let probe = PeerProbe {
        peer_uid: &|fd| crate::ffi::peer_euid(fd),
        current_uid: &crate::ffi::current_uid,
        audit_token: &|fd| audit_token(fd),
        identity: &|token| crate::ffi::sec_code_identity(token),
        allow_unsigned: unsigned_override_enabled(),
    };
    accepts_with(fd, policy, &probe)
}

/// Evaluate one accepted socket against the policy through injected facts.
#[must_use]
pub fn accepts_with(fd: RawFd, policy: &PeerPolicy, probe: &PeerProbe<'_>) -> PeerVerdict {
    let Some(peer_uid) = (probe.peer_uid)(fd) else {
        return PeerVerdict::Rejected(PeerRejection::Uid(0));
    };
    if peer_uid != (probe.current_uid)() {
        return PeerVerdict::Rejected(PeerRejection::Uid(peer_uid));
    }
    let identity = (probe.audit_token)(fd).and_then(|token| (probe.identity)(&token));
    let Some(identity) = identity else {
        return unsigned_verdict(probe.allow_unsigned);
    };
    match evaluate(&identity, policy) {
        Some(tier) => PeerVerdict::Accepted(tier),
        None if identity.team_id.is_none() && probe.allow_unsigned => {
            PeerVerdict::Accepted(PeerTier::Tool)
        }
        None => PeerVerdict::Rejected(PeerRejection::Identity),
    }
}

fn unsigned_verdict(allow_unsigned: bool) -> PeerVerdict {
    if allow_unsigned {
        PeerVerdict::Accepted(PeerTier::Tool)
    } else {
        PeerVerdict::Rejected(PeerRejection::Identity)
    }
}

/// Return whether a developer-override value grants the unsigned-peer override.
#[must_use]
pub fn unsigned_override_value_enabled(value: Option<&str>) -> bool {
    value == Some("1")
}

#[cfg(any(feature = "dev-allow-unsigned", debug_assertions))]
const UNSIGNED_OVERRIDE_ENV: &str = "ANTON_CU_ALLOW_UNSIGNED_PEERS";

#[cfg(any(feature = "dev-allow-unsigned", debug_assertions))]
fn unsigned_override_enabled() -> bool {
    unsigned_override_value_enabled(cu_core::config::env_value(UNSIGNED_OVERRIDE_ENV).as_deref())
}

#[cfg(not(any(feature = "dev-allow-unsigned", debug_assertions)))]
const fn unsigned_override_enabled() -> bool {
    false
}

#[cfg(test)]
mod tests;

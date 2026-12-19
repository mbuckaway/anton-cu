// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the safe peer-gate policy wrapper (TCC-free callbacks).

use std::cell::Cell;
use std::collections::BTreeSet;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;

use super::{
    ALLOWED_BUNDLE_IDS_ENV, ALLOWED_TEAM_IDS_ENV, APP_BUNDLE_ID, APP_TEAM_ID, AUDIT_TOKEN_LEN,
    AuditToken, DESIGNATED_REQUIREMENT_ENV, LOCAL_PEERTOKEN, PeerIdentity, PeerPolicy, PeerProbe,
    PeerRejection, PeerTier, PeerVerdict, REQUIRE_PEER_TOKEN_ENV, SOL_LOCAL, accepts_with,
    audit_token, audit_token_from_result, evaluate, unsigned_override_value_enabled,
};

fn policy_from(pairs: &[(&str, &str)]) -> PeerPolicy {
    PeerPolicy::from_lookup(|key| {
        pairs
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| (*value).to_owned())
    })
}

fn explicit_require_for(value: &str) -> bool {
    PeerPolicy::from_lookup(|key| match key {
        ALLOWED_TEAM_IDS_ENV | ALLOWED_BUNDLE_IDS_ENV => Some(" ".to_owned()),
        REQUIRE_PEER_TOKEN_ENV => Some(value.to_owned()),
        _ => None,
    })
    .require_peer_token
}

fn app_identity() -> PeerIdentity {
    PeerIdentity::new(
        Some(APP_TEAM_ID.to_owned()),
        Some(APP_BUNDLE_ID.to_owned()),
        None,
    )
}

fn token() -> AuditToken {
    [7_u8; AUDIT_TOKEN_LEN]
}

#[test]
fn test_codesign_constants_match_the_socket_and_policy_contract() {
    assert_eq!(SOL_LOCAL, 0);
    assert_eq!(LOCAL_PEERTOKEN, 6);
    assert_eq!(AUDIT_TOKEN_LEN, 32);
    assert_eq!(APP_TEAM_ID, "XYXZZT45G4");
    assert_eq!(APP_BUNDLE_ID, "io.github.mbuckaway.anton-cu");
    assert_eq!(ALLOWED_TEAM_IDS_ENV, "ANTON_CU_RUNTIME_ALLOWED_TEAM_IDS");
    assert_eq!(
        ALLOWED_BUNDLE_IDS_ENV,
        "ANTON_CU_RUNTIME_ALLOWED_BUNDLE_IDS"
    );
    assert_eq!(
        DESIGNATED_REQUIREMENT_ENV,
        "ANTON_CU_RUNTIME_DESIGNATED_REQUIREMENT"
    );
    assert_eq!(
        REQUIRE_PEER_TOKEN_ENV,
        "ANTON_CU_RUNTIME_REQUIRE_PEER_TOKEN"
    );
}

#[test]
fn test_codesign_audit_token_rejects_nonzero_rc_and_zeroes_the_buffer() {
    // Arrange
    let mut buffer = [9_u8; AUDIT_TOKEN_LEN];

    // Act
    let result = audit_token_from_result(1, 32, &mut buffer);

    // Assert
    assert_eq!(result, None);
    assert_eq!(buffer, [0_u8; AUDIT_TOKEN_LEN]);
}

#[test]
fn test_codesign_audit_token_rejects_short_length_and_zeroes_the_buffer() {
    // Arrange
    let mut buffer = [9_u8; AUDIT_TOKEN_LEN];

    // Act
    let result = audit_token_from_result(0, 31, &mut buffer);

    // Assert
    assert_eq!(result, None);
    assert_eq!(buffer, [0_u8; AUDIT_TOKEN_LEN]);
}

#[test]
fn test_codesign_audit_token_accepts_exactly_32_bytes() {
    // Arrange
    let mut buffer = [9_u8; AUDIT_TOKEN_LEN];

    // Act
    let result = audit_token_from_result(0, 32, &mut buffer);

    // Assert
    assert_eq!(result, Some([9_u8; AUDIT_TOKEN_LEN]));
    assert_eq!(buffer, [9_u8; AUDIT_TOKEN_LEN]);
}

#[test]
fn test_codesign_audit_token_accepts_longer_than_32_bytes() {
    // Arrange
    let mut buffer = [9_u8; AUDIT_TOKEN_LEN];

    // Act
    let result = audit_token_from_result(0, 64, &mut buffer);

    // Assert
    assert_eq!(result, Some([9_u8; AUDIT_TOKEN_LEN]));
}

#[test]
fn test_codesign_audit_token_from_socket_pair_returns_32_bytes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (client, _server) = UnixStream::pair()?;

    // Act
    let read = audit_token(client.as_raw_fd());

    // Assert
    assert_eq!(read.map(|value| value.len()), Some(AUDIT_TOKEN_LEN));
    Ok(())
}

#[test]
fn test_codesign_from_lookup_empty_environment_has_no_constraints() {
    // Act
    let policy = PeerPolicy::from_lookup(|_| None);

    // Assert
    assert_eq!(policy.allowed_team_ids, BTreeSet::new());
    assert_eq!(policy.allowed_bundle_ids, BTreeSet::new());
    assert_eq!(policy.designated_requirement, None);
    assert!(!policy.require_peer_token);
}

#[test]
fn test_codesign_runtime_from_lookup_includes_the_app_identity_defaults() {
    // Act
    let policy = PeerPolicy::runtime_from_lookup(|_| None);

    // Assert
    assert_eq!(
        policy.allowed_team_ids,
        BTreeSet::from([APP_TEAM_ID.to_owned()])
    );
    assert_eq!(
        policy.allowed_bundle_ids,
        BTreeSet::from([APP_BUNDLE_ID.to_owned()])
    );
    assert_eq!(policy.designated_requirement, None);
    assert!(policy.require_peer_token);
}

#[test]
fn test_codesign_from_lookup_normalizes_lists_and_designated_requirement() {
    // Arrange
    let policy = policy_from(&[
        (ALLOWED_TEAM_IDS_ENV, " xyxzzt45g4, OTHER ;third"),
        (
            ALLOWED_BUNDLE_IDS_ENV,
            "io.github.mbuckaway.anton-cu;Com.Example.Agent",
        ),
        (DESIGNATED_REQUIREMENT_ENV, "  identifier \"anton-cu\"  "),
        (REQUIRE_PEER_TOKEN_ENV, "TRUE"),
    ]);

    // Assert
    assert_eq!(
        policy.allowed_team_ids,
        BTreeSet::from([
            "XYXZZT45G4".to_owned(),
            "OTHER".to_owned(),
            "THIRD".to_owned(),
        ])
    );
    assert_eq!(
        policy.allowed_bundle_ids,
        BTreeSet::from([
            "io.github.mbuckaway.anton-cu".to_owned(),
            "Com.Example.Agent".to_owned(),
        ])
    );
    assert_eq!(
        policy.designated_requirement.as_deref(),
        Some("identifier \"anton-cu\"")
    );
    assert!(policy.require_peer_token);
}

#[test]
fn test_codesign_from_lookup_drops_empty_items_and_duplicates() {
    // Arrange
    let policy = policy_from(&[
        (ALLOWED_TEAM_IDS_ENV, " , ab,, AB ; ;"),
        (ALLOWED_BUNDLE_IDS_ENV, "  ;  "),
        (DESIGNATED_REQUIREMENT_ENV, "   "),
    ]);

    // Assert
    assert_eq!(policy.allowed_team_ids, BTreeSet::from(["AB".to_owned()]));
    assert_eq!(policy.allowed_bundle_ids, BTreeSet::new());
    assert_eq!(policy.designated_requirement, None);
}

#[test]
fn test_codesign_from_lookup_truthy_values_require_the_token() {
    assert!(explicit_require_for("1"));
    assert!(explicit_require_for("true"));
    assert!(explicit_require_for("TRUE"));
    assert!(explicit_require_for("yes"));
    assert!(explicit_require_for("on"));
    assert!(!explicit_require_for(" true"));
    assert!(!explicit_require_for("0"));
}

#[test]
fn test_codesign_from_lookup_derivation_rule_for_require_peer_token() {
    let empty_policy = policy_from(&[
        (ALLOWED_TEAM_IDS_ENV, " "),
        (ALLOWED_BUNDLE_IDS_ENV, " "),
        (REQUIRE_PEER_TOKEN_ENV, "0"),
    ]);
    let explicit = policy_from(&[
        (ALLOWED_TEAM_IDS_ENV, " "),
        (ALLOWED_BUNDLE_IDS_ENV, " "),
        (REQUIRE_PEER_TOKEN_ENV, "yes"),
    ]);
    let team_only = policy_from(&[
        (ALLOWED_TEAM_IDS_ENV, "XYXZZT45G4"),
        (ALLOWED_BUNDLE_IDS_ENV, " "),
    ]);
    let bundle_only = policy_from(&[
        (ALLOWED_TEAM_IDS_ENV, " "),
        (ALLOWED_BUNDLE_IDS_ENV, "com.example.agent"),
    ]);
    let designated_only = policy_from(&[
        (ALLOWED_TEAM_IDS_ENV, " "),
        (ALLOWED_BUNDLE_IDS_ENV, " "),
        (DESIGNATED_REQUIREMENT_ENV, "identifier \"x\""),
    ]);

    // Assert
    assert!(!empty_policy.require_peer_token);
    assert!(explicit.require_peer_token);
    assert_eq!(team_only.allowed_bundle_ids, BTreeSet::new());
    assert!(team_only.require_peer_token);
    assert_eq!(bundle_only.allowed_team_ids, BTreeSet::new());
    assert!(bundle_only.require_peer_token);
    assert!(designated_only.require_peer_token);
}

#[test]
fn test_codesign_identity_normalizes_the_team_to_uppercase() {
    // Act
    let identity = PeerIdentity::new(
        Some("xyxzzt45g4".to_owned()),
        Some("com.example.Agent".to_owned()),
        Some("req".to_owned()),
    );

    // Assert
    assert_eq!(identity.team_id.as_deref(), Some("XYXZZT45G4"));
    assert_eq!(identity.bundle_id.as_deref(), Some("com.example.Agent"));
    assert_eq!(identity.designated_requirement.as_deref(), Some("req"));
}

#[test]
fn test_codesign_evaluate_matching_app_identity_returns_admin() {
    // Act
    let tier = evaluate(&app_identity(), &PeerPolicy::app_identity());

    // Assert
    assert_eq!(tier, Some(PeerTier::Admin));
}

#[test]
fn test_codesign_evaluate_partial_team_only_match_returns_none() {
    // Arrange
    let identity = PeerIdentity::new(
        Some(APP_TEAM_ID.to_owned()),
        Some("ca.buckaway.anton-cu.harness".to_owned()),
        None,
    );

    // Act
    let tier = evaluate(&identity, &PeerPolicy::app_identity());

    // Assert
    assert_eq!(tier, None);
}

#[test]
fn test_codesign_evaluate_have_team_none_bundle_match_returns_none() {
    // Arrange
    let identity = PeerIdentity::new(None, Some(APP_BUNDLE_ID.to_owned()), None);

    // Act
    let tier = evaluate(&identity, &PeerPolicy::app_identity());

    // Assert
    assert_eq!(tier, None);
}

#[test]
fn test_codesign_evaluate_outside_policy_returns_none() {
    // Arrange
    let identity = PeerIdentity::new(
        Some("OTHERTEAM1".to_owned()),
        Some("com.example.agent".to_owned()),
        None,
    );

    // Act
    let tier = evaluate(&identity, &PeerPolicy::app_identity());

    // Assert
    assert_eq!(tier, None);
}

#[test]
fn test_codesign_evaluate_designated_requirement_matches_only_the_configured_text() {
    // Arrange
    let policy = policy_from(&[
        (ALLOWED_TEAM_IDS_ENV, " "),
        (ALLOWED_BUNDLE_IDS_ENV, " "),
        (DESIGNATED_REQUIREMENT_ENV, "identifier \"anton-cu\""),
    ]);
    let matching = PeerIdentity::new(None, None, Some("identifier \"anton-cu\"".to_owned()));
    let different = PeerIdentity::new(None, None, Some("identifier \"other\"".to_owned()));

    // Act
    let accepted = evaluate(&matching, &policy);
    let rejected = evaluate(&different, &policy);

    // Assert
    assert_eq!(accepted, Some(PeerTier::Admin));
    assert_eq!(rejected, None);
}

#[test]
fn test_codesign_evaluate_unconstrained_policy_without_token_requirement_returns_tool() {
    // Arrange
    let policy = PeerPolicy {
        allowed_team_ids: BTreeSet::new(),
        allowed_bundle_ids: BTreeSet::new(),
        designated_requirement: None,
        require_peer_token: false,
    };
    let identity = PeerIdentity::new(None, Some("com.example.agent".to_owned()), None);

    // Act
    let tier = evaluate(&identity, &policy);

    // Assert
    assert_eq!(tier, Some(PeerTier::Tool));
}

#[test]
fn test_codesign_evaluate_unconstrained_policy_with_identity_returns_tool() {
    // Arrange
    let policy = PeerPolicy {
        allowed_team_ids: BTreeSet::new(),
        allowed_bundle_ids: BTreeSet::new(),
        designated_requirement: None,
        require_peer_token: true,
    };
    let identity = PeerIdentity::new(None, Some("com.example.agent".to_owned()), None);

    // Act
    let tier = evaluate(&identity, &policy);

    // Assert
    assert_eq!(tier, Some(PeerTier::Tool));
}

#[test]
fn test_codesign_evaluate_unconstrained_policy_returns_tool() {
    // Arrange
    let policy = policy_from(&[
        (ALLOWED_TEAM_IDS_ENV, " "),
        (ALLOWED_BUNDLE_IDS_ENV, " "),
        (REQUIRE_PEER_TOKEN_ENV, "0"),
    ]);
    let identity = PeerIdentity::new(None, Some("com.example.agent".to_owned()), None);

    // Act
    let tier = evaluate(&identity, &policy);

    // Assert
    assert_eq!(tier, Some(PeerTier::Tool));
}

#[test]
fn test_codesign_accepts_same_uid_signed_app_identity_returns_admin() {
    // Arrange
    let peer_uid = |_fd| Some(501);
    let current_uid = || 501;
    let audit_token = |_fd| Some(token());
    let identity = |_token: &AuditToken| Some(app_identity());
    let probe = PeerProbe {
        peer_uid: &peer_uid,
        current_uid: &current_uid,
        audit_token: &audit_token,
        identity: &identity,
        allow_unsigned: false,
    };

    // Act
    let verdict = accepts_with(3, &PeerPolicy::app_identity(), &probe);

    // Assert
    assert_eq!(verdict, PeerVerdict::Accepted(PeerTier::Admin));
}

#[test]
fn test_codesign_accepts_peer_uid_mismatch_returns_rejected_uid() {
    // Arrange
    let peer_uid = |_fd| Some(502);
    let current_uid = || 501;
    let token_calls = Cell::new(0_u32);
    let audit_token = |_fd| {
        token_calls.set(token_calls.get().saturating_add(1));
        Some(token())
    };
    let identity = |_token: &AuditToken| Some(app_identity());
    let probe = PeerProbe {
        peer_uid: &peer_uid,
        current_uid: &current_uid,
        audit_token: &audit_token,
        identity: &identity,
        allow_unsigned: true,
    };

    // Act
    let verdict = accepts_with(3, &PeerPolicy::app_identity(), &probe);

    // Assert
    assert_eq!(verdict, PeerVerdict::Rejected(PeerRejection::Uid(502)));
    assert_eq!(token_calls.get(), 0);
}

#[test]
fn test_codesign_accepts_getpeereid_failure_returns_rejected_uid_zero() {
    // Arrange
    let peer_uid = |_fd| None;
    let current_calls = Cell::new(0_u32);
    let current_uid = || {
        current_calls.set(current_calls.get().saturating_add(1));
        501
    };
    let audit_token = |_fd| Some(token());
    let identity = |_token: &AuditToken| Some(app_identity());
    let probe = PeerProbe {
        peer_uid: &peer_uid,
        current_uid: &current_uid,
        audit_token: &audit_token,
        identity: &identity,
        allow_unsigned: true,
    };

    // Act
    let verdict = accepts_with(3, &PeerPolicy::app_identity(), &probe);

    // Assert
    assert_eq!(verdict, PeerVerdict::Rejected(PeerRejection::Uid(0)));
    assert_eq!(current_calls.get(), 0);
}

#[test]
fn test_codesign_accepts_unsigned_peer_without_override_is_rejected_identity() {
    // Arrange
    let peer_uid = |_fd| Some(501);
    let current_uid = || 501;
    let audit_token = |_fd| None;
    let identity = |_token: &AuditToken| Some(app_identity());
    let probe = PeerProbe {
        peer_uid: &peer_uid,
        current_uid: &current_uid,
        audit_token: &audit_token,
        identity: &identity,
        allow_unsigned: false,
    };

    // Act
    let verdict = accepts_with(3, &PeerPolicy::app_identity(), &probe);

    // Assert
    assert_eq!(verdict, PeerVerdict::Rejected(PeerRejection::Identity));
}

#[test]
fn test_codesign_accepts_unsigned_peer_with_override_returns_tool() {
    // Arrange
    let peer_uid = |_fd| Some(501);
    let current_uid = || 501;
    let audit_token = |_fd| None;
    let identity = |_token: &AuditToken| Some(app_identity());
    let probe = PeerProbe {
        peer_uid: &peer_uid,
        current_uid: &current_uid,
        audit_token: &audit_token,
        identity: &identity,
        allow_unsigned: true,
    };

    // Act
    let verdict = accepts_with(3, &PeerPolicy::app_identity(), &probe);

    // Assert
    assert_eq!(verdict, PeerVerdict::Accepted(PeerTier::Tool));
}

#[test]
fn test_codesign_accepts_identity_failure_without_override_is_rejected_identity() {
    // Arrange
    let peer_uid = |_fd| Some(501);
    let current_uid = || 501;
    let audit_token = |_fd| Some(token());
    let identity = |_token: &AuditToken| None;
    let probe = PeerProbe {
        peer_uid: &peer_uid,
        current_uid: &current_uid,
        audit_token: &audit_token,
        identity: &identity,
        allow_unsigned: false,
    };

    // Act
    let verdict = accepts_with(3, &PeerPolicy::app_identity(), &probe);

    // Assert
    assert_eq!(verdict, PeerVerdict::Rejected(PeerRejection::Identity));
}

#[test]
fn test_codesign_accepts_identity_failure_with_override_returns_tool() {
    // Arrange
    let peer_uid = |_fd| Some(501);
    let current_uid = || 501;
    let audit_token = |_fd| Some(token());
    let identity = |_token: &AuditToken| None;
    let probe = PeerProbe {
        peer_uid: &peer_uid,
        current_uid: &current_uid,
        audit_token: &audit_token,
        identity: &identity,
        allow_unsigned: true,
    };

    // Act
    let verdict = accepts_with(3, &PeerPolicy::app_identity(), &probe);

    // Assert
    assert_eq!(verdict, PeerVerdict::Accepted(PeerTier::Tool));
}

#[test]
fn test_codesign_accepts_have_team_none_bundle_match_without_override_is_rejected_identity() {
    // Arrange
    let peer_uid = |_fd| Some(501);
    let current_uid = || 501;
    let audit_token = |_fd| Some(token());
    let identity = |_token: &AuditToken| {
        Some(PeerIdentity::new(
            None,
            Some(APP_BUNDLE_ID.to_owned()),
            None,
        ))
    };
    let probe = PeerProbe {
        peer_uid: &peer_uid,
        current_uid: &current_uid,
        audit_token: &audit_token,
        identity: &identity,
        allow_unsigned: false,
    };

    // Act
    let verdict = accepts_with(3, &PeerPolicy::app_identity(), &probe);

    // Assert
    assert_eq!(verdict, PeerVerdict::Rejected(PeerRejection::Identity));
}

#[test]
fn test_codesign_accepts_absent_token_unconstrained_policy_without_token_requirement_returns_tool()
{
    // Arrange
    let policy = PeerPolicy {
        allowed_team_ids: BTreeSet::new(),
        allowed_bundle_ids: BTreeSet::new(),
        designated_requirement: None,
        require_peer_token: false,
    };
    let peer_uid = |_fd| Some(501);
    let current_uid = || 501;
    let audit_token = |_fd| None;
    let identity = |_token: &AuditToken| Some(app_identity());
    let probe = PeerProbe {
        peer_uid: &peer_uid,
        current_uid: &current_uid,
        audit_token: &audit_token,
        identity: &identity,
        allow_unsigned: false,
    };

    // Act
    let verdict = accepts_with(3, &policy, &probe);

    // Assert
    assert_eq!(verdict, PeerVerdict::Accepted(PeerTier::Tool));
}

#[test]
fn test_codesign_accepts_absent_token_unconstrained_policy_requiring_token_is_rejected_identity() {
    // Arrange
    let policy = PeerPolicy {
        allowed_team_ids: BTreeSet::new(),
        allowed_bundle_ids: BTreeSet::new(),
        designated_requirement: None,
        require_peer_token: true,
    };
    let peer_uid = |_fd| Some(501);
    let current_uid = || 501;
    let audit_token = |_fd| None;
    let identity = |_token: &AuditToken| Some(app_identity());
    let probe = PeerProbe {
        peer_uid: &peer_uid,
        current_uid: &current_uid,
        audit_token: &audit_token,
        identity: &identity,
        allow_unsigned: false,
    };

    // Act
    let verdict = accepts_with(3, &policy, &probe);

    // Assert
    assert_eq!(verdict, PeerVerdict::Rejected(PeerRejection::Identity));
}

#[test]
fn test_codesign_accepts_signed_peer_outside_policy_is_rejected_even_with_override() {
    // Arrange
    let peer_uid = |_fd| Some(501);
    let current_uid = || 501;
    let audit_token = |_fd| Some(token());
    let identity = |_token: &AuditToken| {
        Some(PeerIdentity::new(
            Some("OTHERTEAM1".to_owned()),
            Some("com.example.agent".to_owned()),
            None,
        ))
    };
    let probe = PeerProbe {
        peer_uid: &peer_uid,
        current_uid: &current_uid,
        audit_token: &audit_token,
        identity: &identity,
        allow_unsigned: true,
    };

    // Act
    let verdict = accepts_with(3, &PeerPolicy::app_identity(), &probe);

    // Assert
    assert_eq!(verdict, PeerVerdict::Rejected(PeerRejection::Identity));
}

#[test]
fn test_codesign_rejection_log_lines_name_the_reason() {
    assert_eq!(
        PeerRejection::Uid(501).log_line(),
        "anton-cu runtime: rejected peer uid=501\n"
    );
    assert_eq!(
        PeerRejection::Identity.log_line(),
        "anton-cu runtime: rejected peer identity\n"
    );
}

#[test]
fn test_codesign_unsigned_override_value_requires_exactly_one() {
    assert!(unsigned_override_value_enabled(Some("1")));
    assert!(!unsigned_override_value_enabled(Some("0")));
    assert!(!unsigned_override_value_enabled(Some("true")));
    assert!(!unsigned_override_value_enabled(None));
}

#[test]
fn test_codesign_ffi_uses_getuid_not_geteuid_and_gates_the_override() {
    // Arrange
    let ffi_source = include_str!("../ffi.rs");
    let codesign_source = include_str!("../codesign.rs");

    // Assert
    assert!(ffi_source.contains("libc::getuid()"));
    assert!(!ffi_source.contains("libc::geteuid"));
    assert!(
        codesign_source.contains("#[cfg(any(feature = \"dev-allow-unsigned\", debug_assertions))]")
    );
    assert!(
        codesign_source
            .contains("#[cfg(not(any(feature = \"dev-allow-unsigned\", debug_assertions)))]")
    );
    assert!(
        codesign_source
            .contains("const UNSIGNED_OVERRIDE_ENV: &str = \"ANTON_CU_ALLOW_UNSIGNED_PEERS\";")
    );
}

#[test]
fn test_codesign_features_are_off_by_default_and_forwarded() {
    // Arrange
    let macos_manifest = include_str!("../../Cargo.toml");
    let service_manifest = include_str!("../../../cu-service/Cargo.toml");

    // Assert
    assert!(macos_manifest.contains("dev-allow-unsigned = []"));
    assert!(!macos_manifest.contains("default = [\"dev-allow-unsigned\"]"));
    assert!(service_manifest.contains("dev-allow-unsigned = [\"cu-macos/dev-allow-unsigned\"]"));
}

mod uds {
    use super::*;

    #[test]
    fn uds24_peer_policy_env() {
        let policy = policy_from(&[
            (ALLOWED_TEAM_IDS_ENV, " xyxzzt45g4, OTHER ;third"),
            (
                ALLOWED_BUNDLE_IDS_ENV,
                "io.github.mbuckaway.anton-cu;Com.Example.Agent",
            ),
            (DESIGNATED_REQUIREMENT_ENV, "  identifier \"anton-cu\"  "),
            (REQUIRE_PEER_TOKEN_ENV, "on"),
        ]);
        assert_eq!(
            policy.allowed_team_ids,
            BTreeSet::from([
                "XYXZZT45G4".to_owned(),
                "OTHER".to_owned(),
                "THIRD".to_owned(),
            ])
        );
        assert_eq!(
            policy.allowed_bundle_ids,
            BTreeSet::from([
                "io.github.mbuckaway.anton-cu".to_owned(),
                "Com.Example.Agent".to_owned(),
            ])
        );
        assert_eq!(
            policy.designated_requirement.as_deref(),
            Some("identifier \"anton-cu\"")
        );
        assert!(policy.require_peer_token);
        assert!(explicit_require_for("1"));
        assert!(explicit_require_for("true"));
        assert!(explicit_require_for("yes"));
        assert!(explicit_require_for("on"));
        assert!(!explicit_require_for("off"));
    }
}

#[test]
fn test_codesign_evaluate_bundle_only_policy_matches_identity_bundle() {
    // Arrange
    let policy = PeerPolicy {
        allowed_team_ids: BTreeSet::new(),
        allowed_bundle_ids: BTreeSet::from(["com.example.app".to_owned()]),
        designated_requirement: None,
        require_peer_token: false,
    };
    let identity = PeerIdentity::new(None, Some("com.example.app".to_owned()), None);

    // Act
    let tier = evaluate(&identity, &policy);

    // Assert
    assert_eq!(tier, Some(PeerTier::Admin));
}

#[test]
fn test_codesign_accepts_constrained_identity_without_team_and_override_is_tool() {
    // Arrange
    let peer_uid = |_fd| Some(501);
    let current_uid = || 501;
    let audit_token = |_fd| Some(token());
    let identity = |_token: &AuditToken| {
        Some(PeerIdentity::new(
            None,
            Some("com.example.other".to_owned()),
            None,
        ))
    };
    let probe = PeerProbe {
        peer_uid: &peer_uid,
        current_uid: &current_uid,
        audit_token: &audit_token,
        identity: &identity,
        allow_unsigned: true,
    };

    // Act
    let verdict = accepts_with(3, &PeerPolicy::app_identity(), &probe);

    // Assert
    assert_eq!(verdict, PeerVerdict::Accepted(PeerTier::Tool));
}

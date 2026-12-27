// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the re-identity verdict.

use crate::permissions::PermissionValues;

use super::{ReidentityVerdict, classify};

fn values(accessibility: bool, screen_recording: bool) -> PermissionValues {
    PermissionValues {
        accessibility,
        screen_recording,
    }
}

#[test]
fn test_reidentity_classify_pass_when_granted_harness_holds_both_and_resigned_copy_holds_none() {
    let verdict = classify(values(true, true), values(false, false));

    assert_eq!(verdict, ReidentityVerdict::Pass);
}

#[test]
fn test_reidentity_classify_host_grant_missing_when_granted_harness_lacks_accessibility() {
    let verdict = classify(values(false, true), values(false, false));

    assert_eq!(verdict, ReidentityVerdict::HostGrantMissing);
}

#[test]
fn test_reidentity_classify_host_grant_missing_when_granted_harness_lacks_screen_recording() {
    let verdict = classify(values(true, false), values(false, false));

    assert_eq!(verdict, ReidentityVerdict::HostGrantMissing);
}

#[test]
fn test_reidentity_classify_host_grant_missing_wins_over_resigned_inheritance() {
    let verdict = classify(values(false, false), values(true, true));

    assert_eq!(verdict, ReidentityVerdict::HostGrantMissing);
}

#[test]
fn test_reidentity_classify_fail_when_resigned_copy_inherits_accessibility() {
    let verdict = classify(values(true, true), values(true, false));

    assert_eq!(verdict, ReidentityVerdict::Fail);
}

#[test]
fn test_reidentity_classify_fail_when_resigned_copy_inherits_screen_recording() {
    let verdict = classify(values(true, true), values(false, true));

    assert_eq!(verdict, ReidentityVerdict::Fail);
}

#[test]
fn test_reidentity_classify_fail_when_resigned_copy_inherits_both() {
    let verdict = classify(values(true, true), values(true, true));

    assert_eq!(verdict, ReidentityVerdict::Fail);
}

#[test]
fn test_reidentity_verdict_tokens_and_labels() {
    assert_eq!(ReidentityVerdict::Pass.token(), "PASS");
    assert_eq!(
        ReidentityVerdict::HostGrantMissing.token(),
        "HOST_GRANT_MISSING"
    );
    assert_eq!(ReidentityVerdict::Fail.token(), "FAIL");
    assert_eq!(ReidentityVerdict::Pass.label(), "PASS");
    assert_eq!(
        ReidentityVerdict::HostGrantMissing.label(),
        "HOST GRANT MISSING"
    );
    assert_eq!(ReidentityVerdict::Fail.label(), "FAIL");
}

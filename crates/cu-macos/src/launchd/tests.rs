// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the launch agent identity, status/error mapping and seam (RT69).

use super::{
    LAUNCH_AGENT_ARGV0, LAUNCH_AGENT_ARGV1, LAUNCH_AGENT_ASSOCIATED_BUNDLE,
    LAUNCH_AGENT_BUNDLE_PROGRAM, LAUNCH_AGENT_LABEL, LAUNCH_AGENT_PLIST_NAME, LaunchAgent,
    LaunchAgentError, LaunchAgentState, MockLaunchAgentBackend, SM_ERROR_AUTHORIZATION_FAILURE,
    SM_ERROR_INVALID_PLIST, SM_ERROR_INVALID_SIGNATURE, SM_ERROR_JOB_PLIST_NOT_FOUND,
    SM_ERROR_LAUNCH_DENIED_BY_USER, SM_ERROR_TOOL_NOT_VALID, SM_STATUS_ENABLED,
    SM_STATUS_NOT_FOUND, SM_STATUS_NOT_REGISTERED, SM_STATUS_REQUIRES_APPROVAL, map_error_code,
    map_outcome, map_status,
};
use crate::ffi::SmAgentOutcome;

#[test]
fn test_launchd_constants_match_identity_contract() {
    // Arrange and Act
    let plist_name = format!("{LAUNCH_AGENT_LABEL}.plist");

    // Assert
    assert_eq!(LAUNCH_AGENT_LABEL, "io.github.mbuckaway.anton-cu.service");
    assert_eq!(LAUNCH_AGENT_ARGV0, "anton-cu");
    assert_eq!(LAUNCH_AGENT_ARGV1, "service");
    assert_eq!(
        LAUNCH_AGENT_ASSOCIATED_BUNDLE,
        "io.github.mbuckaway.anton-cu"
    );
    assert_eq!(LAUNCH_AGENT_PLIST_NAME, plist_name);
}

#[test]
fn test_launchd_bundle_program_constant_matches_bundle_relative_path() {
    // Arrange and Act
    let expected = "Contents/MacOS/anton-cu";

    // Assert
    assert_eq!(LAUNCH_AGENT_BUNDLE_PROGRAM, expected);
}

#[test]
fn test_launchd_bundled_plist_bundle_program_matches_bundle_relative_path()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: read the bundled launch-agent plist from the repository.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("apps/AntonCU/Resources/LaunchAgents")
        .join(LAUNCH_AGENT_PLIST_NAME);
    let plist = std::fs::read_to_string(&path)?;
    let compact: String = plist
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect();
    let bundle_program =
        format!("<key>BundleProgram</key><string>{LAUNCH_AGENT_BUNDLE_PROGRAM}</string>");

    // Act
    let contains_bundle_program = compact.contains(&bundle_program);

    // Assert
    assert_eq!(LAUNCH_AGENT_BUNDLE_PROGRAM, "Contents/MacOS/anton-cu");
    assert!(
        contains_bundle_program,
        "the bundled plist does not set BundleProgram to {LAUNCH_AGENT_BUNDLE_PROGRAM}"
    );
    Ok(())
}

#[test]
fn test_launchd_map_status_not_registered_returns_not_registered() {
    // Arrange
    let raw = SM_STATUS_NOT_REGISTERED;

    // Act
    let state = map_status(raw);

    // Assert
    assert_eq!(state, Ok(LaunchAgentState::NotRegistered));
}

#[test]
fn test_launchd_map_status_enabled_returns_registered() {
    // Arrange
    let raw = SM_STATUS_ENABLED;

    // Act
    let state = map_status(raw);

    // Assert
    assert_eq!(state, Ok(LaunchAgentState::Registered));
}

#[test]
fn test_launchd_map_status_requires_approval_returns_registered() {
    // Arrange
    let raw = SM_STATUS_REQUIRES_APPROVAL;

    // Act
    let state = map_status(raw);

    // Assert
    assert_eq!(state, Ok(LaunchAgentState::Registered));
}

#[test]
fn test_launchd_map_status_not_found_returns_not_registered() {
    // Arrange: macOS 27.4 reports SMAppServiceStatusNotFound (3) for a never-registered agent.
    let raw = SM_STATUS_NOT_FOUND;

    // Act
    let state = map_status(raw);

    // Assert
    assert_eq!(SM_STATUS_NOT_FOUND, 3);
    assert_eq!(state, Ok(LaunchAgentState::NotRegistered));
}

#[test]
fn test_launchd_map_status_macos27_sequence_returns_registerable_states() {
    // Arrange: the probe sequence is 3 (fresh) -> register -> 1 (enabled) -> unregister -> 0.
    let raw_statuses = [
        SM_STATUS_NOT_FOUND,
        SM_STATUS_ENABLED,
        SM_STATUS_NOT_REGISTERED,
    ];

    // Act
    let states: Vec<Result<LaunchAgentState, LaunchAgentError>> =
        raw_statuses.into_iter().map(map_status).collect();

    // Assert
    assert_eq!(
        states,
        vec![
            Ok(LaunchAgentState::NotRegistered),
            Ok(LaunchAgentState::Registered),
            Ok(LaunchAgentState::NotRegistered),
        ]
    );
}

#[test]
fn test_launchd_map_status_out_of_range_returns_launchd_failure() {
    // Arrange
    let raw = 4_isize;

    // Act
    let state = map_status(raw);

    // Assert
    assert_eq!(state, Err(LaunchAgentError::LaunchdFailure));
}

#[test]
fn test_launchd_map_status_negative_returns_launchd_failure() {
    // Arrange
    let raw = -1_isize;

    // Act
    let state = map_status(raw);

    // Assert
    assert_eq!(state, Err(LaunchAgentError::LaunchdFailure));
}

#[test]
fn test_launchd_map_error_invalid_signature_returns_not_allowed() {
    // Arrange
    let code = SM_ERROR_INVALID_SIGNATURE;

    // Act
    let error = map_error_code(code);

    // Assert
    assert_eq!(error, LaunchAgentError::NotAllowed);
}

#[test]
fn test_launchd_map_error_authorization_failure_returns_not_allowed() {
    // Arrange
    let code = SM_ERROR_AUTHORIZATION_FAILURE;

    // Act
    let error = map_error_code(code);

    // Assert
    assert_eq!(error, LaunchAgentError::NotAllowed);
}

#[test]
fn test_launchd_map_error_tool_not_valid_returns_not_allowed() {
    // Arrange
    let code = SM_ERROR_TOOL_NOT_VALID;

    // Act
    let error = map_error_code(code);

    // Assert
    assert_eq!(error, LaunchAgentError::NotAllowed);
}

#[test]
fn test_launchd_map_error_job_plist_not_found_returns_not_allowed() {
    // Arrange
    let code = SM_ERROR_JOB_PLIST_NOT_FOUND;

    // Act
    let error = map_error_code(code);

    // Assert
    assert_eq!(error, LaunchAgentError::NotAllowed);
}

#[test]
fn test_launchd_map_error_invalid_plist_returns_not_allowed() {
    // Arrange
    let code = SM_ERROR_INVALID_PLIST;

    // Act
    let error = map_error_code(code);

    // Assert
    assert_eq!(error, LaunchAgentError::NotAllowed);
}

#[test]
fn test_launchd_map_error_launch_denied_by_user_returns_not_allowed() {
    // Arrange
    let code = SM_ERROR_LAUNCH_DENIED_BY_USER;

    // Act
    let error = map_error_code(code);

    // Assert
    assert_eq!(error, LaunchAgentError::NotAllowed);
}

#[test]
fn test_launchd_map_error_unknown_code_returns_launchd_failure() {
    // Arrange
    let code = 0_isize;

    // Act
    let error = map_error_code(code);

    // Assert
    assert_eq!(error, LaunchAgentError::LaunchdFailure);
}

#[test]
fn test_launchd_map_outcome_success_returns_ok() {
    // Arrange
    let outcome = SmAgentOutcome::Success;

    // Act
    let result = map_outcome(outcome);

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn test_launchd_map_outcome_refusal_code_returns_not_allowed() {
    // Arrange
    let outcome = SmAgentOutcome::ErrorCode(SM_ERROR_LAUNCH_DENIED_BY_USER);

    // Act
    let result = map_outcome(outcome);

    // Assert
    assert_eq!(result, Err(LaunchAgentError::NotAllowed));
}

#[test]
fn test_launchd_map_outcome_failure_code_returns_launchd_failure() {
    // Arrange: kSMErrorInternalFailure is code 2 and falls through to the failure arm.
    let outcome = SmAgentOutcome::ErrorCode(2);

    // Act
    let result = map_outcome(outcome);

    // Assert
    assert_eq!(result, Err(LaunchAgentError::LaunchdFailure));
}

#[test]
fn test_launchd_map_outcome_unavailable_returns_launchd_failure() {
    // Arrange
    let outcome = SmAgentOutcome::Unavailable;

    // Act
    let result = map_outcome(outcome);

    // Assert
    assert_eq!(result, Err(LaunchAgentError::LaunchdFailure));
}

#[test]
fn test_launchd_with_backend_register_success_returns_ok() {
    // Arrange
    let mut backend = MockLaunchAgentBackend::new();
    backend
        .expect_register()
        .with()
        .times(1)
        .returning(|| Ok(()));
    let agent = LaunchAgent::with_backend(Box::new(backend));

    // Act
    let result = agent.register();

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn test_launchd_with_backend_register_refused_returns_not_allowed() {
    // Arrange
    let mut backend = MockLaunchAgentBackend::new();
    backend
        .expect_register()
        .with()
        .times(1)
        .returning(|| Err(LaunchAgentError::NotAllowed));
    let agent = LaunchAgent::with_backend(Box::new(backend));

    // Act
    let result = agent.register();

    // Assert
    assert_eq!(result, Err(LaunchAgentError::NotAllowed));
}

#[test]
fn test_launchd_with_backend_register_launchd_failure_returns_launchd_failure() {
    // Arrange
    let mut backend = MockLaunchAgentBackend::new();
    backend
        .expect_register()
        .with()
        .times(1)
        .returning(|| Err(LaunchAgentError::LaunchdFailure));
    let agent = LaunchAgent::with_backend(Box::new(backend));

    // Act
    let result = agent.register();

    // Assert
    assert_eq!(result, Err(LaunchAgentError::LaunchdFailure));
}

#[test]
fn test_launchd_with_backend_unregister_success_returns_ok() {
    // Arrange
    let mut backend = MockLaunchAgentBackend::new();
    backend
        .expect_unregister()
        .with()
        .times(1)
        .returning(|| Ok(()));
    let agent = LaunchAgent::with_backend(Box::new(backend));

    // Act
    let result = agent.unregister();

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn test_launchd_with_backend_unregister_refused_returns_not_allowed() {
    // Arrange
    let mut backend = MockLaunchAgentBackend::new();
    backend
        .expect_unregister()
        .with()
        .times(1)
        .returning(|| Err(LaunchAgentError::NotAllowed));
    let agent = LaunchAgent::with_backend(Box::new(backend));

    // Act
    let result = agent.unregister();

    // Assert
    assert_eq!(result, Err(LaunchAgentError::NotAllowed));
}

#[test]
fn test_launchd_with_backend_status_registered_returns_registered() {
    // Arrange
    let mut backend = MockLaunchAgentBackend::new();
    backend
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::Registered));
    let agent = LaunchAgent::with_backend(Box::new(backend));

    // Act
    let state = agent.status();

    // Assert
    assert_eq!(state, Ok(LaunchAgentState::Registered));
}

#[test]
fn test_launchd_with_backend_status_not_registered_returns_not_registered() {
    // Arrange
    let mut backend = MockLaunchAgentBackend::new();
    backend
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::NotRegistered));
    let agent = LaunchAgent::with_backend(Box::new(backend));

    // Act
    let state = agent.status();

    // Assert
    assert_eq!(state, Ok(LaunchAgentState::NotRegistered));
}

#[test]
fn test_launchd_with_backend_status_failure_returns_launchd_failure() {
    // Arrange
    let mut backend = MockLaunchAgentBackend::new();
    backend
        .expect_status()
        .with()
        .times(1)
        .returning(|| Err(LaunchAgentError::LaunchdFailure));
    let agent = LaunchAgent::with_backend(Box::new(backend));

    // Act
    let state = agent.status();

    // Assert
    assert_eq!(state, Err(LaunchAgentError::LaunchdFailure));
}

#[test]
fn test_launchd_system_constructs_agent() {
    // Arrange
    let expected = "LaunchAgent { .. }";

    // Act
    let agent = LaunchAgent::system();

    // Assert
    assert_eq!(format!("{agent:?}"), expected);
}

#[test]
fn test_launchd_error_display_not_allowed() {
    // Arrange
    let error = LaunchAgentError::NotAllowed;

    // Act
    let text = error.to_string();

    // Assert
    assert_eq!(text, "launch agent is not allowed");
}

#[test]
fn test_launchd_error_display_launchd_failure() {
    // Arrange
    let error = LaunchAgentError::LaunchdFailure;

    // Act
    let text = error.to_string();

    // Assert
    assert_eq!(text, "launchd request failed");
}

#[test]
fn test_launchd_error_is_std_error() {
    // Arrange
    let error: Box<dyn std::error::Error> = Box::new(LaunchAgentError::LaunchdFailure);

    // Act
    let text = error.to_string();

    // Assert
    assert_eq!(text, "launchd request failed");
}

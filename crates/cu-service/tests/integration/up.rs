// SPDX-License-Identifier: LicenseRef-Proprietary

//! RT69 launch agent identity and registration tests.
//!
//! `up08_launch_agent_identity` asserts the six plist facts from the in-repo
//! plist (OPEN-1): `Label`, `ProgramArguments`, `RunAtLoad = true`,
//! `ProcessType = Interactive`, `AssociatedBundleIdentifiers` and the absence
//! of `MachServices`. The launch agent seam tests assert the typed error paths.

use std::path::{Path, PathBuf};

use cu_macos::launchd::{
    LAUNCH_AGENT_ARGV0, LAUNCH_AGENT_ARGV1, LAUNCH_AGENT_ASSOCIATED_BUNDLE, LAUNCH_AGENT_LABEL,
    LaunchAgent, LaunchAgentError, LaunchAgentState,
};

/// The OPEN-1 in-repo launch-agent plist path relative to the repository root.
const LAUNCH_AGENT_PLIST: &str =
    "apps/AntonCU/Resources/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist";

mod launch_agent_double {
    use cu_macos::launchd::{LaunchAgentError, LaunchAgentState};

    mockall::mock! {
        pub LaunchAgentBackend {}
        impl cu_macos::launchd::LaunchAgentBackend for LaunchAgentBackend {
            fn register(&self) -> Result<(), LaunchAgentError>;
            fn unregister(&self) -> Result<(), LaunchAgentError>;
            fn status(&self) -> Result<LaunchAgentState, LaunchAgentError>;
        }
    }
}

use launch_agent_double::MockLaunchAgentBackend;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn read_launch_agent_plist() -> Result<String, Box<dyn std::error::Error>> {
    let path = repo_root().join(LAUNCH_AGENT_PLIST);
    Ok(std::fs::read_to_string(path)?)
}

fn compact_xml(plist: &str) -> String {
    plist
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect()
}

#[test]
fn up08_launch_agent_identity() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: read the in-repo plist and build the exact key/value fragments.
    let plist = read_launch_agent_plist()?;
    let compact = compact_xml(&plist);
    let label = format!("<key>Label</key><string>{LAUNCH_AGENT_LABEL}</string>");
    let argv = format!(
        "<key>ProgramArguments</key><array><string>{LAUNCH_AGENT_ARGV0}</string><string>{LAUNCH_AGENT_ARGV1}</string></array>"
    );
    let bundle = format!(
        "<key>AssociatedBundleIdentifiers</key><array><string>{LAUNCH_AGENT_ASSOCIATED_BUNDLE}</string></array>"
    );

    // Act and assert: the six frozen plist facts and the frozen constant values.
    assert_eq!(LAUNCH_AGENT_LABEL, "io.github.mbuckaway.anton-cu.service");
    assert_eq!(LAUNCH_AGENT_ARGV0, "anton-cu");
    assert_eq!(LAUNCH_AGENT_ARGV1, "service");
    assert_eq!(
        LAUNCH_AGENT_ASSOCIATED_BUNDLE,
        "io.github.mbuckaway.anton-cu"
    );
    assert!(compact.contains(&label), "Label key/value pair is missing");
    assert!(
        compact.contains(&argv),
        "ProgramArguments key/value pair is missing"
    );
    assert!(
        compact.contains("<key>RunAtLoad</key><true/>"),
        "RunAtLoad = true is missing"
    );
    assert!(
        compact.contains("<key>ProcessType</key><string>Interactive</string>"),
        "ProcessType = Interactive is missing"
    );
    assert!(
        compact.contains(&bundle),
        "AssociatedBundleIdentifiers key/value pair is missing"
    );
    assert!(
        !plist.contains("MachServices"),
        "MachServices must not appear in the plist"
    );
    Ok(())
}

#[test]
fn launch_agent_failed_registration_returns_not_allowed() {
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
fn launch_agent_status_after_failed_registration_reports_launchd_failure() {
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
fn launch_agent_register_success_returns_ok() {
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
fn launch_agent_status_registered_reports_registered() {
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

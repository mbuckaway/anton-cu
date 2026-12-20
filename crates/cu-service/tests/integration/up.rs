// SPDX-License-Identifier: LicenseRef-Proprietary

//! RT69 launch agent identity and registration tests.
//!
//! `up08_launch_agent_identity` asserts the six plist facts from the in-repo
//! plist (OPEN-1): `Label`, `ProgramArguments`, `RunAtLoad = true`,
//! `ProcessType = Interactive`, `AssociatedBundleIdentifiers` and the absence
//! of `MachServices`. The launch agent seam tests assert the typed error paths.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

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

/// The bounded wait for the service socket and process exit.
const WAIT_TIMEOUT: Duration = Duration::from_secs(30);

/// The poll interval for the bounded waits.
const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// The service start line.
const START_LINE: &str = "anton-cu runtime: listening on UDS\n";

/// Spawn `anton-cu service` on `root` with a piped stderr.
fn spawn_service(root: &Path) -> Result<Child, Box<dyn std::error::Error>> {
    Ok(Command::new(env!("CARGO_BIN_EXE_anton-cu"))
        .arg("service")
        .env("ANTON_CU_DATA_DIR", root)
        .env("ANTON_CU_ALLOW_UNSIGNED_PEERS", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?)
}

/// Wait up to [`WAIT_TIMEOUT`] for `path` to appear.
fn wait_for_socket(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let deadline = Instant::now() + WAIT_TIMEOUT;
    loop {
        if path.exists() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(std::io::Error::other(format!(
                "the runtime socket did not appear at {}",
                path.display()
            ))
            .into());
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

/// Wait up to [`WAIT_TIMEOUT`] for `child` to exit.
fn wait_for_exit(child: &mut Child) -> Result<ExitStatus, Box<dyn std::error::Error>> {
    let deadline = Instant::now() + WAIT_TIMEOUT;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            return Err(std::io::Error::other("the child process did not exit").into());
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

/// Send SIGTERM to `child` and wait for its exit status.
fn terminate(child: &mut Child) -> Result<ExitStatus, Box<dyn std::error::Error>> {
    let status = Command::new("kill")
        .arg("-TERM")
        .arg(child.id().to_string())
        .status()?;
    if !status.success() {
        return Err(std::io::Error::other("the kill command failed").into());
    }
    wait_for_exit(child)
}

/// Read one line from the child stderr pipe.
fn read_stderr_line(stderr: Option<ChildStderr>) -> Result<String, Box<dyn std::error::Error>> {
    let stderr = stderr.ok_or_else(|| std::io::Error::other("the child has no stderr"))?;
    let mut reader = BufReader::new(stderr);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    Ok(line)
}

#[test]
fn single_instance_lock() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: one service on a temporary data directory.
    let root = tempfile::TempDir::new()?;
    let socket = root.path().join("runtime.sock");
    let mut first = spawn_service(root.path())?;
    wait_for_socket(&socket)?;

    // Act: a second instance on the same data directory is refused.
    let mut second = spawn_service(root.path())?;
    let second_status = wait_for_exit(&mut second)?;
    let second_stderr = read_stderr_line(second.stderr.take())?;

    // Assert: the refusal is non-zero, clear and leaves the first running.
    assert_eq!(second_status.code(), Some(1));
    assert!(
        second_stderr.contains("already running"),
        "the refusal names the running instance: {second_stderr:?}"
    );
    let first_status = first.try_wait()?.map(|status| status.code());
    assert_eq!(first_status, None);
    assert!(socket.exists(), "the first service keeps its socket");

    // Act: terminate the first service gracefully.
    let first_status = terminate(&mut first)?;
    let first_stderr = read_stderr_line(first.stderr.take())?;

    // Assert: the signal exits cleanly, removes the socket and releases the lock.
    assert_eq!(first_status.code(), Some(0));
    assert_eq!(first_stderr, START_LINE);
    assert!(!socket.exists(), "shutdown removes the socket path");
    let mut restarted = spawn_service(root.path())?;
    wait_for_socket(&socket)?;
    let start_line = read_stderr_line(restarted.stderr.take())?;
    assert_eq!(start_line, START_LINE);
    let restarted_status = terminate(&mut restarted)?;
    assert_eq!(restarted_status.code(), Some(0));
    assert!(!socket.exists(), "shutdown removes the socket path");
    Ok(())
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! RT69 launch agent identity and registration tests.
//!
//! `up08_launch_agent_identity` asserts the six plist facts from the in-repo
//! plist (OPEN-1): `Label`, `ProgramArguments`, `RunAtLoad = true`,
//! `ProcessType = Interactive`, `AssociatedBundleIdentifiers` and the absence
//! of `MachServices`. The launch agent seam tests assert the typed error paths.

use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

use cu_core::paths::InstallPaths;
use cu_macos::launchd::{
    LAUNCH_AGENT_ARGV0, LAUNCH_AGENT_ARGV1, LAUNCH_AGENT_ASSOCIATED_BUNDLE, LAUNCH_AGENT_LABEL,
    LaunchAgent, LaunchAgentError, LaunchAgentState,
};
use cu_service::bootstrap::{
    BootstrapError, BootstrapReport, UninstallReport, bootstrap, uninstall,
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

/// Return the permission bits of `path`.
fn mode_of(path: &Path) -> Result<u32, Box<dyn std::error::Error>> {
    let metadata = std::fs::metadata(path)?;
    Ok(metadata.permissions().mode() & 0o777)
}

/// The bytes, mode and modification time of a sentinel file.
#[derive(Debug, PartialEq, Eq)]
struct SentinelSnapshot {
    bytes: Vec<u8>,
    mode: u32,
    modified: SystemTime,
}

/// Capture the bytes, mode and modification time of `path`.
fn sentinel_snapshot(path: &Path) -> Result<SentinelSnapshot, Box<dyn std::error::Error>> {
    let metadata = std::fs::metadata(path)?;
    Ok(SentinelSnapshot {
        bytes: std::fs::read(path)?,
        mode: metadata.permissions().mode() & 0o777,
        modified: metadata.modified()?,
    })
}

/// Return the sorted entry names of `directory`.
fn directory_entries(
    directory: &Path,
) -> Result<Vec<std::ffi::OsString>, Box<dyn std::error::Error>> {
    let mut names: Vec<_> = std::fs::read_dir(directory)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<Result<Vec<_>, _>>()?;
    names.sort();
    Ok(names)
}

/// Write the fake KimiCU sentinel under a temporary HOME and return its path.
fn write_kimicu_sentinel(home: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let directory = home
        .join("Library")
        .join("Application Support")
        .join("KimiCU");
    std::fs::create_dir_all(&directory)?;
    let path = directory.join("sentinel.json");
    std::fs::write(&path, b"{\"kimi\":true}")?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    Ok(path)
}

/// Create the recording sentinel under `root` and return its path.
fn write_recording_sentinel(root: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let recording = root
        .join("recordings")
        .join("session-1")
        .join("session.json");
    let parent = recording
        .parent()
        .ok_or_else(|| std::io::Error::other("the recording has no parent"))?;
    std::fs::create_dir_all(parent)?;
    std::fs::write(&recording, b"{\"session\":1}")?;
    Ok(recording)
}

#[test]
fn install_uninstall_bootstrap() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a temporary HOME with a fake KimiCU sentinel and no Anton-CU state.
    let home = tempfile::TempDir::new()?;
    let paths = InstallPaths::resolve(|_| None, home.path());
    let root = paths.state_root().to_path_buf();
    let kimicu_sentinel = write_kimicu_sentinel(home.path())?;
    let before_snapshot = sentinel_snapshot(&kimicu_sentinel)?;

    let status_calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&status_calls);
    let mut backend = MockLaunchAgentBackend::new();
    backend.expect_status().with().times(4).returning(move || {
        match counter.fetch_add(1, Ordering::SeqCst) {
            0 => Ok(LaunchAgentState::NotRegistered),
            _ => Ok(LaunchAgentState::Registered),
        }
    });
    backend
        .expect_register()
        .with()
        .times(1)
        .returning(|| Ok(()));
    backend
        .expect_unregister()
        .with()
        .times(1)
        .returning(|| Ok(()));
    let agent = LaunchAgent::with_backend(Box::new(backend));

    // Act: the first bootstrap on an empty state root.
    let first = bootstrap(&paths, &agent);

    // Assert: bootstrap creates the state files with the frozen modes and registers the agent.
    assert_eq!(
        first,
        Ok(BootstrapReport {
            created_root: true,
            created_token: true,
            created_approval: true,
            registered_agent: true,
        })
    );
    assert_eq!(mode_of(&root)?, 0o700);
    let token = std::fs::read(paths.runtime_token())?;
    assert_eq!(mode_of(&paths.runtime_token())?, 0o600);
    assert_eq!(token.len(), 36);
    assert!(cu_core::uds::is_uuid(&String::from_utf8(token.clone())?));
    let approval = std::fs::read(paths.runtime_approval())?;
    assert_eq!(mode_of(&paths.runtime_approval())?, 0o600);
    assert_eq!(approval.len(), 36);
    assert!(cu_core::uds::is_uuid(&String::from_utf8(approval.clone())?));
    assert_ne!(approval, token);
    assert_eq!(agent.status(), Ok(LaunchAgentState::Registered));

    // Act: a second bootstrap with the agent already registered.
    let second = bootstrap(&paths, &agent);

    // Assert: it keeps the existing state and does not register the agent again.
    assert_eq!(
        second,
        Ok(BootstrapReport {
            created_root: false,
            created_token: false,
            created_approval: false,
            registered_agent: false,
        })
    );
    assert_eq!(std::fs::read(paths.runtime_token())?, token);
    assert_eq!(std::fs::read(paths.runtime_approval())?, approval);

    // Arrange: a recording sentinel the uninstall must keep.
    let recording = write_recording_sentinel(&root)?;

    // Act: uninstall the registered agent.
    let removed = uninstall(&paths, &agent);

    // Assert: only the agent is unregistered; recordings, state files and KimiCU survive.
    assert_eq!(
        removed,
        Ok(UninstallReport {
            unregistered_agent: true,
            recordings_retained: true,
        })
    );
    assert_eq!(std::fs::read(&recording)?, b"{\"session\":1}");
    assert_eq!(std::fs::read(paths.runtime_token())?, token);
    assert_eq!(std::fs::read(paths.runtime_approval())?, approval);
    assert_eq!(mode_of(&root)?, 0o700);
    assert_eq!(sentinel_snapshot(&kimicu_sentinel)?, before_snapshot);
    Ok(())
}

#[test]
fn install_uninstall_bootstrap_registration_failure_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a temporary HOME and an agent whose registration ServiceManagement refuses.
    let home = tempfile::TempDir::new()?;
    let paths = InstallPaths::resolve(|_| None, home.path());
    let mut backend = MockLaunchAgentBackend::new();
    backend
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::NotRegistered));
    backend
        .expect_register()
        .with()
        .times(1)
        .returning(|| Err(LaunchAgentError::NotAllowed));
    let agent = LaunchAgent::with_backend(Box::new(backend));

    // Act
    let result = bootstrap(&paths, &agent);

    // Assert
    assert_eq!(
        result,
        Err(BootstrapError::LaunchAgent(LaunchAgentError::NotAllowed))
    );
    Ok(())
}

#[test]
fn install_uninstall_bootstrap_not_registered_skips_unregister()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a temporary root with a recording sentinel and an unregistered agent.
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let recording = write_recording_sentinel(root.path())?;
    let mut backend = MockLaunchAgentBackend::new();
    backend
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::NotRegistered));
    backend
        .expect_unregister()
        .with()
        .times(0)
        .returning(|| Ok(()));
    let agent = LaunchAgent::with_backend(Box::new(backend));

    // Act
    let result = uninstall(&paths, &agent);

    // Assert
    assert_eq!(
        result,
        Ok(UninstallReport {
            unregistered_agent: false,
            recordings_retained: true,
        })
    );
    assert_eq!(std::fs::read(&recording)?, b"{\"session\":1}");
    Ok(())
}

#[test]
fn install_uninstall_bootstrap_keeps_paths_disjoint_from_kimicu()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a temporary HOME with a fake KimiCU directory and sentinel.
    let home = tempfile::TempDir::new()?;
    let app_support = home.path().join("Library").join("Application Support");
    let kimicu_root = app_support.join("KimiCU");
    let kimicu_sentinel = write_kimicu_sentinel(home.path())?;
    let before_snapshot = sentinel_snapshot(&kimicu_sentinel)?;
    let before_entries = directory_entries(&kimicu_root)?;
    let paths = InstallPaths::resolve(|_| None, home.path());
    let expected_root = app_support.join("AntonCU");

    // Arrange: an injected agent for the bootstrap and uninstall calls.
    let mut backend = MockLaunchAgentBackend::new();
    backend
        .expect_status()
        .with()
        .times(2)
        .returning(|| Ok(LaunchAgentState::NotRegistered));
    backend
        .expect_register()
        .with()
        .times(1)
        .returning(|| Ok(()));
    backend
        .expect_unregister()
        .with()
        .times(0)
        .returning(|| Ok(()));
    let agent = LaunchAgent::with_backend(Box::new(backend));

    // Act: bootstrap the Anton-CU state, then uninstall the agent.
    bootstrap(&paths, &agent)?;
    let removed = uninstall(&paths, &agent)?;

    // Assert: every Anton-CU path sits under AntonCU/ and none touches KimiCU/.
    assert_eq!(paths.state_root(), expected_root);
    assert_ne!(expected_root, kimicu_root);
    assert!(!paths.state_root().starts_with(&kimicu_root));
    assert!(paths.runtime_socket().starts_with(&expected_root));
    assert!(!paths.runtime_socket().starts_with(&kimicu_root));
    assert!(paths.runtime_token().starts_with(&expected_root));
    assert!(!paths.runtime_token().starts_with(&kimicu_root));
    assert!(paths.runtime_approval().starts_with(&expected_root));
    assert!(!paths.runtime_approval().starts_with(&kimicu_root));
    assert!(paths.runtime_lock().starts_with(&expected_root));
    assert!(!paths.runtime_lock().starts_with(&kimicu_root));
    assert!(paths.settings().starts_with(&expected_root));
    assert!(!paths.settings().starts_with(&kimicu_root));
    assert!(paths.desktop_access().starts_with(&expected_root));
    assert!(!paths.desktop_access().starts_with(&kimicu_root));
    assert!(expected_root.join("recordings").starts_with(&expected_root));
    assert!(!expected_root.join("recordings").starts_with(&kimicu_root));
    assert_eq!(
        removed,
        UninstallReport {
            unregistered_agent: false,
            recordings_retained: true,
        }
    );

    // Assert: no original recording is imported and the KimiCU tree stays untouched.
    assert!(!expected_root.join("recordings").exists());
    assert_eq!(sentinel_snapshot(&kimicu_sentinel)?, before_snapshot);
    assert_eq!(directory_entries(&kimicu_root)?, before_entries);
    Ok(())
}

#[test]
fn install_uninstall_bootstrap_bundle_expectations() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: read the build inputs for the drag-install and PKG expectations.
    let root = repo_root();
    let project = std::fs::read_to_string(root.join("apps/AntonCU/project.yml"))?;
    let release = std::fs::read_to_string(root.join("scripts/release-macos.sh"))?;

    // Assert: the app is a Dock-less arm64 application with the frozen bundle id.
    assert!(project.contains("type: application"));
    assert!(project.contains("LSUIElement: true"));
    assert!(project.contains("CFBundleIdentifier: io.github.mbuckaway.anton-cu"));
    assert!(project.contains("ARCHS: arm64"));

    // Assert: the release script asserts the bundle facts, checks arm64 and builds a PKG to /Applications.
    assert!(release.contains(
        "assert_plist_string \"$APP/Contents/Info.plist\" \"CFBundlePackageType\" \"APPL\""
    ));
    assert!(
        release
            .contains("assert_plist_string \"$APP/Contents/Info.plist\" \"LSUIElement\" \"true\"")
    );
    assert!(release.contains("lipo -archs"));
    assert!(release.contains("assert_arm64 \"$APP/Contents/MacOS/anton-cu\""));
    assert!(release.contains("assert_arm64 \"$APP/Contents/MacOS/AntonCU\""));
    assert!(release.contains("productbuild --component \"$APP\" /Applications"));
    assert!(!release.contains("--scripts"));

    // Assert: no app extension, launch daemon or privileged helper appears in either input.
    assert!(!project.contains(".appex"));
    assert!(!project.contains("LaunchDaemons"));
    assert!(!project.contains("PrivilegedHelperTools"));
    assert!(!release.contains(".appex"));
    assert!(!release.contains("LaunchDaemons"));
    assert!(!release.contains("PrivilegedHelperTools"));
    Ok(())
}

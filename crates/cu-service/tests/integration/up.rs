// SPDX-License-Identifier: MIT

//! RT69 launch agent identity and registration tests.
//!
//! `up08_launch_agent_identity` asserts the six plist facts from the in-repo
//! plist (OPEN-1): `Label`, `ProgramArguments`, `RunAtLoad = true`,
//! `ProcessType = Interactive`, `AssociatedBundleIdentifiers` and the absence
//! of `MachServices`. The launch agent seam tests assert the typed error paths.

use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

use cu_core::access::{
    DESKTOP_ACCESS_VERSION, DesktopAccessFile, SETTINGS_VERSION, SettingsFile, atomic_write_json,
    read_json_versioned,
};
use cu_core::clock::MockClock;
use cu_core::paths::{FILE_MODE, InstallPaths, ROOT_MODE};
use cu_core::update::UpdateError;
use cu_core::update::apply::{apply_prepared_update, backup_path_for};
use cu_core::update::check::{asset_url, signature_url};
use cu_core::update::env::UpdateEnv;
use cu_core::update::fake::{FakeLeasePlatform, FakeUpdatePlatform, UpdateEvent};
use cu_core::update::fence::{ACTIVITY_LEASE_FILE, LEASE_DIR, LeaseError, RecordingActivityLease};
use cu_core::update::state::{
    AutoUpgradeStatus, FileIdentity, RecoveryPhase, UPDATE_RECOVERY_FILE, UpdateRecoveryJournal,
    ensure_state_dir, read_auto_upgrade_status, read_recovery_journal, write_recovery_journal,
};
use cu_macos::launchd::{
    LAUNCH_AGENT_ARGV0, LAUNCH_AGENT_ARGV1, LAUNCH_AGENT_ASSOCIATED_BUNDLE,
    LAUNCH_AGENT_BUNDLE_PROGRAM, LAUNCH_AGENT_LABEL, LAUNCH_AGENT_PLIST_NAME, LaunchAgent,
    LaunchAgentError, LaunchAgentState,
};
use cu_service::admin::{AdminContext, PreviewStore, route_op};
use cu_service::bootstrap::{
    BootstrapError, BootstrapHook, BootstrapReport, UninstallReport, bootstrap, is_bundled_app,
    uninstall,
};
use cu_service::lifecycle::LifecycleHook;
use cu_service::update::{
    UpdateManager, UpdateOutcome, run_update_with_platform, update_result_json,
    validate_inherited_maintenance,
};
use serde_json::{Map, Value, json};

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
        compact.contains("<key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>"),
        "KeepAlive SuccessfulExit = false is missing (restart after abnormal exit, R-101)"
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
fn launchd_bundle_program() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: read the in-repo plist and build both exact key/value fragments.
    let plist = read_launch_agent_plist()?;
    let compact = compact_xml(&plist);
    let argv = format!(
        "<key>ProgramArguments</key><array><string>{LAUNCH_AGENT_ARGV0}</string><string>{LAUNCH_AGENT_ARGV1}</string></array>"
    );
    let bundle_program =
        format!("<key>BundleProgram</key><string>{LAUNCH_AGENT_BUNDLE_PROGRAM}</string>");

    // Act and assert: the plist carries the frozen argv and the bundle-relative program.
    assert_eq!(
        LAUNCH_AGENT_PLIST_NAME,
        "io.github.mbuckaway.anton-cu.service.plist"
    );
    assert_eq!(LAUNCH_AGENT_BUNDLE_PROGRAM, "Contents/MacOS/anton-cu");
    assert!(
        compact.contains(&argv),
        "ProgramArguments key/value pair is missing"
    );
    assert!(
        compact.contains(&bundle_program),
        "BundleProgram key/value pair is missing"
    );
    Ok(())
}

/// Create a fake bundled executable under `home` and return its path.
fn bundled_executable_under(home: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let macos = home
        .join("Applications")
        .join("AntonCU.app")
        .join("Contents")
        .join("MacOS");
    std::fs::create_dir_all(&macos)?;
    let executable = macos.join("anton-cu");
    std::fs::write(&executable, b"placeholder")?;
    Ok(executable)
}

/// Assert that the bundled-path hook creates the state and registers the agent.
fn assert_bundle_hook_registers_agent() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a temporary HOME with a fake app bundle and a mock launch agent.
    let home = tempfile::TempDir::new()?;
    let paths = InstallPaths::resolve(|_| None, home.path());
    let executable = bundled_executable_under(home.path())?;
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
        .returning(|| Ok(()));
    let agent = LaunchAgent::with_backend(Box::new(backend));
    let mut out = Vec::new();

    // Act: run the startup hook from the bundled executable path.
    {
        let mut hook =
            BootstrapHook::new(paths.clone(), agent, &mut out).with_executable(executable.clone());
        hook.on_startup();
    }

    // Assert: the hook created the state root, token and approval and registered the agent.
    assert!(is_bundled_app(&executable));
    assert_eq!(out, Vec::<u8>::new());
    assert_eq!(mode_of(paths.state_root())?, ROOT_MODE);
    let token = std::fs::read(paths.runtime_token())?;
    assert_eq!(mode_of(&paths.runtime_token())?, FILE_MODE);
    assert_eq!(token.len(), 36);
    assert!(cu_core::uds::is_uuid(&String::from_utf8(token)?));
    let approval = std::fs::read(paths.runtime_approval())?;
    assert_eq!(mode_of(&paths.runtime_approval())?, FILE_MODE);
    assert_eq!(approval.len(), 36);
    assert!(cu_core::uds::is_uuid(&String::from_utf8(approval)?));
    Ok(())
}

/// Assert that a non-bundled executable path returns early without registering.
fn assert_unbundled_hook_skips_registration() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a temporary HOME and a development binary path.
    let home = tempfile::TempDir::new()?;
    let paths = InstallPaths::resolve(|_| None, home.path());
    let executable = PathBuf::from("target/debug/anton-cu");
    let mut backend = MockLaunchAgentBackend::new();
    backend
        .expect_status()
        .with()
        .times(0)
        .returning(|| Ok(LaunchAgentState::NotRegistered));
    backend
        .expect_register()
        .with()
        .times(0)
        .returning(|| Ok(()));
    let agent = LaunchAgent::with_backend(Box::new(backend));
    let mut out = Vec::new();

    // Act: run the startup hook from the non-bundled path.
    {
        let mut hook =
            BootstrapHook::new(paths.clone(), agent, &mut out).with_executable(executable.clone());
        hook.on_startup();
    }

    // Assert: the hook skipped bootstrap and registration.
    assert!(!is_bundled_app(&executable));
    assert_eq!(out, Vec::<u8>::new());
    assert!(!paths.state_root().exists());
    Ok(())
}

/// Assert that the built binary runs `--version` from an app-shaped temp prefix.
fn assert_bundle_version_runs_from_temp_prefix() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: copy the built binary into a temporary app-shaped prefix.
    let prefix = tempfile::TempDir::new()?;
    let macos = prefix
        .path()
        .join("AntonCU.app")
        .join("Contents")
        .join("MacOS");
    std::fs::create_dir_all(&macos)?;
    let executable = macos.join("anton-cu");
    std::fs::copy(env!("CARGO_BIN_EXE_anton-cu"), &executable)?;
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755))?;

    // Act: run the copied binary with the version flag.
    let output = Command::new(&executable).arg("--version").output()?;

    // Assert: the copied binary runs and prints the package version.
    assert!(is_bundled_app(&executable));
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout)?,
        format!("{}\n", env!("CARGO_PKG_VERSION"))
    );
    Ok(())
}

#[test]
fn bundle_execution() -> Result<(), Box<dyn std::error::Error>> {
    assert_bundle_hook_registers_agent()?;
    assert_unbundled_hook_skips_registration()?;
    assert_bundle_version_runs_from_temp_prefix()?;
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

/// Wait up to `deadline` for `probe` to return `Some`.
fn wait_until<T>(
    deadline: Instant,
    mut probe: impl FnMut() -> Option<T>,
) -> Result<T, Box<dyn std::error::Error>> {
    loop {
        if let Some(value) = probe() {
            return Ok(value);
        }
        if Instant::now() >= deadline {
            return Err(std::io::Error::other("the bounded wait timed out").into());
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

/// Wait up to [`WAIT_TIMEOUT`] for `path` to appear.
fn wait_for_socket(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    wait_until(Instant::now() + WAIT_TIMEOUT, || {
        path.exists().then_some(())
    })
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

/// Assert that a second service on `root` is refused while the first stays alive.
fn assert_second_instance_refused(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: one service on the state root.
    let socket = root.join("runtime.sock");
    let mut first = ChildGuard::new(spawn_service(root)?);
    wait_for_socket(&socket)?;

    // Act: a second instance on the same data directory is refused.
    let mut second = spawn_service(root)?;
    let second_status = wait_for_exit(&mut second)?;
    let second_stderr = read_stderr_line(second.stderr.take())?;

    // Assert: the refusal is non-zero, clear and leaves the first running.
    assert_eq!(second_status.code(), Some(1));
    assert!(
        second_stderr.contains("already running"),
        "the refusal names the running instance: {second_stderr:?}"
    );
    assert_eq!(
        first.child_mut().try_wait()?.map(|status| status.code()),
        None
    );
    assert!(socket.exists(), "the first service keeps its socket");

    // Act: terminate the first service gracefully.
    let first_status = terminate(first.child_mut())?;

    // Assert: the signal exits cleanly and removes the socket.
    assert_eq!(first_status.code(), Some(0));
    assert!(!socket.exists(), "shutdown removes the socket path");
    Ok(())
}

#[test]
fn second_instance_refusal() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a temporary HOME whose bootstrap creates the state root.
    let home = short_temp_home()?;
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
        .returning(|| Ok(()));
    let agent = LaunchAgent::with_backend(Box::new(backend));
    let report = bootstrap(&paths, &agent)?;

    // Act and assert: the bootstrapped state root refuses a second service.
    assert_eq!(
        report,
        BootstrapReport {
            created_root: true,
            created_token: true,
            created_approval: true,
            registered_agent: true,
        }
    );
    assert_second_instance_refused(paths.state_root())
}

/// Return the permission bits of `path`.
fn mode_of(path: &Path) -> Result<u32, Box<dyn std::error::Error>> {
    let metadata = std::fs::metadata(path)?;
    Ok(metadata.permissions().mode() & 0o777)
}

/// The bytes, mode, modification time and access time of a sentinel file.
#[derive(Debug, PartialEq, Eq)]
struct SentinelSnapshot {
    bytes: Vec<u8>,
    mode: u32,
    modified: SystemTime,
    accessed: SystemTime,
}

/// Capture the bytes, mode, modification time and access time of `path`.
///
/// Atime is advisory: byte, mode and mtime remain the authoritative no-write
/// check. The snapshot reads the bytes before its metadata, so the snapshot
/// includes its own atime update.
fn sentinel_snapshot(path: &Path) -> Result<SentinelSnapshot, Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    let metadata = std::fs::metadata(path)?;
    Ok(SentinelSnapshot {
        bytes,
        mode: metadata.permissions().mode() & 0o777,
        modified: metadata.modified()?,
        accessed: metadata.accessed()?,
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
    // Arrange: a short temporary HOME with a fake KimiCU sentinel and no Anton-CU state.
    let home = short_temp_home()?;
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

    // Act: a second bootstrap with the agent already registered covers the
    // idempotent re-bootstrap path. The process-level lock refusal is proven by
    // `up::single_instance_lock`.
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

    // Act and assert: a second service on the bootstrapped state root is refused.
    assert_second_instance_refused(&root)?;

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
    assert!(release.contains("local info_plist=\"$app/Contents/Info.plist\""));
    assert!(release.contains("local anton_bin=\"$app/Contents/MacOS/anton-cu\""));
    assert!(release.contains("local ui_bin=\"$app/Contents/MacOS/AntonCU\""));
    assert!(
        release.contains("assert_plist_string \"$info_plist\" \"CFBundlePackageType\" \"APPL\"")
    );
    assert!(release.contains("assert_plist_string \"$info_plist\" \"LSUIElement\" \"true\""));
    assert!(release.contains(
        "assert_plist_string \"$agent_plist\" \"BundleProgram\" \"Contents/MacOS/anton-cu\""
    ));
    assert!(release.contains("lipo -archs"));
    assert!(release.contains("assert_arm64 \"$anton_bin\""));
    assert!(release.contains("assert_arm64 \"$ui_bin\""));
    assert!(release.contains("--identifier \"$APP_BUNDLE_ID\""));
    assert!(release.contains("assert_macho_identifier \"$APP/Contents/MacOS/anton-cu\""));
    assert!(release.contains("assert_macho_identifier \"$APP/Contents/MacOS/AntonCU\""));
    assert!(release.contains("pkgbuild --component \"$APP\""));
    assert!(release.contains("productbuild --distribution"));
    assert!(release.contains("--sign \"$DEVELOPER_ID_INSTALLER_IDENTITY\""));
    assert!(release.contains("--timestamp \"$pkg\""));
    // The component PKG embeds preinstall (stops running Anton-CU/legacy KimiCU processes) and
    // postinstall (links the bundled CLI as /usr/local/bin/anton-cu and restarts the service);
    // the distribution template keeps the /Applications install location.
    assert!(release.contains("--scripts \"$REPO_ROOT/packaging/pkg-scripts\""));
    assert!(release.contains("assert_pkg_cli_link"));
    assert!(release.contains("assert_pkg_stop_running"));
    let preinstall = std::fs::read_to_string(root.join("packaging/pkg-scripts/preinstall"))?;
    assert!(preinstall.contains("pgrep"));
    assert!(preinstall.contains("/bin/kill"));
    assert!(preinstall.contains("/AntonCU.app/Contents/MacOS/"));
    assert!(preinstall.contains("KimiCU.app/Contents/MacOS/"));
    let postinstall = std::fs::read_to_string(root.join("packaging/pkg-scripts/postinstall"))?;
    assert!(postinstall.contains("/usr/local/bin/anton-cu"));
    assert!(postinstall.contains("/Applications/AntonCU.app/Contents/MacOS/anton-cu"));
    assert!(postinstall.contains("ln -sfn"));
    assert!(postinstall.contains("launchctl kickstart"));
    let distribution = std::fs::read_to_string(root.join("packaging/pkg-distribution.xml"))?;
    assert!(distribution.contains("customLocation=\"/Applications\""));
    assert!(distribution.contains("<pkg-ref id=\"io.github.mbuckaway.anton-cu\""));
    assert!(distribution.contains("#io.github.mbuckaway.anton-cu.pkg"));

    // Assert: no app extension, launch daemon or privileged helper appears in either input.
    assert!(!project.contains(".appex"));
    assert!(!project.contains("LaunchDaemons"));
    assert!(!project.contains("PrivilegedHelperTools"));
    assert!(!release.contains(".appex"));
    assert!(!release.contains("LaunchDaemons"));
    assert!(!release.contains("PrivilegedHelperTools"));
    Ok(())
}

/// Kill a spawned service process when it leaves scope.
struct ChildGuard {
    child: Child,
}

impl ChildGuard {
    /// Wrap `child` so a failed assertion does not leave it running.
    fn new(child: Child) -> Self {
        Self { child }
    }

    /// Return the wrapped child mutably.
    fn child_mut(&mut self) -> &mut Child {
        &mut self.child
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Create a temporary HOME short enough for the runtime socket path under `sun_path`.
fn short_temp_home() -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    Ok(tempfile::Builder::new().prefix("acu").tempdir_in("/tmp")?)
}

/// Spawn `anton-cu service` with an explicit HOME and no data-dir override.
fn spawn_service_with_home(home: &Path) -> Result<Child, Box<dyn std::error::Error>> {
    Ok(Command::new(env!("CARGO_BIN_EXE_anton-cu"))
        .arg("service")
        .env("HOME", home)
        .env_remove("ANTON_CU_DATA_DIR")
        .env("ANTON_CU_ALLOW_UNSIGNED_PEERS", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?)
}

/// Wait up to [`WAIT_TIMEOUT`] for the service start line on `stderr`.
fn wait_for_start_line(stderr: Option<ChildStderr>) -> Result<String, Box<dyn std::error::Error>> {
    let stderr = stderr.ok_or_else(|| std::io::Error::other("the child has no stderr"))?;
    let (sender, receiver) = std::sync::mpsc::channel();
    let _ = std::thread::spawn(move || {
        let mut reader = BufReader::new(stderr);
        let mut line = String::new();
        let result = reader.read_line(&mut line).map(|_| line);
        let _ = sender.send(result);
    });
    let result = receiver
        .recv_timeout(WAIT_TIMEOUT)
        .map_err(|_| std::io::Error::other("the service did not write its start line"))?;
    Ok(result?)
}

/// A deterministic snapshot of one directory or file under a tree.
#[derive(Debug, PartialEq, Eq)]
struct TreeEntrySnapshot {
    relative: PathBuf,
    is_dir: bool,
    bytes: Vec<u8>,
    mode: u32,
    modified: SystemTime,
    accessed: SystemTime,
}

/// Snapshot the names, bytes, modes, modification times and access times under
/// `root`.
///
/// Atime is advisory: byte, mode and mtime remain the authoritative no-write
/// check. Each entry is read before its metadata, so the snapshot includes its
/// own atime update.
fn snapshot_tree(root: &Path) -> Result<Vec<TreeEntrySnapshot>, Box<dyn std::error::Error>> {
    let mut entries = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(path) = pending.pop() {
        let relative = path.strip_prefix(root)?.to_path_buf();
        let (is_dir, bytes, children) = if std::fs::metadata(&path)?.is_dir() {
            let mut children: Vec<PathBuf> = std::fs::read_dir(&path)?
                .map(|entry| entry.map(|entry| entry.path()))
                .collect::<Result<Vec<_>, _>>()?;
            children.sort();
            (true, Vec::new(), children)
        } else {
            (false, std::fs::read(&path)?, Vec::new())
        };
        let metadata = std::fs::metadata(&path)?;
        entries.push(TreeEntrySnapshot {
            relative,
            is_dir,
            bytes,
            mode: metadata.permissions().mode() & 0o777,
            modified: metadata.modified()?,
            accessed: metadata.accessed()?,
        });
        pending.extend(children.into_iter().rev());
    }
    entries.sort_by(|left, right| left.relative.cmp(&right.relative));
    Ok(entries)
}

/// Create a fake KimiCU state tree under `home` and return its root.
fn write_fake_kimicu_tree(home: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let root = home
        .join("Library")
        .join("Application Support")
        .join("KimiCU");
    let recordings = root.join("recordings").join("session-1");
    std::fs::create_dir_all(&recordings)?;
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700))?;
    let token = root.join("runtime.token");
    std::fs::write(&token, b"kimi-runtime-token-sentinel")?;
    std::fs::set_permissions(&token, std::fs::Permissions::from_mode(FILE_MODE))?;
    let socket = root.join("runtime.sock");
    std::fs::write(&socket, b"kimi-runtime-sock-sentinel")?;
    std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(FILE_MODE))?;
    let settings = root.join("settings.json");
    std::fs::write(&settings, b"{\"kimi\":true}")?;
    std::fs::set_permissions(&settings, std::fs::Permissions::from_mode(FILE_MODE))?;
    let recording = recordings.join("session.json");
    std::fs::write(&recording, b"{\"session\":1}")?;
    std::fs::set_permissions(&recording, std::fs::Permissions::from_mode(FILE_MODE))?;
    Ok(root)
}

/// Assert that `path` sits under the Anton-CU root and never under KimiCU.
fn assert_under_anton_root(path: &Path, root: &Path, kimicu_root: &Path) {
    assert!(
        path.starts_with(root),
        "{} is not under {}",
        path.display(),
        root.display()
    );
    assert!(
        !path.starts_with(kimicu_root),
        "{} is under the KimiCU root",
        path.display()
    );
}

#[test]
fn state_mode_matrix() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: one service on a temporary state root.
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let socket = paths.runtime_socket();
    let mut first = ChildGuard::new(spawn_service(root.path())?);
    wait_for_socket(&socket)?;
    let start_line = wait_for_start_line(first.child_mut().stderr.take())?;

    // Assert: the root, socket and token carry the frozen modes.
    assert_eq!(start_line, START_LINE);
    assert_eq!(mode_of(root.path())?, ROOT_MODE);
    assert_eq!(mode_of(&socket)?, FILE_MODE);
    assert_eq!(mode_of(&paths.runtime_token())?, FILE_MODE);

    // Act: write the versioned desktop-access and settings envelopes atomically.
    let desktop_access = DesktopAccessFile {
        version: DESKTOP_ACCESS_VERSION,
        enabled: true,
        updated_at: 1_787_000_000,
    };
    let settings = SettingsFile {
        version: SETTINGS_VERSION,
        recording_limit_s: None,
        launch_at_login: None,
        menu_bar_icon: None,
    };
    atomic_write_json(&paths.desktop_access(), &desktop_access)?;
    atomic_write_json(&paths.settings(), &settings)?;

    // Assert: both files are 0600 and round-trip through the versioned reader.
    assert_eq!(mode_of(&paths.desktop_access())?, FILE_MODE);
    assert_eq!(mode_of(&paths.settings())?, FILE_MODE);
    let stored_desktop: DesktopAccessFile =
        read_json_versioned(&paths.desktop_access(), DESKTOP_ACCESS_VERSION)?;
    let stored_settings: SettingsFile = read_json_versioned(&paths.settings(), SETTINGS_VERSION)?;
    assert_eq!(stored_desktop, desktop_access);
    assert_eq!(stored_settings, settings);
    assert_eq!(stored_desktop.version, DESKTOP_ACCESS_VERSION);
    assert_eq!(stored_settings.version, SETTINGS_VERSION);

    // Act: a second instance on the same data root is refused by the single-instance lock.
    let mut second = ChildGuard::new(spawn_service(root.path())?);
    let second_status = wait_for_exit(second.child_mut())?;
    let second_stderr = read_stderr_line(second.child_mut().stderr.take())?;

    // Assert: the refusal is non-zero, names the running instance and the first keeps listening.
    assert_eq!(second_status.code(), Some(1));
    assert!(
        second_stderr.contains("already running"),
        "the refusal names the running instance: {second_stderr:?}"
    );
    assert_eq!(
        first.child_mut().try_wait()?.map(|status| status.code()),
        None
    );
    assert!(socket.exists(), "the first service keeps its socket");
    assert!(
        UnixStream::connect(&socket).is_ok(),
        "the first service still accepts connections"
    );

    // Act: terminate the first service gracefully.
    let first_status = terminate(first.child_mut())?;

    // Assert: the signal exits cleanly and removes the socket.
    assert_eq!(first_status.code(), Some(0));
    assert!(!socket.exists(), "shutdown removes the socket path");
    Ok(())
}

#[test]
fn coexistence_original_app() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a temporary HOME with a fake KimiCU state tree. The snapshot
    // includes the advisory access time for a best-effort no-read check. Byte,
    // mode and mtime remain the authoritative no-write check.
    let home = short_temp_home()?;
    let kimicu_root = write_fake_kimicu_tree(home.path())?;
    let before_tree = snapshot_tree(&kimicu_root)?;
    let paths = InstallPaths::resolve(|_| None, home.path());
    let expected_root = home
        .path()
        .join("Library")
        .join("Application Support")
        .join("AntonCU");

    // Act: run the real service with HOME set and no data-dir override.
    let mut service = ChildGuard::new(spawn_service_with_home(home.path())?);
    wait_for_socket(&paths.runtime_socket())?;
    let start_line = wait_for_start_line(service.child_mut().stderr.take())?;

    // Assert: Anton-CU creates its own state root with the frozen modes.
    assert_eq!(start_line, START_LINE);
    assert_eq!(paths.state_root(), expected_root);
    assert_eq!(mode_of(&expected_root)?, ROOT_MODE);
    assert_eq!(mode_of(&paths.runtime_token())?, FILE_MODE);
    assert_eq!(mode_of(&paths.runtime_socket())?, FILE_MODE);
    assert_under_anton_root(paths.state_root(), &expected_root, &kimicu_root);
    assert_under_anton_root(&paths.runtime_socket(), &expected_root, &kimicu_root);
    assert_under_anton_root(&paths.runtime_token(), &expected_root, &kimicu_root);
    assert_under_anton_root(&paths.runtime_approval(), &expected_root, &kimicu_root);
    assert_under_anton_root(&paths.runtime_lock(), &expected_root, &kimicu_root);
    assert_under_anton_root(&paths.settings(), &expected_root, &kimicu_root);
    assert_under_anton_root(&paths.desktop_access(), &expected_root, &kimicu_root);
    assert_under_anton_root(
        &expected_root.join("recordings"),
        &expected_root,
        &kimicu_root,
    );
    assert!(!expected_root.join("recordings").exists());
    assert_eq!(snapshot_tree(&kimicu_root)?, before_tree);

    // Act: terminate the service gracefully.
    let status = terminate(service.child_mut())?;

    // Assert: the service exits cleanly and leaves the KimiCU tree untouched.
    assert_eq!(status.code(), Some(0));
    assert!(!paths.runtime_socket().exists());
    assert_eq!(snapshot_tree(&kimicu_root)?, before_tree);
    Ok(())
}

/// Escape the XML special characters in `value`.
fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Build the temporary LaunchAgent plist for the service binary and data root.
fn launch_agent_plist(
    label: &str,
    program: &str,
    data_dir: &Path,
) -> Result<String, Box<dyn std::error::Error>> {
    let data_dir = data_dir
        .to_str()
        .ok_or_else(|| std::io::Error::other("the data directory is not valid UTF-8"))?;
    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{label}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{program}</string>
        <string>{verb}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <dict>
        <key>SuccessfulExit</key>
        <false/>
    </dict>
    <key>ThrottleInterval</key>
    <integer>1</integer>
    <key>ProcessType</key>
    <string>Interactive</string>
    <key>EnvironmentVariables</key>
    <dict>
        <key>ANTON_CU_DATA_DIR</key>
        <string>{data_dir}</string>
        <key>ANTON_CU_ALLOW_UNSIGNED_PEERS</key>
        <string>1</string>
    </dict>
</dict>
</plist>
"#,
        label = xml_escape(label),
        program = xml_escape(program),
        verb = LAUNCH_AGENT_ARGV1,
        data_dir = xml_escape(data_dir),
    ))
}

/// Return the numeric uid of the current user.
fn launchd_uid() -> Result<String, Box<dyn std::error::Error>> {
    let output = Command::new("id").arg("-u").output()?;
    if !output.status.success() {
        return Err(std::io::Error::other("id -u failed").into());
    }
    let uid = String::from_utf8(output.stdout)?.trim().to_owned();
    if uid.is_empty() {
        return Err(std::io::Error::other("id -u returned no uid").into());
    }
    Ok(uid)
}

/// Load `plist` into the launchd `domain`.
fn launchd_bootstrap(domain: &str, plist: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let output = Command::new("launchctl")
        .arg("bootstrap")
        .arg(domain)
        .arg(plist)
        .output()?;
    if !output.status.success() {
        return Err(std::io::Error::other(format!(
            "launchctl bootstrap failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
        .into());
    }
    Ok(())
}

/// Return the `launchctl print` output for `service_target` when the job is loaded.
fn launchd_print(service_target: &str) -> Option<String> {
    let output = Command::new("launchctl")
        .arg("print")
        .arg(service_target)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

/// Parse the running pid from a `launchctl print` output.
fn parse_launchd_pid(output: &str) -> Option<u32> {
    output.lines().find_map(|line| {
        line.trim()
            .strip_prefix("pid = ")
            .and_then(|value| value.trim().parse::<u32>().ok())
            .filter(|pid| *pid > 0)
    })
}

/// Return the pid once the job runs and its socket exists.
fn launchd_started_pid(service_target: &str, socket: &Path) -> Option<u32> {
    let pid = parse_launchd_pid(&launchd_print(service_target)?)?;
    socket.exists().then_some(pid)
}

/// Return the new pid once the job restarts with a different pid and accepts connections.
fn launchd_restarted_pid(service_target: &str, socket: &Path, previous: u32) -> Option<u32> {
    let pid = parse_launchd_pid(&launchd_print(service_target)?)?;
    if pid == previous {
        return None;
    }
    UnixStream::connect(socket).is_ok().then_some(pid)
}

/// Unload the temporary launch agent when the test scope ends.
struct LaunchdGuard {
    uid: String,
    label: String,
}

impl LaunchdGuard {
    /// Remove the job from the per-user GUI domain.
    fn bootout(&self) {
        let _ = Command::new("launchctl")
            .arg("bootout")
            .arg(format!("gui/{}/{}", self.uid, self.label))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

impl Drop for LaunchdGuard {
    fn drop(&mut self) {
        self.bootout();
    }
}

#[test]
fn launchd_sigkill_restart() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a temporary LaunchAgent plist with a per-run test label and data root.
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let socket = paths.runtime_socket();
    let uid = launchd_uid()?;
    let label = format!("{LAUNCH_AGENT_LABEL}.test.{}", std::process::id());
    let _guard = LaunchdGuard {
        uid: uid.clone(),
        label: label.clone(),
    };
    let plist_path = root.path().join(format!("{label}.plist"));
    std::fs::write(
        &plist_path,
        launch_agent_plist(&label, env!("CARGO_BIN_EXE_anton-cu"), root.path())?,
    )?;
    let domain = format!("gui/{uid}");
    let service_target = format!("{domain}/{label}");

    // Act: load the job into the per-user GUI domain.
    launchd_bootstrap(&domain, &plist_path)?;
    let first_pid = wait_until(Instant::now() + WAIT_TIMEOUT, || {
        launchd_started_pid(&service_target, &socket)
    })?;

    // Assert: the loaded job runs the service binary on the temporary data root.
    assert_eq!(mode_of(root.path())?, ROOT_MODE);
    assert_eq!(mode_of(&socket)?, FILE_MODE);
    assert_eq!(mode_of(&paths.runtime_token())?, FILE_MODE);

    // Act: SIGKILL the service process.
    let kill_status = Command::new("kill")
        .arg("-9")
        .arg(first_pid.to_string())
        .status()?;
    assert!(kill_status.success(), "kill -9 failed");

    // Act: wait for launchd to relaunch the job with a new pid and a rebound socket.
    let second_pid = wait_until(Instant::now() + WAIT_TIMEOUT, || {
        launchd_restarted_pid(&service_target, &socket, first_pid)
    })?;

    // Assert: the job restarts with a different pid, rebinds the socket and stays listed.
    assert_ne!(second_pid, first_pid);
    assert!(
        socket.exists(),
        "the restarted service binds the socket path"
    );
    assert!(
        UnixStream::connect(&socket).is_ok(),
        "the restarted service accepts connections"
    );
    assert_eq!(mode_of(&socket)?, FILE_MODE);
    let listed_output = Command::new("launchctl")
        .arg("print")
        .arg(&service_target)
        .output()?;
    assert!(
        listed_output.status.success(),
        "launchctl print reports the loaded job"
    );
    let listed = String::from_utf8(listed_output.stdout)?;
    assert_eq!(parse_launchd_pid(&listed), Some(second_pid));
    Ok(())
}

/// The C source of the Accessibility and Screen Recording trust probe.
const TCC_PROBE_SOURCE: &str = r#"#include <ApplicationServices/ApplicationServices.h>
#include <CoreGraphics/CoreGraphics.h>
#include <stdio.h>

int main(int argc, char **argv) {
    int accessibility = AXIsProcessTrusted() ? 1 : 0;
    int screen_recording = CGPreflightScreenCaptureAccess() ? 1 : 0;
    if (argc < 2) {
        return 2;
    }
    FILE *output = fopen(argv[1], "w");
    if (output == NULL) {
        return 3;
    }
    fprintf(output, "%d %d\n", accessibility, screen_recording);
    fclose(output);
    return 0;
}
"#;

/// Return a unique bundle-identifier suffix for one probe run.
fn unique_bundle_suffix() -> String {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    format!("{}.{}", std::process::id(), nanos)
}

/// Write the probe bundle Info.plist with `identifier`.
fn write_probe_plist(app: &Path, identifier: &str) -> Result<(), Box<dyn std::error::Error>> {
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key>
    <string>{identifier}</string>
    <key>CFBundleExecutable</key>
    <string>probe</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>LSUIElement</key>
    <true/>
    <key>CFBundleShortVersionString</key>
    <string>0.1.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
</dict>
</plist>
"#
    );
    std::fs::write(app.join("Contents").join("Info.plist"), plist)?;
    Ok(())
}

/// Ad-hoc sign the bundle at `app`.
fn sign_app(app: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let sign = Command::new("codesign")
        .arg("--force")
        .arg("--sign")
        .arg("-")
        .arg(app)
        .output()?;
    if !sign.status.success() {
        return Err(std::io::Error::other(format!(
            "codesign failed: {}",
            String::from_utf8_lossy(&sign.stderr).trim()
        ))
        .into());
    }
    Ok(())
}

/// Compile, write and ad-hoc sign a probe `.app` with `identifier`.
fn build_probe_app(app: &Path, identifier: &str) -> Result<(), Box<dyn std::error::Error>> {
    let macos = app.join("Contents").join("MacOS");
    std::fs::create_dir_all(&macos)?;
    let parent = app
        .parent()
        .ok_or_else(|| std::io::Error::other("the probe bundle has no parent"))?;
    let source = parent.join(format!("probe-{identifier}.c"));
    std::fs::write(&source, TCC_PROBE_SOURCE)?;
    let binary = macos.join("probe");
    let compile = Command::new("cc")
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .arg("-framework")
        .arg("ApplicationServices")
        .arg("-framework")
        .arg("CoreGraphics")
        .output()?;
    if !compile.status.success() {
        return Err(std::io::Error::other(format!(
            "cc failed: {}",
            String::from_utf8_lossy(&compile.stderr).trim()
        ))
        .into());
    }
    write_probe_plist(app, identifier)?;
    sign_app(app)?;
    Ok(())
}

/// Copy the bundle directory tree from `source` to `target`.
fn copy_tree(source: &Path, target: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(target)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = target.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

/// Return the bundle CDHash reported by `codesign -d -vvv`.
fn bundle_cd_hash(app: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let output = Command::new("codesign")
        .arg("-d")
        .arg("-vvv")
        .arg(app)
        .output()?;
    if !output.status.success() {
        return Err(std::io::Error::other(format!(
            "codesign -d failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
        .into());
    }
    let text = String::from_utf8_lossy(&output.stderr);
    let hash = text.lines().find_map(|line| {
        line.trim()
            .strip_prefix("CDHash=")
            .map(|hash| hash.trim())
            .filter(|hash| !hash.is_empty())
            .map(str::to_owned)
    });
    match hash {
        Some(hash) => Ok(hash),
        None => Err(std::io::Error::other("the bundle has no CDHash").into()),
    }
}

/// Wait up to `timeout` for `child` to exit; kill it when the deadline passes.
fn wait_for_child_exit(
    child: &mut Child,
    timeout: Duration,
) -> Result<ExitStatus, Box<dyn std::error::Error>> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::other("the child process did not exit").into());
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

/// Launch `app` through LaunchServices and return the probe report written to `out`.
fn launch_probe(app: &Path, out: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let mut child = Command::new("open")
        .arg("-n")
        .arg("-W")
        .arg("-a")
        .arg(app)
        .arg("--args")
        .arg(out)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let status = wait_for_child_exit(&mut child, WAIT_TIMEOUT)?;
    if !status.success() {
        return Err(std::io::Error::other(format!("open failed with {status}")).into());
    }
    wait_until(Instant::now() + WAIT_TIMEOUT, || {
        std::fs::read_to_string(out)
            .ok()
            .filter(|report| !report.trim().is_empty())
    })
}

#[test]
fn up09_tcc_reidentity() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: one ad-hoc-signed probe bundle with a unique bundle identifier.
    let root = tempfile::TempDir::new()?;
    let suffix = unique_bundle_suffix();
    let first_app = root.path().join("Probe.app");
    let second_app = root.path().join("ProbeCopy.app");
    let first_identifier = format!("ca.buckaway.anton-cu.probe.{suffix}");
    let second_identifier = format!("ca.buckaway.anton-cu.probe.{suffix}.copy");
    build_probe_app(&first_app, &first_identifier)?;

    // Act: launch the first bundle through LaunchServices.
    let first_report = launch_probe(&first_app, &root.path().join("first-probe.txt"))?;
    let first_cdhash = bundle_cd_hash(&first_app)?;

    // Arrange: copy the bundle with a new identifier and re-sign it ad hoc.
    copy_tree(&first_app, &second_app)?;
    write_probe_plist(&second_app, &second_identifier)?;
    sign_app(&second_app)?;
    let second_cdhash = bundle_cd_hash(&second_app)?;

    // Act: launch the re-signed copy through LaunchServices.
    let second_report = launch_probe(&second_app, &root.path().join("second-probe.txt"))?;

    // Assert: neither build inherits a grant and the re-signed copy has a different CDHash.
    assert_eq!(first_report, "0 0\n");
    assert_eq!(second_report, "0 0\n");
    assert_ne!(first_cdhash, second_cdhash);
    Ok(())
}

const UPDATE_FIXTURE_DIGEST: &str =
    "11936dd3bf9047b65c9d0409cf94767b0fd2ada149b065fe0e41bb2976f1558b";

fn update_fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("update")
}

fn update_fixture_key() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    Ok(std::fs::read(
        update_fixture_root().join("test-minisign.pub"),
    )?)
}

fn update_fixture_env(root: &Path) -> UpdateEnv {
    UpdateEnv {
        manifest: Some(root.to_path_buf()),
        state_dir: None,
        no_check: false,
    }
}

fn update_clock(seconds: u64) -> MockClock {
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(0..=3)
        .returning(move || Duration::from_secs(seconds));
    clock
}

fn update_temp_app(root: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let destination = root.join("Applications/AntonCU.app");
    std::fs::create_dir_all(destination.join("Contents"))?;
    std::fs::write(destination.join("Contents/Info.plist"), b"old")?;
    Ok(destination)
}

fn update_entries(path: &Path) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    if !path.is_dir() {
        return Ok(Vec::new());
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(path)?
        .map(|entry| entry.map(|item| item.path()))
        .collect::<Result<Vec<_>, _>>()?;
    entries.sort();
    Ok(entries)
}

fn update_context<'a>(store: &'a PreviewStore, manager: &'a UpdateManager) -> AdminContext<'a> {
    AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: store,
        watchdog_status: None,
        state_root: None,
        safari: None,
        recording: None,
        update: Some(manager),
    }
}

fn update_args(value: Value) -> Map<String, Value> {
    let mut object = Map::new();
    object.insert("args".to_owned(), value);
    object
}

fn update_prepare_args() -> Value {
    json!({
        "version": "0.2.0",
        "asset_url": asset_url("0.2.0"),
        "sha256": UPDATE_FIXTURE_DIGEST,
        "signature_url": signature_url("0.2.0"),
    })
}

fn update_route_check(manager: &UpdateManager) -> Result<Value, Box<dyn std::error::Error>> {
    let store = PreviewStore::new();
    let context = update_context(&store, manager);
    Ok(route_op("update.check", &Map::new(), &context)?)
}

fn update_route_prepare(
    manager: &UpdateManager,
    args: Value,
) -> Result<Value, Box<dyn std::error::Error>> {
    let store = PreviewStore::new();
    let context = update_context(&store, manager);
    Ok(route_op("update.prepare", &update_args(args), &context)?)
}

fn update_fixture_manager(
    _root: &Path,
    fixture: &Path,
    platform: FakeUpdatePlatform,
    state_dir: &Path,
    staging_root: &Path,
    seconds: u64,
) -> Result<UpdateManager, Box<dyn std::error::Error>> {
    Ok(UpdateManager::new(
        "0.1.0",
        Some(state_dir.to_path_buf()),
        &update_fixture_env(fixture),
        staging_root.to_path_buf(),
        Arc::new(update_clock(seconds)),
        Box::new(platform),
        update_fixture_key()?,
    ))
}

fn update_copy_fixture(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(root)?;
    for name in [
        "release.json",
        "SHA256SUMS",
        "SHA256SUMS.minisig",
        "anton-cu-0.2.0-arm64.dmg",
        "test-minisign.pub",
    ] {
        std::fs::copy(update_fixture_root().join(name), root.join(name))?;
    }
    Ok(())
}

fn assert_update_sources_have_no_poll_timer() -> Result<(), Box<dyn std::error::Error>> {
    let files = [
        "crates/cu-core/src/update/env.rs",
        "crates/cu-core/src/update/check.rs",
        "crates/cu-core/src/update/verify.rs",
        "crates/cu-core/src/update/apply.rs",
        "crates/cu-core/src/update/state.rs",
    ];
    let forbidden = [
        "thread::spawn",
        "thread::sleep",
        "std::thread",
        "Interval",
        "setInterval",
        "tokio",
        "sleep(",
        "Instant::now",
        "SystemTime::now",
        "loop {",
    ];
    for relative in files {
        let text = std::fs::read_to_string(repo_root().join(relative))?;
        for token in forbidden {
            assert!(
                !text.contains(token),
                "{relative} contains timer or poll token {token}"
            );
        }
    }
    for relative in [
        "crates/cu-service/src/server.rs",
        "crates/cu-service/src/main.rs",
    ] {
        let text = std::fs::read_to_string(repo_root().join(relative))?;
        assert!(!text.contains("UpdateManager"), "{relative} wires update");
        assert!(
            !text.contains("update.check"),
            "{relative} calls update.check"
        );
    }
    let update_source =
        std::fs::read_to_string(repo_root().join("crates/cu-service/src/update.rs"))?;
    let marker = "/// The macOS update platform implementation.";
    let (service_section, platform_section) = update_source
        .split_once(marker)
        .ok_or_else(|| std::io::Error::other("the macOS platform marker is missing"))?;
    for token in forbidden {
        assert!(
            !service_section.contains(token),
            "crates/cu-service/src/update.rs service section contains timer or poll token {token}"
        );
    }
    let helper_forbidden = [
        "thread::spawn",
        "Interval",
        "setInterval",
        "tokio",
        "Instant::now",
        "SystemTime::now",
        "loop {",
    ];
    for token in helper_forbidden {
        assert!(
            !update_source.contains(token),
            "crates/cu-service/src/update.rs contains unbounded or timer token {token}"
        );
    }
    assert!(
        platform_section.contains("std::thread::sleep"),
        "the macOS platform helper wait uses std::thread::sleep"
    );
    assert_eq!(update_source.matches(".set(").count(), 1);
    Ok(())
}

fn assert_update_request_shape() {
    assert_eq!(
        cu_service::update::request_headers("0.1.0"),
        vec![("User-Agent", "anton-cu/0.1.0".to_owned())]
    );
}

fn assert_update_check_available() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let destination = update_temp_app(root.path())?;
    let state_dir = root.path().join("state");
    let staging = root.path().join("tmp");
    std::fs::create_dir_all(&staging)?;
    let platform = FakeUpdatePlatform::new(destination);
    let manager = update_fixture_manager(
        root.path(),
        &update_fixture_root(),
        platform,
        &state_dir,
        &staging,
        1,
    )?;
    let reply = update_route_check(&manager)?;
    assert_eq!(
        reply,
        json!({
            "ok": true,
            "state": "available",
            "version": "0.2.0",
            "asset_url": asset_url("0.2.0"),
            "sha256": UPDATE_FIXTURE_DIGEST,
            "signature_url": signature_url("0.2.0"),
        })
    );
    let checked = cu_core::update::state::read_update_state(&state_dir)?
        .ok_or_else(|| std::io::Error::other("update-state.json is missing"))?;
    assert_eq!(checked.latest_version, "0.2.0");
    assert_eq!(checked.checked_at, 1.0);
    assert_eq!(checked.source_id.as_deref(), Some("fixture"));
    assert_eq!(update_entries(&state_dir)?.len(), 1);
    assert_eq!(update_entries(&staging)?.len(), 0);
    Ok(())
}

fn assert_update_signature_checked_first() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let destination = update_temp_app(root.path())?;
    let state_dir = root.path().join("state");
    let staging = root.path().join("tmp");
    std::fs::create_dir_all(&staging)?;

    let bad_signature = tempfile::TempDir::new()?;
    update_copy_fixture(bad_signature.path())?;
    std::fs::write(bad_signature.path().join("SHA256SUMS.minisig"), "tampered")?;
    let platform = FakeUpdatePlatform::new(destination.clone());
    let manager = update_fixture_manager(
        root.path(),
        bad_signature.path(),
        platform,
        &state_dir,
        &staging,
        1,
    )?;
    let bad_sig_reply = update_route_check(&manager)?;
    assert_eq!(bad_sig_reply["ok"], json!(false));
    assert_eq!(bad_sig_reply["state"], json!("failed"));
    assert_eq!(
        bad_sig_reply["error_code"],
        json!("update_signature_mismatch")
    );

    let tampered_sums = tempfile::TempDir::new()?;
    update_copy_fixture(tampered_sums.path())?;
    std::fs::write(
        tampered_sums.path().join("SHA256SUMS"),
        format!("{}  anton-cu-0.2.0-arm64.dmg\n", "0".repeat(64)),
    )?;
    let platform = FakeUpdatePlatform::new(destination.clone());
    let manager = update_fixture_manager(
        root.path(),
        tampered_sums.path(),
        platform,
        &state_dir,
        &staging,
        1,
    )?;
    let tampered_check = update_route_check(&manager)?;
    assert_eq!(
        tampered_check["error_code"],
        json!("update_signature_mismatch")
    );

    let platform = FakeUpdatePlatform::new(destination.clone());
    let manager = update_fixture_manager(
        root.path(),
        tampered_sums.path(),
        platform,
        &state_dir,
        &staging,
        1,
    )?;
    let prepare_bad_sig = update_route_prepare(&manager, update_prepare_args())?;
    assert_eq!(
        prepare_bad_sig["error_code"],
        json!("update_signature_mismatch")
    );
    assert!(!state_dir.exists());
    assert_eq!(update_entries(&staging)?.len(), 0);
    Ok(())
}

fn assert_update_checksum_checked_before_write() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let destination = update_temp_app(root.path())?;
    let state_dir = root.path().join("state");
    let staging = root.path().join("tmp");
    std::fs::create_dir_all(&staging)?;

    let platform = FakeUpdatePlatform::new(destination.clone());
    let manager = update_fixture_manager(
        root.path(),
        &update_fixture_root(),
        platform,
        &state_dir,
        &staging,
        1,
    )?;
    let mut wrong_digest = update_prepare_args();
    wrong_digest["sha256"] = json!("0".repeat(64));
    let wrong_reply = update_route_prepare(&manager, wrong_digest)?;
    assert_eq!(wrong_reply["ok"], json!(false));
    assert_eq!(wrong_reply["state"], json!("failed"));
    assert_eq!(wrong_reply["error_code"], json!("update_checksum_mismatch"));
    assert!(!state_dir.exists());
    assert_eq!(update_entries(&staging)?.len(), 0);

    let tampered_asset = tempfile::TempDir::new()?;
    update_copy_fixture(tampered_asset.path())?;
    std::fs::write(
        tampered_asset.path().join("anton-cu-0.2.0-arm64.dmg"),
        b"tampered bytes\n",
    )?;
    let platform = FakeUpdatePlatform::new(destination.clone());
    let manager = update_fixture_manager(
        root.path(),
        tampered_asset.path(),
        platform,
        &state_dir,
        &staging,
        1,
    )?;
    let tampered_reply = update_route_prepare(&manager, update_prepare_args())?;
    assert_eq!(tampered_reply["ok"], json!(false));
    assert_eq!(
        tampered_reply["error_code"],
        json!("update_checksum_mismatch")
    );
    assert!(!state_dir.exists());
    assert_eq!(update_entries(&staging)?.len(), 0);
    Ok(())
}

#[test]
fn up01_no_background_poll() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: production update sources and a service with no client.
    let root = tempfile::TempDir::new()?;
    let tmp = tempfile::TempDir::new()?;
    assert_update_sources_have_no_poll_timer()?;
    assert_update_request_shape();
    let mut child = Command::new(env!("CARGO_BIN_EXE_anton-cu"))
        .arg("service")
        .env("ANTON_CU_DATA_DIR", root.path())
        .env("TMPDIR", tmp.path())
        .env("ANTON_CU_UPDATE_STATE_DIR", root.path())
        .env("ANTON_CU_UPDATE_MANIFEST", update_fixture_root())
        .env("ANTON_CU_ALLOW_UNSIGNED_PEERS", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let stderr = child.stderr.take();
    let line = wait_for_start_line(stderr)?;

    // Act: no client connects; the service stays idle and stages nothing.
    let status = child.try_wait()?;
    let staged_entries = update_entries(tmp.path())?;
    let update_state_exists = root.path().join("update-state.json").exists();
    let _ = terminate(&mut child);

    // Assert
    assert_eq!(line, START_LINE);
    assert_eq!(status, None);
    assert_eq!(staged_entries, Vec::<PathBuf>::new());
    assert!(!update_state_exists);
    Ok(())
}

#[test]
fn up02_verify_before_apply() -> Result<(), Box<dyn std::error::Error>> {
    assert_update_check_available()?;
    assert_update_signature_checked_first()?;
    assert_update_checksum_checked_before_write()?;
    Ok(())
}

fn assert_update_stage_and_apply_success() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let destination = update_temp_app(root.path())?;
    let state_dir = root.path().join("state");
    let staging = root.path().join("tmp");
    std::fs::create_dir_all(&staging)?;
    let journal_path = state_dir.join(UPDATE_RECOVERY_FILE);
    let platform = FakeUpdatePlatform::new(destination.clone()).with_journal_path(&journal_path);
    let handle = platform.clone();
    let manager = update_fixture_manager(
        root.path(),
        &update_fixture_root(),
        platform,
        &state_dir,
        &staging,
        1_700_000_000,
    )?;
    let reply = update_route_prepare(&manager, update_prepare_args())?;
    assert_eq!(
        reply,
        json!({"ok": true, "state": "available", "staged": true})
    );
    let staged = update_entries(&staging)?;
    assert_eq!(staged.len(), 1);
    let staging_name = staged
        .first()
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    assert!(staging_name.starts_with("anton-cu-upgrade-"));
    let journal = read_recovery_journal(&state_dir)?
        .ok_or_else(|| std::io::Error::other("the recovery journal is missing"))?;
    assert_eq!(journal.phase, RecoveryPhase::BeforeSwap);
    assert_eq!(journal.owner_pid, std::process::id() as i32);
    assert_eq!(journal.owner_started_at, 1_700_000_000.0);
    let mode = std::fs::metadata(&journal_path)?.permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);

    let apply = apply_prepared_update(&handle, &state_dir, "0.2.0");
    assert_eq!(apply, Ok(()));
    assert_eq!(
        handle.events(),
        vec![
            UpdateEvent::Stop,
            UpdateEvent::Backup,
            UpdateEvent::Journal,
            UpdateEvent::Swap,
            UpdateEvent::Restart,
            UpdateEvent::Healthy,
            UpdateEvent::Cleanup,
        ]
    );
    assert_eq!(
        std::fs::read_to_string(destination.join("Contents/Info.plist"))?,
        "fixture"
    );
    assert!(!journal_path.exists());
    assert_eq!(update_entries(&staging)?, Vec::<PathBuf>::new());
    Ok(())
}

fn assert_update_forced_failure_rolls_back() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let destination = update_temp_app(root.path())?;
    let state_dir = root.path().join("state");
    let staging = root.path().join("tmp");
    std::fs::create_dir_all(&staging)?;
    let journal_path = state_dir.join(UPDATE_RECOVERY_FILE);
    let platform = FakeUpdatePlatform::new(destination.clone())
        .with_journal_path(&journal_path)
        .with_failure(UpdateEvent::Healthy);
    let handle = platform.clone();
    let manager = update_fixture_manager(
        root.path(),
        &update_fixture_root(),
        platform,
        &state_dir,
        &staging,
        1_700_000_000,
    )?;
    let reply = update_route_prepare(&manager, update_prepare_args())?;
    assert_eq!(reply["ok"], json!(true));

    let apply = apply_prepared_update(&handle, &state_dir, "0.2.0");
    assert_eq!(apply, Err(UpdateError::ApplyFailed));
    assert_eq!(
        handle.events(),
        vec![
            UpdateEvent::Stop,
            UpdateEvent::Backup,
            UpdateEvent::Journal,
            UpdateEvent::Swap,
            UpdateEvent::Restart,
            UpdateEvent::Healthy,
            UpdateEvent::Restore,
            UpdateEvent::Restart,
        ]
    );
    assert_eq!(
        std::fs::read_to_string(destination.join("Contents/Info.plist"))?,
        "old"
    );
    let journal = read_recovery_journal(&state_dir)?
        .ok_or_else(|| std::io::Error::other("the journal was removed on failure"))?;
    assert_eq!(journal.phase, RecoveryPhase::RollbackPending);
    assert_eq!(update_entries(&staging)?.len(), 1);
    Ok(())
}

#[test]
fn up03_stage_backup_rollback() -> Result<(), Box<dyn std::error::Error>> {
    assert_update_stage_and_apply_success()?;
    assert_update_forced_failure_rolls_back()
}

struct FencedPrepared {
    platform: FakeUpdatePlatform,
    state_dir: PathBuf,
    destination: PathBuf,
    journal_path: PathBuf,
}

fn fenced_app_plist(version: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n<key>CFBundleIdentifier</key>\n<string>io.github.mbuckaway.anton-cu</string>\n<key>CFBundleShortVersionString</key>\n<string>{version}</string>\n</dict>\n</plist>\n"
    )
}

fn fenced_prepared(root: &Path) -> Result<FencedPrepared, Box<dyn std::error::Error>> {
    let state_dir = root.join("state");
    let destination = root.join("Applications/AntonCU.app");
    let staging = root.join("staging/AntonCU.app");
    let backup = backup_path_for(&destination)?;
    fs::create_dir_all(destination.join("Contents"))?;
    fs::write(
        destination.join("Contents/Info.plist"),
        fenced_app_plist("0.1.0"),
    )?;
    fs::create_dir_all(staging.join("Contents"))?;
    fs::write(
        staging.join("Contents/Info.plist"),
        fenced_app_plist("0.2.0"),
    )?;
    ensure_state_dir(&state_dir)?;
    let journal = UpdateRecoveryJournal {
        owner_pid: 4242,
        owner_started_at: 1_700_000_000.0,
        backup: backup.to_string_lossy().into_owned(),
        destination: destination.to_string_lossy().into_owned(),
        previous_app: Some(destination.to_string_lossy().into_owned()),
        original: None,
        candidate: FileIdentity {
            device: json!(1),
            inode: json!(2),
            birth_seconds: json!(1_700_000_000.0),
            open_runtime_directory: staging.to_string_lossy().into_owned(),
        },
        phase: RecoveryPhase::BeforeSwap,
    };
    write_recovery_journal(&state_dir, &journal)?;
    let journal_path = state_dir.join(UPDATE_RECOVERY_FILE);
    let parent = destination
        .parent()
        .map_or_else(|| destination.clone(), Path::to_path_buf);
    let platform = FakeUpdatePlatform::new(parent).with_journal_path(&journal_path);
    Ok(FencedPrepared {
        platform,
        state_dir,
        destination,
        journal_path,
    })
}

fn fence_lease_path(state_dir: &Path) -> PathBuf {
    state_dir.join(LEASE_DIR).join(ACTIVITY_LEASE_FILE)
}

fn fence_platform(pid: u32, uid: u32) -> FakeLeasePlatform {
    FakeLeasePlatform::new(pid, uid).with_alive(pid)
}

fn assert_fence_live_recording_blocks_then_release_allows_apply()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let prepared = fenced_prepared(root.path())?;
    let uid = cu_macos::lease::current_uid();
    let platform = fence_platform(std::process::id(), uid);
    let recording = RecordingActivityLease::acquire_recording(&prepared.state_dir, &platform)?;
    let lease_path = fence_lease_path(&prepared.state_dir);
    assert!(lease_path.is_file());
    let blocked = run_update_with_platform(&prepared.platform, &prepared.state_dir);
    assert_eq!(blocked, Err(UpdateError::BlockedRecording));
    assert_eq!(
        update_result_json(&blocked),
        "{\"ok\":false,\"error_code\":\"update_blocked_recording\"}"
    );
    assert_eq!(prepared.platform.events(), Vec::<UpdateEvent>::new());
    assert_eq!(
        fs::read_to_string(prepared.destination.join("Contents/Info.plist"))?,
        fenced_app_plist("0.1.0")
    );
    assert!(prepared.journal_path.is_file());
    assert_eq!(read_auto_upgrade_status(&prepared.state_dir)?, None);
    recording.release();
    assert!(!lease_path.exists());
    let applied = run_update_with_platform(&prepared.platform, &prepared.state_dir);
    assert_eq!(
        applied,
        Ok(UpdateOutcome {
            version: "0.2.0".to_owned()
        })
    );
    assert_eq!(
        prepared.platform.events(),
        vec![
            UpdateEvent::Stop,
            UpdateEvent::Backup,
            UpdateEvent::Journal,
            UpdateEvent::Swap,
            UpdateEvent::Restart,
            UpdateEvent::Healthy,
            UpdateEvent::Cleanup,
        ]
    );
    assert_eq!(
        fs::read_to_string(prepared.destination.join("Contents/Info.plist"))?,
        fenced_app_plist("0.2.0")
    );
    assert!(!prepared.journal_path.exists());
    assert!(!fence_lease_path(&prepared.state_dir).exists());
    assert_eq!(
        read_auto_upgrade_status(&prepared.state_dir)?,
        Some(AutoUpgradeStatus::succeeded("0.2.0"))
    );
    let completed = RecordingActivityLease::require_maintenance(&prepared.state_dir, &platform);
    assert_eq!(completed, Ok(()));
    Ok(())
}

fn assert_fence_second_maintenance_blocks_apply() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let prepared = fenced_prepared(root.path())?;
    let uid = cu_macos::lease::current_uid();
    let platform = fence_platform(std::process::id(), uid);
    let maintenance = RecordingActivityLease::acquire_maintenance(&prepared.state_dir, &platform)?;
    let second = RecordingActivityLease::acquire_maintenance(&prepared.state_dir, &platform);
    assert_eq!(second.map(|_| ()), Err(LeaseError::BlockedByOperation));
    let blocked = run_update_with_platform(&prepared.platform, &prepared.state_dir);
    assert_eq!(blocked, Err(UpdateError::BlockedOperation));
    assert_eq!(
        update_result_json(&blocked),
        "{\"ok\":false,\"error_code\":\"update_blocked_operation\"}"
    );
    assert_eq!(prepared.platform.events(), Vec::<UpdateEvent>::new());
    assert_eq!(
        fs::read_to_string(prepared.destination.join("Contents/Info.plist"))?,
        fenced_app_plist("0.1.0")
    );
    assert!(prepared.journal_path.is_file());
    assert_eq!(read_auto_upgrade_status(&prepared.state_dir)?, None);
    let lease_path = fence_lease_path(&prepared.state_dir);
    assert!(lease_path.is_file());
    maintenance.release();
    assert!(!lease_path.exists());
    Ok(())
}

fn assert_fence_direct_helper_invocation_blocked() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let prepared = fenced_prepared(root.path())?;
    let home = tempfile::TempDir::new()?;
    let uid = cu_macos::lease::current_uid();
    let platform = fence_platform(std::process::id(), uid);
    let recording = RecordingActivityLease::acquire_recording(&prepared.state_dir, &platform)?;
    let output = Command::new(env!("CARGO_BIN_EXE_anton-cu"))
        .arg("update")
        .env("ANTON_CU_UPDATE_STATE_DIR", &prepared.state_dir)
        .env("HOME", home.path())
        .env_remove("ANTON_CU_RECORDING_MAINTENANCE_FD")
        .output()?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stdout)?,
        "{\"ok\":false,\"error_code\":\"update_blocked_recording\"}\n"
    );
    assert_eq!(
        fs::read_to_string(prepared.destination.join("Contents/Info.plist"))?,
        fenced_app_plist("0.1.0")
    );
    assert!(prepared.journal_path.is_file());
    assert_eq!(read_auto_upgrade_status(&prepared.state_dir)?, None);
    recording.release();
    Ok(())
}

fn assert_fence_fd_validation() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let prepared = fenced_prepared(root.path())?;
    let uid = cu_macos::lease::current_uid();
    let platform = fence_platform(std::process::id(), uid);
    let maintenance = RecordingActivityLease::acquire_maintenance(&prepared.state_dir, &platform)?;
    let lease_path = fence_lease_path(&prepared.state_dir);
    let lease_file = File::open(&lease_path)?;
    assert_eq!(
        validate_inherited_maintenance(lease_file.as_raw_fd(), &prepared.state_dir, uid),
        Ok(())
    );
    assert_eq!(
        validate_inherited_maintenance(
            lease_file.as_raw_fd(),
            &prepared.state_dir,
            uid.wrapping_add(1)
        ),
        Err(UpdateError::ApplyFailed)
    );
    let other = root.path().join("other.lease");
    fs::write(&other, b"other")?;
    let other_file = File::open(&other)?;
    assert_eq!(
        validate_inherited_maintenance(other_file.as_raw_fd(), &prepared.state_dir, uid),
        Err(UpdateError::ApplyFailed)
    );
    assert_eq!(
        validate_inherited_maintenance(-1, &prepared.state_dir, uid),
        Err(UpdateError::ApplyFailed)
    );
    let missing_state = root.path().join("missing-state");
    assert_eq!(
        validate_inherited_maintenance(lease_file.as_raw_fd(), &missing_state, uid),
        Err(UpdateError::ApplyFailed)
    );
    drop(lease_file);
    maintenance.release();
    assert!(!lease_path.exists());
    Ok(())
}

fn assert_fence_bad_inherited_env_refused() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let prepared = fenced_prepared(root.path())?;
    let home = tempfile::TempDir::new()?;
    let output = Command::new(env!("CARGO_BIN_EXE_anton-cu"))
        .arg("update")
        .env("ANTON_CU_UPDATE_STATE_DIR", &prepared.state_dir)
        .env("HOME", home.path())
        .env("ANTON_CU_RECORDING_MAINTENANCE_FD", "not-a-number")
        .output()?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stdout)?,
        "{\"ok\":false,\"error_code\":\"update_apply_failed\"}\n"
    );
    assert_eq!(
        fs::read_to_string(prepared.destination.join("Contents/Info.plist"))?,
        fenced_app_plist("0.1.0")
    );
    assert!(prepared.journal_path.is_file());
    assert_eq!(read_auto_upgrade_status(&prepared.state_dir)?, None);
    Ok(())
}

fn assert_fence_reused_pid_stale_lease_reclaimed() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let prepared = fenced_prepared(root.path())?;
    let uid = cu_macos::lease::current_uid();
    let recording_path = fence_lease_path(&prepared.state_dir);
    fs::create_dir_all(
        recording_path
            .parent()
            .ok_or_else(|| std::io::Error::other("the lease path has no parent"))?,
    )?;
    fs::write(
        &recording_path,
        serde_json::to_vec(&json!({
            "pid": std::process::id(),
            "startedAt": 1.0,
            "uid": uid,
        }))?,
    )?;

    let result = run_update_with_platform(&prepared.platform, &prepared.state_dir);

    assert_eq!(
        result,
        Ok(UpdateOutcome {
            version: "0.2.0".to_owned()
        })
    );
    assert!(!recording_path.exists());
    assert!(!fence_lease_path(&prepared.state_dir).exists());
    assert!(!prepared.journal_path.exists());
    assert_eq!(
        read_auto_upgrade_status(&prepared.state_dir)?,
        Some(AutoUpgradeStatus::succeeded("0.2.0"))
    );
    Ok(())
}

fn assert_fence_prepare_is_not_blocked_by_live_recording() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    let destination = update_temp_app(root.path())?;
    let state_dir = root.path().join("state");
    let staging = root.path().join("tmp");
    std::fs::create_dir_all(&staging)?;
    let uid = cu_macos::lease::current_uid();
    let pid = std::process::id();
    let platform = fence_platform(pid, uid);
    let recording = RecordingActivityLease::acquire_recording(&state_dir, &platform)?;
    let lease_path = fence_lease_path(&state_dir);
    assert!(lease_path.is_file());

    let update_platform = FakeUpdatePlatform::new(destination);
    let manager = update_fixture_manager(
        root.path(),
        &update_fixture_root(),
        update_platform,
        &state_dir,
        &staging,
        1_700_000_000,
    )?;

    let reply = update_route_prepare(&manager, update_prepare_args())?;

    assert_eq!(
        reply,
        json!({"ok": true, "state": "available", "staged": true})
    );
    assert!(state_dir.join(UPDATE_RECOVERY_FILE).is_file());
    assert_eq!(update_entries(&staging)?.len(), 1);
    assert!(lease_path.is_file());
    let owner: Value = serde_json::from_slice(&std::fs::read(&lease_path)?)?;
    assert_eq!(owner["pid"], json!(pid));
    assert_eq!(owner["kind"], json!("recording"));
    recording.release();
    assert!(!lease_path.exists());
    Ok(())
}

#[test]
fn up07_update_fenced_by_activity() -> Result<(), Box<dyn std::error::Error>> {
    assert_fence_live_recording_blocks_then_release_allows_apply()?;
    assert_fence_second_maintenance_blocks_apply()?;
    assert_fence_direct_helper_invocation_blocked()?;
    assert_fence_fd_validation()?;
    assert_fence_bad_inherited_env_refused()?;
    assert_fence_reused_pid_stale_lease_reclaimed()?;
    assert_fence_prepare_is_not_blocked_by_live_recording()?;
    Ok(())
}

#[test]
fn test_update_cli_not_prepared_prints_json_and_exits_nonzero()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: no journal exists under the override state directory.
    let root = tempfile::TempDir::new()?;
    let state_dir = root.path().join("state");
    let home = tempfile::TempDir::new()?;

    // Act
    let output = Command::new(env!("CARGO_BIN_EXE_anton-cu"))
        .arg("update")
        .env("ANTON_CU_UPDATE_STATE_DIR", &state_dir)
        .env("HOME", home.path())
        .output()?;

    // Assert
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stdout)?,
        "{\"ok\":false,\"error_code\":\"update_not_prepared\"}\n"
    );
    assert!(
        String::from_utf8(output.stderr)?.contains("update failed"),
        "stderr names the update failure"
    );
    assert!(!state_dir.exists());
    Ok(())
}

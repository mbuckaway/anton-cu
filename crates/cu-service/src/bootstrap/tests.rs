// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the install and uninstall lifecycle (RT73).

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use cu_core::paths::{InstallPaths, PathsError};
use cu_core::uds::approval::{ApprovalSecret, ApprovalSecretError};
use cu_core::uds::token::{Token, TokenError};
use cu_macos::launchd::{LaunchAgent, LaunchAgentError, LaunchAgentState};

use super::{
    BootstrapError, BootstrapHook, BootstrapReport, SharedWriter, UninstallReport, bootstrap,
    is_bundled_app, uninstall,
};
use crate::lifecycle::LifecycleHook;

/// The installed application binary path for the bundle guard tests.
const BUNDLED_EXECUTABLE: &str = "/Applications/AntonCU.app/Contents/MacOS/anton-cu";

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

/// Return the permission bits of `path`.
fn mode_of(path: &Path) -> Result<u32, Box<dyn std::error::Error>> {
    let metadata = std::fs::metadata(path)?;
    Ok(metadata.permissions().mode() & 0o777)
}

/// Build a temporary install path under `base/state`.
fn state_paths(base: &tempfile::TempDir) -> InstallPaths {
    InstallPaths::new(base.path().join("state"))
}

/// Build a mock agent whose status reports `NotRegistered` and whose
/// registration succeeds once.
fn registering_agent() -> LaunchAgent {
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
    LaunchAgent::with_backend(Box::new(backend))
}

/// Build a mock agent whose status reports `Registered`.
fn registered_agent() -> LaunchAgent {
    let mut backend = MockLaunchAgentBackend::new();
    backend
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::Registered));
    LaunchAgent::with_backend(Box::new(backend))
}

#[test]
fn test_bootstrap_empty_root_creates_state_and_registers_agent()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let base = tempfile::TempDir::new()?;
    let paths = state_paths(&base);
    let agent = registering_agent();

    // Act
    let result = bootstrap(&paths, &agent);

    // Assert
    assert_eq!(
        result,
        Ok(BootstrapReport {
            created_root: true,
            created_token: true,
            created_approval: true,
            registered_agent: true,
        })
    );
    assert_eq!(mode_of(paths.state_root())?, 0o700);
    let token = std::fs::read(paths.runtime_token())?;
    assert_eq!(mode_of(&paths.runtime_token())?, 0o600);
    assert_eq!(token.len(), 36);
    assert!(cu_core::uds::is_uuid(&String::from_utf8(token.clone())?));
    let approval = std::fs::read(paths.runtime_approval())?;
    assert_eq!(mode_of(&paths.runtime_approval())?, 0o600);
    assert_eq!(approval.len(), 36);
    assert!(cu_core::uds::is_uuid(&String::from_utf8(approval.clone())?));
    assert_ne!(approval, token);
    assert_eq!(paths.read_token()?.as_bytes(), token.as_slice());
    assert_eq!(paths.read_approval()?.as_bytes(), approval.as_slice());
    Ok(())
}

#[test]
fn test_bootstrap_existing_state_skips_creation_and_registration()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let base = tempfile::TempDir::new()?;
    let paths = state_paths(&base);
    paths.write_token(&Token::new())?;
    paths.write_approval(&ApprovalSecret::new())?;
    let token = std::fs::read(paths.runtime_token())?;
    let approval = std::fs::read(paths.runtime_approval())?;
    let agent = registered_agent();

    // Act
    let result = bootstrap(&paths, &agent);

    // Assert
    assert_eq!(
        result,
        Ok(BootstrapReport {
            created_root: false,
            created_token: false,
            created_approval: false,
            registered_agent: false,
        })
    );
    assert_eq!(std::fs::read(paths.runtime_token())?, token);
    assert_eq!(std::fs::read(paths.runtime_approval())?, approval);
    Ok(())
}

#[test]
fn test_bootstrap_existing_root_creates_missing_token_and_approval()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the state root exists but holds no runtime files.
    let base = tempfile::TempDir::new()?;
    let paths = state_paths(&base);
    paths.ensure_root()?;
    let agent = registering_agent();

    // Act
    let result = bootstrap(&paths, &agent);

    // Assert
    assert_eq!(
        result,
        Ok(BootstrapReport {
            created_root: false,
            created_token: true,
            created_approval: true,
            registered_agent: true,
        })
    );
    Ok(())
}

#[test]
fn test_bootstrap_existing_token_creates_missing_approval() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange: only the token exists.
    let base = tempfile::TempDir::new()?;
    let paths = state_paths(&base);
    paths.write_token(&Token::new())?;
    let agent = registered_agent();

    // Act
    let result = bootstrap(&paths, &agent);

    // Assert
    assert_eq!(
        result,
        Ok(BootstrapReport {
            created_root: false,
            created_token: false,
            created_approval: true,
            registered_agent: false,
        })
    );
    Ok(())
}

#[test]
fn test_bootstrap_root_is_a_file_returns_paths_error() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the state root path is a regular file.
    let base = tempfile::TempDir::new()?;
    let file = base.path().join("state");
    std::fs::write(&file, b"not a directory")?;
    let paths = InstallPaths::new(&file);
    let agent = LaunchAgent::with_backend(Box::new(MockLaunchAgentBackend::new()));

    // Act
    let result = bootstrap(&paths, &agent);

    // Assert
    assert_eq!(
        result,
        Err(BootstrapError::Paths(PathsError::Io(
            std::io::ErrorKind::AlreadyExists
        )))
    );
    Ok(())
}

#[test]
fn test_bootstrap_wrong_token_mode_returns_paths_error() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let base = tempfile::TempDir::new()?;
    let paths = state_paths(&base);
    paths.write_token(&Token::new())?;
    let mode = 0o644;
    std::fs::set_permissions(paths.runtime_token(), std::fs::Permissions::from_mode(mode))?;
    let agent = LaunchAgent::with_backend(Box::new(MockLaunchAgentBackend::new()));

    // Act
    let result = bootstrap(&paths, &agent);

    // Assert
    assert_eq!(
        result,
        Err(BootstrapError::Paths(PathsError::TokenMode { mode }))
    );
    Ok(())
}

#[test]
fn test_bootstrap_malformed_token_returns_paths_error() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let base = tempfile::TempDir::new()?;
    let paths = state_paths(&base);
    paths.ensure_root()?;
    std::fs::write(paths.runtime_token(), b"short")?;
    std::fs::set_permissions(
        paths.runtime_token(),
        std::fs::Permissions::from_mode(0o600),
    )?;
    let agent = LaunchAgent::with_backend(Box::new(MockLaunchAgentBackend::new()));

    // Act
    let result = bootstrap(&paths, &agent);

    // Assert
    assert_eq!(
        result,
        Err(BootstrapError::Paths(PathsError::Token(
            TokenError::Short { found: 5 }
        )))
    );
    Ok(())
}

#[test]
fn test_bootstrap_wrong_approval_mode_returns_paths_error() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let base = tempfile::TempDir::new()?;
    let paths = state_paths(&base);
    paths.write_token(&Token::new())?;
    paths.write_approval(&ApprovalSecret::new())?;
    let mode = 0o644;
    std::fs::set_permissions(
        paths.runtime_approval(),
        std::fs::Permissions::from_mode(mode),
    )?;
    let agent = LaunchAgent::with_backend(Box::new(MockLaunchAgentBackend::new()));

    // Act
    let result = bootstrap(&paths, &agent);

    // Assert
    assert_eq!(
        result,
        Err(BootstrapError::Paths(PathsError::ApprovalMode { mode }))
    );
    Ok(())
}

#[test]
fn test_bootstrap_malformed_approval_returns_paths_error() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let base = tempfile::TempDir::new()?;
    let paths = state_paths(&base);
    paths.write_token(&Token::new())?;
    paths.ensure_root()?;
    std::fs::write(paths.runtime_approval(), b"bad")?;
    std::fs::set_permissions(
        paths.runtime_approval(),
        std::fs::Permissions::from_mode(0o600),
    )?;
    let agent = LaunchAgent::with_backend(Box::new(MockLaunchAgentBackend::new()));

    // Act
    let result = bootstrap(&paths, &agent);

    // Assert
    assert_eq!(
        result,
        Err(BootstrapError::Paths(PathsError::Approval(
            ApprovalSecretError::Short { found: 3 }
        )))
    );
    Ok(())
}

#[test]
fn test_bootstrap_token_write_failure_returns_paths_error() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange: a dangling token symlink makes the token write fail.
    let base = tempfile::TempDir::new()?;
    let paths = state_paths(&base);
    paths.ensure_root()?;
    let target = base.path().join("missing").join("token");
    std::os::unix::fs::symlink(&target, paths.runtime_token())?;
    let agent = LaunchAgent::with_backend(Box::new(MockLaunchAgentBackend::new()));

    // Act
    let result = bootstrap(&paths, &agent);

    // Assert
    assert_eq!(
        result,
        Err(BootstrapError::Paths(PathsError::Io(
            std::io::ErrorKind::NotFound
        )))
    );
    Ok(())
}

#[test]
fn test_bootstrap_approval_write_failure_returns_paths_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a valid token and a dangling approval symlink make the approval write fail.
    let base = tempfile::TempDir::new()?;
    let paths = state_paths(&base);
    paths.write_token(&Token::new())?;
    let target = base.path().join("missing").join("approval");
    std::os::unix::fs::symlink(&target, paths.runtime_approval())?;
    let agent = LaunchAgent::with_backend(Box::new(MockLaunchAgentBackend::new()));

    // Act
    let result = bootstrap(&paths, &agent);

    // Assert
    assert_eq!(
        result,
        Err(BootstrapError::Paths(PathsError::Io(
            std::io::ErrorKind::NotFound
        )))
    );
    Ok(())
}

#[test]
fn test_bootstrap_status_failure_returns_launch_agent_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let base = tempfile::TempDir::new()?;
    let paths = state_paths(&base);
    let mut backend = MockLaunchAgentBackend::new();
    backend
        .expect_status()
        .with()
        .times(1)
        .returning(|| Err(LaunchAgentError::LaunchdFailure));
    let agent = LaunchAgent::with_backend(Box::new(backend));

    // Act
    let result = bootstrap(&paths, &agent);

    // Assert
    assert_eq!(
        result,
        Err(BootstrapError::LaunchAgent(
            LaunchAgentError::LaunchdFailure
        ))
    );
    Ok(())
}

#[test]
fn test_bootstrap_registration_failure_returns_launch_agent_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let base = tempfile::TempDir::new()?;
    let paths = state_paths(&base);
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
fn test_bootstrap_uninstall_registered_agent_unregisters_and_keeps_recordings()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let recording = root
        .path()
        .join("recordings")
        .join("session-1")
        .join("session.json");
    std::fs::create_dir_all(
        recording
            .parent()
            .ok_or_else(|| std::io::Error::other("the recording has no parent"))?,
    )?;
    std::fs::write(&recording, b"{\"session\":1}")?;
    let mut backend = MockLaunchAgentBackend::new();
    backend
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::Registered));
    backend
        .expect_unregister()
        .with()
        .times(1)
        .returning(|| Ok(()));
    let agent = LaunchAgent::with_backend(Box::new(backend));

    // Act
    let result = uninstall(&paths, &agent);

    // Assert
    assert_eq!(
        result,
        Ok(UninstallReport {
            unregistered_agent: true,
            recordings_retained: true,
        })
    );
    assert_eq!(std::fs::read(&recording)?, b"{\"session\":1}");
    assert!(paths.state_root().is_dir());
    Ok(())
}

#[test]
fn test_bootstrap_uninstall_not_registered_agent_skips_unregister()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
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
    Ok(())
}

#[test]
fn test_bootstrap_uninstall_status_failure_returns_launch_agent_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let mut backend = MockLaunchAgentBackend::new();
    backend
        .expect_status()
        .with()
        .times(1)
        .returning(|| Err(LaunchAgentError::LaunchdFailure));
    let agent = LaunchAgent::with_backend(Box::new(backend));

    // Act
    let result = uninstall(&paths, &agent);

    // Assert
    assert_eq!(
        result,
        Err(BootstrapError::LaunchAgent(
            LaunchAgentError::LaunchdFailure
        ))
    );
    Ok(())
}

#[test]
fn test_bootstrap_uninstall_unregister_failure_returns_launch_agent_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let mut backend = MockLaunchAgentBackend::new();
    backend
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::Registered));
    backend
        .expect_unregister()
        .with()
        .times(1)
        .returning(|| Err(LaunchAgentError::NotAllowed));
    let agent = LaunchAgent::with_backend(Box::new(backend));

    // Act
    let result = uninstall(&paths, &agent);

    // Assert
    assert_eq!(
        result,
        Err(BootstrapError::LaunchAgent(LaunchAgentError::NotAllowed))
    );
    Ok(())
}

#[test]
fn test_bootstrap_is_bundled_app_installed_path_returns_true() {
    // Arrange
    let executable = Path::new(BUNDLED_EXECUTABLE);

    // Act
    let bundled = is_bundled_app(executable);

    // Assert
    assert!(bundled);
}

#[test]
fn test_bootstrap_is_bundled_app_temp_prefix_returns_true() {
    // Arrange
    let executable = Path::new("/tmp/prefix/AntonCU.app/Contents/MacOS/anton-cu");

    // Act
    let bundled = is_bundled_app(executable);

    // Assert
    assert!(bundled);
}

#[test]
fn test_bootstrap_is_bundled_app_dev_binary_returns_false() {
    // Arrange
    let executable = Path::new("target/debug/anton-cu");

    // Act
    let bundled = is_bundled_app(executable);

    // Assert
    assert!(!bundled);
}

#[test]
fn test_bootstrap_is_bundled_app_empty_path_returns_false() {
    // Arrange
    let executable = Path::new("");

    // Act
    let bundled = is_bundled_app(executable);

    // Assert
    assert!(!bundled);
}

#[test]
fn test_bootstrap_is_bundled_app_single_component_returns_false() {
    // Arrange
    let executable = Path::new("anton-cu");

    // Act
    let bundled = is_bundled_app(executable);

    // Assert
    assert!(!bundled);
}

#[test]
fn test_bootstrap_is_bundled_app_two_components_returns_false() {
    // Arrange
    let executable = Path::new("a/anton-cu");

    // Act
    let bundled = is_bundled_app(executable);

    // Assert
    assert!(!bundled);
}

#[test]
fn test_bootstrap_is_bundled_app_missing_executable_returns_false() {
    // Arrange
    let executable = Path::new("/Applications/AntonCU.app/Contents/MacOS");

    // Act
    let bundled = is_bundled_app(executable);

    // Assert
    assert!(!bundled);
}

#[test]
fn test_bootstrap_is_bundled_app_wrong_parent_name_returns_false() {
    // Arrange
    let executable = Path::new("/Applications/AntonCU.app/Contents/Resources/anton-cu");

    // Act
    let bundled = is_bundled_app(executable);

    // Assert
    assert!(!bundled);
}

#[test]
fn test_bootstrap_is_bundled_app_wrong_contents_name_returns_false() {
    // Arrange
    let executable = Path::new("/Applications/AntonCU.app/Other/MacOS/anton-cu");

    // Act
    let bundled = is_bundled_app(executable);

    // Assert
    assert!(!bundled);
}

#[test]
fn test_bootstrap_is_bundled_app_wrong_bundle_suffix_returns_false() {
    // Arrange
    let executable = Path::new("/Applications/Anton/Contents/MacOS/anton-cu");

    // Act
    let bundled = is_bundled_app(executable);

    // Assert
    assert!(!bundled);
}

#[test]
fn test_bootstrap_hook_bundled_app_registers_agent_on_startup()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let base = tempfile::TempDir::new()?;
    let paths = state_paths(&base);
    let agent = registering_agent();
    let mut out = Vec::new();

    // Act
    {
        let mut hook = BootstrapHook::new(paths.clone(), agent, &mut out)
            .with_executable(PathBuf::from(BUNDLED_EXECUTABLE));
        hook.on_startup();
    }

    // Assert
    assert_eq!(out, Vec::<u8>::new());
    assert!(paths.runtime_token().is_file());
    Ok(())
}

#[test]
fn test_bootstrap_hook_bundled_app_logs_failure_to_stderr() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let base = tempfile::TempDir::new()?;
    let paths = state_paths(&base);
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
    let mut out = Vec::new();

    // Act
    {
        let mut hook = BootstrapHook::new(paths.clone(), agent, &mut out)
            .with_executable(PathBuf::from(BUNDLED_EXECUTABLE));
        hook.on_startup();
    }

    // Assert
    assert_eq!(
        String::from_utf8(out)?,
        "anton-cu bootstrap failed: the launch agent failed: launch agent is not allowed\n"
    );
    assert!(paths.runtime_token().is_file());
    Ok(())
}

#[test]
fn test_bootstrap_hook_unbundled_binary_skips_bootstrap() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let base = tempfile::TempDir::new()?;
    let paths = state_paths(&base);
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

    // Act
    {
        let mut hook = BootstrapHook::new(paths.clone(), agent, &mut out)
            .with_executable(PathBuf::from("target/debug/anton-cu"));
        hook.on_startup();
    }

    // Assert
    assert_eq!(out, Vec::<u8>::new());
    assert!(!paths.state_root().exists());
    Ok(())
}

#[test]
fn test_bootstrap_hook_on_shutdown_is_a_noop() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let base = tempfile::TempDir::new()?;
    let paths = state_paths(&base);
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
    backend
        .expect_unregister()
        .with()
        .times(0)
        .returning(|| Ok(()));
    let agent = LaunchAgent::with_backend(Box::new(backend));
    let mut out = Vec::new();

    // Act
    {
        let mut hook = BootstrapHook::new(paths.clone(), agent, &mut out)
            .with_executable(PathBuf::from(BUNDLED_EXECUTABLE));
        hook.on_shutdown();
    }

    // Assert
    assert_eq!(out, Vec::<u8>::new());
    assert!(!paths.state_root().exists());
    Ok(())
}

#[test]
fn test_bootstrap_error_display_names_paths_and_launch_agent_messages() {
    // Arrange
    let paths_error = BootstrapError::Paths(PathsError::MissingRoot);
    let agent_error = BootstrapError::LaunchAgent(LaunchAgentError::NotAllowed);

    // Act
    let paths_message = paths_error.to_string();
    let agent_message = agent_error.to_string();

    // Assert
    assert_eq!(
        paths_message,
        "the install state failed: the state root does not exist"
    );
    assert_eq!(
        agent_message,
        "the launch agent failed: launch agent is not allowed"
    );
}

#[test]
fn test_bootstrap_error_from_paths_error_wraps_variant() {
    // Arrange
    let error = PathsError::MissingRoot;

    // Act
    let wrapped = BootstrapError::from(error);

    // Assert
    assert_eq!(wrapped, BootstrapError::Paths(PathsError::MissingRoot));
}

#[test]
fn test_bootstrap_error_from_launch_agent_error_wraps_variant() {
    // Arrange
    let error = LaunchAgentError::LaunchdFailure;

    // Act
    let wrapped = BootstrapError::from(error);

    // Assert
    assert_eq!(
        wrapped,
        BootstrapError::LaunchAgent(LaunchAgentError::LaunchdFailure)
    );
}

#[test]
fn test_bootstrap_shared_writer_clones_write_the_same_stream()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut writer = SharedWriter::new(Vec::<u8>::new());
    let mut clone = writer.clone();

    // Act
    writer.write_all(b"first")?;
    clone.write_all(b"second")?;
    clone.flush()?;
    let bytes = match writer.inner.lock() {
        Ok(guard) => guard.clone(),
        Err(poisoned) => poisoned.into_inner().clone(),
    };

    // Assert
    assert_eq!(bytes, b"firstsecond".to_vec());
    Ok(())
}

#[test]
fn test_bootstrap_shared_writer_recovers_after_poisoned_lock()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let shared = SharedWriter::new(Vec::<u8>::new());
    let inner = Arc::clone(&shared.inner);
    let poisoned = std::thread::scope(|scope| {
        let handle = scope.spawn(move || {
            let _guard = inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            panic!("poison the shared output");
        });
        handle.join().is_err()
    });
    assert!(poisoned, "the helper thread poisons the shared output");
    let mut writer = shared;

    // Act
    writer.write_all(b"after-poison")?;
    writer.flush()?;
    let bytes = match writer.inner.lock() {
        Ok(guard) => guard.clone(),
        Err(poisoned) => poisoned.into_inner().clone(),
    };

    // Assert
    assert_eq!(bytes, b"after-poison".to_vec());
    Ok(())
}

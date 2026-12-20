// SPDX-License-Identifier: LicenseRef-Proprietary

//! The install and uninstall lifecycle (RT73).
//!
//! First launch creates the 0700 state root, the 0600 runtime token and the
//! 0600 approval secret when they are absent, then registers the per-user
//! launch agent when it is not registered. Uninstall removes the launch agent
//! and keeps every recording and state file. Neither operation reads or writes
//! the original KimiCU state directory.

use std::ffi::OsStr;
use std::fmt;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use cu_core::paths::{InstallPaths, PathsError};
use cu_core::uds::approval::ApprovalSecret;
use cu_core::uds::token::Token;
use cu_macos::launchd::{LaunchAgent, LaunchAgentError, LaunchAgentState};

use crate::lifecycle::LifecycleHook;

/// The suffix of an application bundle directory.
const APP_SUFFIX: &str = ".app";

/// The bundle contents directory name.
const CONTENTS_DIR: &str = "Contents";

/// The bundle executable directory name.
const MACOS_DIR: &str = "MacOS";

/// The startup failure line written to stderr when bootstrap fails.
const BOOTSTRAP_FAILED_PREFIX: &str = "anton-cu bootstrap failed: ";

/// What a first-launch bootstrap created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BootstrapReport {
    /// Whether bootstrap created the state root.
    pub created_root: bool,
    /// Whether bootstrap created the runtime token.
    pub created_token: bool,
    /// Whether bootstrap created the approval secret.
    pub created_approval: bool,
    /// Whether bootstrap registered the launch agent.
    pub registered_agent: bool,
}

/// What an uninstall removed or kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UninstallReport {
    /// Whether uninstall unregistered the launch agent.
    pub unregistered_agent: bool,
    /// Whether the recordings root stayed in place.
    pub recordings_retained: bool,
}

/// Why an install or uninstall lifecycle step failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BootstrapError {
    /// A state path operation failed.
    Paths(PathsError),
    /// A launch agent operation failed.
    LaunchAgent(LaunchAgentError),
}

impl fmt::Display for BootstrapError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Paths(error) => write!(formatter, "the install state failed: {error}"),
            Self::LaunchAgent(error) => write!(formatter, "the launch agent failed: {error}"),
        }
    }
}

impl std::error::Error for BootstrapError {}

impl From<PathsError> for BootstrapError {
    fn from(error: PathsError) -> Self {
        Self::Paths(error)
    }
}

impl From<LaunchAgentError> for BootstrapError {
    fn from(error: LaunchAgentError) -> Self {
        Self::LaunchAgent(error)
    }
}

/// Create the missing state files and register a missing launch agent.
///
/// Bootstrap reads the existing token and approval files first, then creates
/// the 0700 state root. A missing root, token or approval file is created with
/// its frozen mode. It registers the launch agent only when its status is
/// [`LaunchAgentState::NotRegistered`].
///
/// # Errors
///
/// Return [`BootstrapError::Paths`] when a state file cannot be read, created
/// or written, and [`BootstrapError::LaunchAgent`] when the launch agent status
/// or registration fails.
pub fn bootstrap(
    paths: &InstallPaths,
    agent: &LaunchAgent,
) -> Result<BootstrapReport, BootstrapError> {
    let existing_token = paths.read_token();
    let existing_approval = paths.read_approval();
    let root_existed = paths.state_root().is_dir();
    paths.ensure_root()?;
    let created_token = ensure_token_file(paths, existing_token)?;
    let created_approval = ensure_approval_file(paths, existing_approval)?;
    let registered_agent = ensure_agent_registered(agent)?;
    Ok(BootstrapReport {
        created_root: !root_existed,
        created_token,
        created_approval,
        registered_agent,
    })
}

/// Create the token file when `existing` reports a missing token.
///
/// # Errors
///
/// Return [`BootstrapError::Paths`] when the existing token is invalid or the
/// new token cannot be written.
fn ensure_token_file(
    paths: &InstallPaths,
    existing: Result<Token, PathsError>,
) -> Result<bool, BootstrapError> {
    match existing {
        Ok(_) => Ok(false),
        Err(PathsError::MissingRoot | PathsError::Io(io::ErrorKind::NotFound)) => {
            paths.write_token(&Token::new())?;
            Ok(true)
        }
        Err(error) => Err(BootstrapError::Paths(error)),
    }
}

/// Create the approval secret when `existing` reports a missing secret.
///
/// # Errors
///
/// Return [`BootstrapError::Paths`] when the existing secret is invalid or the
/// new secret cannot be written.
fn ensure_approval_file(
    paths: &InstallPaths,
    existing: Result<ApprovalSecret, PathsError>,
) -> Result<bool, BootstrapError> {
    match existing {
        Ok(_) => Ok(false),
        Err(PathsError::MissingRoot | PathsError::Io(io::ErrorKind::NotFound)) => {
            paths.write_approval(&ApprovalSecret::new())?;
            Ok(true)
        }
        Err(error) => Err(BootstrapError::Paths(error)),
    }
}

/// Register the launch agent when it is not registered.
///
/// # Errors
///
/// Return [`BootstrapError::LaunchAgent`] when the status check or registration
/// fails.
fn ensure_agent_registered(agent: &LaunchAgent) -> Result<bool, BootstrapError> {
    match agent.status()? {
        LaunchAgentState::Registered => Ok(false),
        LaunchAgentState::NotRegistered => {
            agent.register()?;
            Ok(true)
        }
    }
}

/// Unregister the launch agent and keep every recording and state file.
///
/// Recordings under `<state_root>/recordings/` stay in place. Only the
/// separate `recording.discard` operation with `confirm: true` removes one
/// session (RE8). This function never touches the original KimiCU state
/// directory.
///
/// # Errors
///
/// Return [`BootstrapError::LaunchAgent`] when the launch agent status or
/// unregistration fails.
pub fn uninstall(
    _paths: &InstallPaths,
    agent: &LaunchAgent,
) -> Result<UninstallReport, BootstrapError> {
    let unregistered_agent = match agent.status()? {
        LaunchAgentState::Registered => {
            agent.unregister()?;
            true
        }
        LaunchAgentState::NotRegistered => false,
    };
    Ok(UninstallReport {
        unregistered_agent,
        recordings_retained: true,
    })
}

/// Return true when `executable` sits in a `.app` bundle's `Contents/MacOS` directory.
///
/// A bare development binary such as `target/debug/anton-cu` returns false.
#[must_use]
pub fn is_bundled_app(executable: &Path) -> bool {
    let Some(macos) = executable.parent() else {
        return false;
    };
    let Some(contents) = macos.parent() else {
        return false;
    };
    let Some(bundle) = contents.parent() else {
        return false;
    };
    let Some(name) = bundle.file_name() else {
        return false;
    };
    if macos.file_name() != Some(OsStr::new(MACOS_DIR)) {
        return false;
    }
    if contents.file_name() != Some(OsStr::new(CONTENTS_DIR)) {
        return false;
    }
    name.to_string_lossy().ends_with(APP_SUFFIX)
}

/// The install hook that bootstraps the state and launch agent at startup.
pub struct BootstrapHook<W: Write> {
    paths: InstallPaths,
    agent: LaunchAgent,
    executable: PathBuf,
    out: W,
}

impl<W: Write> BootstrapHook<W> {
    /// Build the hook over the state `paths`, the launch `agent` and the output writer.
    #[must_use]
    pub fn new(paths: InstallPaths, agent: LaunchAgent, out: W) -> Self {
        Self {
            paths,
            agent,
            executable: PathBuf::new(),
            out,
        }
    }

    /// Return the hook with `executable` as the running binary path.
    #[must_use]
    pub fn with_executable(mut self, executable: PathBuf) -> Self {
        self.executable = executable;
        self
    }
}

impl<W: Write> LifecycleHook for BootstrapHook<W> {
    fn on_startup(&mut self) {
        if !is_bundled_app(&self.executable) {
            return;
        }
        if let Err(error) = bootstrap(&self.paths, &self.agent) {
            let _ = writeln!(self.out, "{BOOTSTRAP_FAILED_PREFIX}{error}");
            let _ = self.out.flush();
        }
    }

    fn on_shutdown(&mut self) {}
}

/// A writer shared between the server output and the install hook.
pub struct SharedWriter<W: Write> {
    inner: Arc<Mutex<W>>,
}

impl<W: Write> SharedWriter<W> {
    /// Wrap `writer` so that clones write to the same stream.
    #[must_use]
    pub fn new(writer: W) -> Self {
        Self {
            inner: Arc::new(Mutex::new(writer)),
        }
    }
}

impl<W: Write> Clone for SharedWriter<W> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<W: Write> Write for SharedWriter<W> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .write(buffer)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .flush()
    }
}

#[cfg(test)]
mod tests;

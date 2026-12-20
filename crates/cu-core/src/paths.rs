// SPDX-License-Identifier: LicenseRef-Proprietary

//! The state path seam.
//!
//! The service keeps the state root and the runtime files under it. The root is
//! `~/Library/Application Support/AntonCU` (D-06; RD-11), and every runtime
//! file is `0600`.

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::uds::approval::{ApprovalSecret, ApprovalSecretError};
use crate::uds::token::{Token, TokenError, TokenFileError};

/// The environment variable that overrides the state root for tests and development.
pub const DATA_DIR_ENV: &str = "ANTON_CU_DATA_DIR";

/// The mode of the state root: only the user may read, write or enter it.
pub const ROOT_MODE: u32 = 0o700;

/// The mode of the runtime files: only the user may read or write them.
pub const FILE_MODE: u32 = 0o600;

/// The permission bits of a file mode.
const MODE_MASK: u32 = 0o777;

/// The runtime socket file name.
const SOCKET_NAME: &str = "runtime.sock";

/// The runtime token file name.
const TOKEN_NAME: &str = "runtime.token";

/// The distinct approval secret file name, mirroring `approvalTokenPath`.
const APPROVAL_NAME: &str = "runtime.approval";

/// The single-instance lock file name.
const LOCK_NAME: &str = "runtime.sock.lock";

/// Resolve the state and runtime paths.
///
/// The service keeps the state root and the runtime files under it. Tests
/// inject a fake, so no test writes to the real state directory.
pub trait Paths {
    /// Return the state root directory.
    fn state_root(&self) -> PathBuf;

    /// Return the runtime socket path.
    fn runtime_socket(&self) -> PathBuf;
}

/// The per-user install paths under `~/Library/Application Support/AntonCU`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallPaths {
    root: PathBuf,
}

impl InstallPaths {
    /// Build the paths from an explicit state root.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Resolve the state root from the override or from `home`.
    ///
    /// `lookup` receives `ANTON_CU_DATA_DIR`. An absent or empty value falls
    /// back to `home/Library/Application Support/AntonCU`. Tests pass a
    /// closure instead of touching the process environment.
    #[must_use]
    pub fn resolve(lookup: impl FnOnce(&str) -> Option<String>, home: &Path) -> Self {
        let root = lookup(DATA_DIR_ENV)
            .filter(|value| !value.is_empty())
            .map_or_else(|| default_root(home), PathBuf::from);
        Self { root }
    }

    /// Return the state root directory.
    #[must_use]
    pub fn state_root(&self) -> &Path {
        &self.root
    }

    /// Return the runtime socket path.
    #[must_use]
    pub fn runtime_socket(&self) -> PathBuf {
        self.root.join(SOCKET_NAME)
    }

    /// Return the runtime token path.
    #[must_use]
    pub fn runtime_token(&self) -> PathBuf {
        self.root.join(TOKEN_NAME)
    }

    /// Return the distinct approval secret path.
    #[must_use]
    pub fn runtime_approval(&self) -> PathBuf {
        self.root.join(APPROVAL_NAME)
    }

    /// Return the single-instance lock path.
    #[must_use]
    pub fn runtime_lock(&self) -> PathBuf {
        self.root.join(LOCK_NAME)
    }

    /// Return the settings file path.
    #[must_use]
    pub fn settings(&self) -> PathBuf {
        self.root.join(crate::access::SETTINGS_FILE)
    }

    /// Return the desktop-access file path.
    #[must_use]
    pub fn desktop_access(&self) -> PathBuf {
        self.root.join(crate::access::DESKTOP_ACCESS_FILE)
    }

    /// Create the state root with mode 0700.
    ///
    /// # Errors
    ///
    /// Return `PathsError::Io` when the root cannot be created or its mode
    /// cannot be set.
    pub fn ensure_root(&self) -> Result<(), PathsError> {
        fs::create_dir_all(&self.root).map_err(PathsError::from_io)?;
        fs::set_permissions(&self.root, fs::Permissions::from_mode(ROOT_MODE))
            .map_err(PathsError::from_io)
    }

    /// Create or replace the token file with mode 0600.
    ///
    /// The token bytes are written verbatim and never logged.
    ///
    /// # Errors
    ///
    /// Return `PathsError::Io` when the root or the file cannot be written.
    pub fn write_token(&self, token: &Token) -> Result<(), PathsError> {
        let path = self.runtime_token();
        self.write_runtime_file(&path, token.as_bytes())
    }

    /// Create or replace the approval secret file with mode 0600.
    ///
    /// The secret bytes are written verbatim and never logged.
    ///
    /// # Errors
    ///
    /// Return `PathsError::Io` when the root or the file cannot be written.
    pub fn write_approval(&self, secret: &ApprovalSecret) -> Result<(), PathsError> {
        let path = self.runtime_approval();
        self.write_runtime_file(&path, secret.as_bytes())
    }

    /// Write one 0600 runtime file below the state root.
    fn write_runtime_file(&self, path: &Path, bytes: &[u8]) -> Result<(), PathsError> {
        self.ensure_root()?;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(FILE_MODE)
            .open(path)
            .map_err(PathsError::from_io)?;
        file.write_all(bytes).map_err(PathsError::from_io)?;
        file.set_permissions(fs::Permissions::from_mode(FILE_MODE))
            .map_err(PathsError::from_io)
    }

    /// Create the single-instance lock file with mode 0600.
    ///
    /// The advisory lock itself lands with the single-instance task. This
    /// method creates and permissions `runtime.sock.lock` so the path exists
    /// from the first run (RT12, D-06).
    ///
    /// # Errors
    ///
    /// Return `PathsError::Io` when the root or the file cannot be created.
    pub fn ensure_lock(&self) -> Result<(), PathsError> {
        self.ensure_root()?;
        let path = self.runtime_lock();
        let file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(FILE_MODE)
            .open(&path)
            .map_err(PathsError::from_io)?;
        file.set_permissions(fs::Permissions::from_mode(FILE_MODE))
            .map_err(PathsError::from_io)
    }

    /// Read the token, refusing trailing data and a mode other than 0600.
    ///
    /// # Errors
    ///
    /// Return `PathsError::MissingRoot` when the state root is absent,
    /// `PathsError::TokenMode` when the file mode is not 0600,
    /// `PathsError::Token` for a malformed token, and `PathsError::Io` when the
    /// file cannot be read.
    pub fn read_token(&self) -> Result<Token, PathsError> {
        if !self.root.is_dir() {
            return Err(PathsError::MissingRoot);
        }
        let path = self.runtime_token();
        let metadata = fs::metadata(&path).map_err(PathsError::from_io)?;
        let mode = metadata.permissions().mode() & MODE_MASK;
        if mode != FILE_MODE {
            return Err(PathsError::TokenMode { mode });
        }
        crate::uds::token::load(&path).map_err(PathsError::from_token_file)
    }

    /// Read the approval secret, refusing trailing data and a mode other than 0600.
    ///
    /// # Errors
    ///
    /// Return `PathsError::MissingRoot` when the state root is absent,
    /// `PathsError::ApprovalMode` when the file mode is not 0600,
    /// `PathsError::Approval` for a malformed secret, and `PathsError::Io` when
    /// the file cannot be read.
    pub fn read_approval(&self) -> Result<ApprovalSecret, PathsError> {
        if !self.root.is_dir() {
            return Err(PathsError::MissingRoot);
        }
        let path = self.runtime_approval();
        let metadata = fs::metadata(&path).map_err(PathsError::from_io)?;
        let mode = metadata.permissions().mode() & MODE_MASK;
        if mode != FILE_MODE {
            return Err(PathsError::ApprovalMode { mode });
        }
        let bytes = fs::read(&path).map_err(PathsError::from_io)?;
        ApprovalSecret::parse(&bytes).map_err(PathsError::Approval)
    }
}

impl Paths for InstallPaths {
    fn state_root(&self) -> PathBuf {
        self.root.clone()
    }

    fn runtime_socket(&self) -> PathBuf {
        self.root.join(SOCKET_NAME)
    }
}

/// Return the default per-user state root.
fn default_root(home: &Path) -> PathBuf {
    home.join("Library")
        .join("Application Support")
        .join("AntonCU")
}

/// A typed state-path failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathsError {
    /// A file operation failed.
    Io(io::ErrorKind),
    /// The state root does not exist.
    MissingRoot,
    /// The token file mode was not 0600.
    TokenMode { mode: u32 },
    /// The token file did not hold a 36-byte UUID.
    Token(TokenError),
    /// The approval file mode was not 0600.
    ApprovalMode { mode: u32 },
    /// The approval file did not hold a 36-byte UUID.
    Approval(ApprovalSecretError),
}

impl PathsError {
    /// Map an I/O failure to its error kind.
    fn from_io(error: io::Error) -> Self {
        Self::Io(error.kind())
    }

    /// Map a token-file load failure to the state-path error.
    fn from_token_file(error: TokenFileError) -> Self {
        match error {
            TokenFileError::Io(kind) => Self::Io(kind),
            TokenFileError::Token(error) => Self::Token(error),
        }
    }
}

impl fmt::Display for PathsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(kind) => write!(formatter, "a state file operation failed: {kind:?}"),
            Self::MissingRoot => formatter.write_str("the state root does not exist"),
            Self::TokenMode { mode } => {
                write!(formatter, "the token file mode is {mode:o}, not 600")
            }
            Self::Token(error) => write!(formatter, "the token file is invalid: {error}"),
            Self::ApprovalMode { mode } => {
                write!(formatter, "the approval file mode is {mode:o}, not 600")
            }
            Self::Approval(error) => {
                write!(formatter, "the approval file is invalid: {error}")
            }
        }
    }
}

impl std::error::Error for PathsError {}

#[cfg(test)]
mod tests;

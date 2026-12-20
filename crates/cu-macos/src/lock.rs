// SPDX-License-Identifier: LicenseRef-Proprietary

//! The single-instance lock over `runtime.sock.lock`.
//!
//! The lock is an advisory `flock` on an open file descriptor. The kernel
//! releases the lock when the descriptor closes, so a `SIGKILL` never leaves a
//! stale lock behind (D-06; RT70). The lock file itself is never a liveness
//! signal.

use std::fmt;
use std::fs::{File, OpenOptions, Permissions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

/// The mode of the lock file: only the user may read or write it.
const LOCK_FILE_MODE: u32 = 0o600;

/// A held single-instance lock.
///
/// Dropping the value closes the file descriptor and releases the `flock`.
#[derive(Debug)]
pub struct SingleInstanceLock {
    _file: File,
}

impl SingleInstanceLock {
    /// Create or open the lock file at `path` and take a non-blocking exclusive lock.
    ///
    /// # Errors
    ///
    /// Return [`LockError::Held`] when another open file description already
    /// holds the lock, and [`LockError::Io`] when the file cannot be opened,
    /// permissioned or locked.
    pub fn acquire(path: &Path) -> Result<Self, LockError> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(LOCK_FILE_MODE)
            .open(path)
            .map_err(|error| LockError::Io(error.kind()))?;
        file.set_permissions(Permissions::from_mode(LOCK_FILE_MODE))
            .map_err(|error| LockError::Io(error.kind()))?;
        let locked = crate::ffi::flock_exclusive_nonblocking(file.as_raw_fd())
            .map_err(|error| LockError::Io(error.kind()))?;
        if !locked {
            return Err(LockError::Held);
        }
        Ok(Self { _file: file })
    }
}

/// Why the single-instance lock could not be taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockError {
    /// Another open file description already holds the lock.
    Held,
    /// The lock file could not be opened, permissioned or locked.
    Io(io::ErrorKind),
}

impl fmt::Display for LockError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Held => {
                formatter.write_str("the single-instance lock is held by another instance")
            }
            Self::Io(kind) => {
                write!(
                    formatter,
                    "the single-instance lock operation failed: {kind:?}"
                )
            }
        }
    }
}

impl std::error::Error for LockError {}

#[cfg(test)]
mod tests;

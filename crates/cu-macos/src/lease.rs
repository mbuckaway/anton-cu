// SPDX-License-Identifier: LicenseRef-Proprietary

//! Safe lease descriptor identity and process checks (RE9 RT129).
//!
//! The raw `fstat`/`stat`, `flock` and `proc_pidinfo` calls live in the single
//! FFI module. This module exposes plain identities, the same-file plus owner
//! match used to validate an inherited maintenance descriptor, an exclusive
//! advisory file lock and the process start time used to detect pid reuse.

use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd, RawFd};
use std::path::Path;

/// The device, inode and owner uid of a lease file descriptor or path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeaseFileIdentity {
    /// The filesystem device id.
    pub device: i64,
    /// The filesystem inode number.
    pub inode: u64,
    /// The file owner uid.
    pub uid: u32,
}

/// Return the identity of the open file descriptor `fd`.
///
/// # Errors
///
/// Return an `io::Error` when `fd` is invalid or `fstat` fails.
pub fn fd_identity(fd: RawFd) -> io::Result<LeaseFileIdentity> {
    crate::ffi::file_identity_for_fd(fd)
        .map(|identity| LeaseFileIdentity {
            device: identity.device,
            inode: identity.inode,
            uid: identity.uid,
        })
        .map_err(io::Error::from_raw_os_error)
}

/// Return the identity of the file at `path`.
///
/// # Errors
///
/// Return an `io::Error` when `path` is invalid, absent or `stat` fails.
pub fn path_identity(path: &Path) -> io::Result<LeaseFileIdentity> {
    crate::ffi::file_identity_for_path(path)
        .map(|identity| LeaseFileIdentity {
            device: identity.device,
            inode: identity.inode,
            uid: identity.uid,
        })
        .map_err(io::Error::from_raw_os_error)
}

/// Return whether `fd` and `path` name the same file owned by `expected_uid`.
///
/// # Errors
///
/// Return an `io::Error` when `fd` or `path` cannot be inspected.
pub fn fd_matches_path_with_owner(fd: RawFd, path: &Path, expected_uid: u32) -> io::Result<bool> {
    let descriptor = fd_identity(fd)?;
    let file = path_identity(path)?;
    Ok(descriptor == file && descriptor.uid == expected_uid)
}

/// Return the current process user id.
#[must_use]
pub fn current_uid() -> u32 {
    crate::ffi::current_uid()
}

/// Return the Unix-epoch seconds start time of the process `pid`.
///
/// Return `None` when the process does not exist or the kernel record is
/// unavailable.
#[must_use]
pub fn process_start_time(pid: u32) -> Option<f64> {
    crate::ffi::process_start_time(pid)
}

/// Try to take a non-blocking exclusive advisory lock on `file`.
///
/// Return `Ok(true)` when this open file description holds the lock,
/// `Ok(false)` when another open file description holds it, and the I/O error
/// otherwise. The kernel releases the lock when `file` closes.
///
/// # Errors
///
/// Return an `io::Error` when the lock operation fails for a reason other
/// than another open file description holding the lock.
pub fn try_lock_exclusive(file: &File) -> io::Result<bool> {
    crate::ffi::flock_exclusive_nonblocking(file.as_raw_fd())
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Safe lease descriptor identity helpers (RE9 RT129).
//!
//! The raw `fstat`/`stat` calls live in the single FFI module. This module
//! exposes plain identities and the same-file plus owner match used to
//! validate an inherited maintenance descriptor.

use std::io;
use std::os::fd::RawFd;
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

#[cfg(test)]
mod tests;

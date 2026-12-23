// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the safe lease descriptor identity helpers (RT129).

use std::ffi::OsString;
use std::fs::{self, File};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use super::{
    LeaseFileIdentity, current_uid, fd_identity, fd_matches_path_with_owner, path_identity,
    process_start_time, try_lock_exclusive,
};

fn write_file(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    fs::write(path, b"lease")?;
    Ok(())
}

#[test]
fn test_lease_fd_identity_matches_path_identity_for_same_file()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("maintenance.lease");
    write_file(&path)?;
    let file = File::open(&path)?;

    let from_fd = fd_identity(file.as_raw_fd())?;
    let from_path = path_identity(&path)?;

    assert_eq!(from_fd, from_path);
    assert_eq!(from_fd.uid, current_uid());
    Ok(())
}

#[test]
fn test_lease_fd_identity_differs_for_other_file() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let first_path = root.path().join("first.lease");
    let second_path = root.path().join("second.lease");
    write_file(&first_path)?;
    write_file(&second_path)?;
    let first = File::open(&first_path)?;

    let from_fd = fd_identity(first.as_raw_fd())?;
    let from_second = path_identity(&second_path)?;

    assert_ne!(from_fd, from_second);
    assert_eq!(from_fd.device, from_second.device);
    assert_ne!(from_fd.inode, from_second.inode);
    Ok(())
}

#[test]
fn test_lease_fd_matches_path_accepts_matching_fd_and_owner()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("maintenance.lease");
    write_file(&path)?;
    let file = File::open(&path)?;

    let matches = fd_matches_path_with_owner(file.as_raw_fd(), &path, current_uid())?;

    assert!(matches);
    Ok(())
}

#[test]
fn test_lease_fd_matches_path_rejects_wrong_owner_uid() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("maintenance.lease");
    write_file(&path)?;
    let file = File::open(&path)?;

    let matches =
        fd_matches_path_with_owner(file.as_raw_fd(), &path, current_uid().wrapping_add(1))?;

    assert!(!matches);
    Ok(())
}

#[test]
fn test_lease_fd_matches_path_rejects_other_file() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("maintenance.lease");
    let other = root.path().join("other.lease");
    write_file(&path)?;
    write_file(&other)?;
    let file = File::open(&other)?;

    let matches = fd_matches_path_with_owner(file.as_raw_fd(), &path, current_uid())?;

    assert!(!matches);
    Ok(())
}

#[test]
fn test_lease_fd_matches_path_missing_path_returns_error() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("maintenance.lease");
    write_file(&path)?;
    let file = File::open(&path)?;
    let missing = root.path().join("missing.lease");

    let result = fd_matches_path_with_owner(file.as_raw_fd(), &missing, current_uid())
        .map(|_| ())
        .map_err(|error| error.raw_os_error());

    assert_eq!(result, Err(Some(libc::ENOENT)));
    Ok(())
}

#[test]
fn test_lease_fd_identity_rejects_negative_fd() {
    let result = fd_identity(-1)
        .map(|_| ())
        .map_err(|error| error.raw_os_error());

    assert_eq!(result, Err(Some(libc::EBADF)));
}

#[test]
fn test_lease_path_identity_rejects_missing_path() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let missing = root.path().join("missing.lease");

    let result = path_identity(&missing)
        .map(|_| ())
        .map_err(|error| error.raw_os_error());

    assert_eq!(result, Err(Some(libc::ENOENT)));
    Ok(())
}

#[test]
fn test_lease_path_identity_rejects_nul_path() {
    let invalid = PathBuf::from(OsString::from_vec(b"bad\0path".to_vec()));

    let result = path_identity(&invalid)
        .map(|_| ())
        .map_err(|error| error.raw_os_error());

    assert_eq!(result, Err(Some(libc::EINVAL)));
}

#[test]
fn test_lease_current_uid_matches_ffi_current_uid() {
    let from_lease = current_uid();
    let from_ffi = crate::ffi::current_uid();

    assert_eq!(from_lease, from_ffi);
}

#[test]
fn test_lease_file_identity_is_copy_and_debug() {
    let identity = LeaseFileIdentity {
        device: 1,
        inode: 2,
        uid: 3,
    };
    let copied = identity;
    let debug = format!("{identity:?}");

    assert_eq!(identity, copied);
    assert_eq!(debug, "LeaseFileIdentity { device: 1, inode: 2, uid: 3 }");
}

#[test]
fn test_lease_process_start_time_reads_current_process() -> Result<(), Box<dyn std::error::Error>> {
    let pid = std::process::id();
    let start = process_start_time(pid)
        .ok_or_else(|| std::io::Error::other("no process start time for this process"))?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs_f64();

    assert!(start > 0.0, "start: {start}");
    assert!(start <= now + 1.0, "start: {start}, now: {now}");
    Ok(())
}

#[test]
fn test_lease_process_start_time_rejects_missing_and_overflow_pid() {
    assert_eq!(process_start_time(u32::MAX), None);
    assert_eq!(process_start_time(2_147_483_647), None);
}

#[test]
fn test_lease_try_lock_exclusive_contends_between_open_files()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let path = root.path().join(".lease.lock");
    fs::write(&path, b"")?;
    let first = File::open(&path)?;
    let second = File::open(&path)?;

    assert!(try_lock_exclusive(&first)?);
    assert!(!try_lock_exclusive(&second)?);
    drop(first);
    assert!(try_lock_exclusive(&second)?);
    Ok(())
}

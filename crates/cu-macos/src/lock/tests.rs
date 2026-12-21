// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the single-instance lock (RT70).

use std::io;
use std::os::unix::fs::PermissionsExt;

use super::{LockError, SingleInstanceLock};

/// Return the permission bits of `path`.
fn mode_of(path: &std::path::Path) -> Result<u32, Box<dyn std::error::Error>> {
    let metadata = std::fs::metadata(path)?;
    Ok(metadata.permissions().mode() & 0o777)
}

#[test]
fn test_lock_acquire_second_holder_returns_held() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("runtime.sock.lock");
    let _first = SingleInstanceLock::acquire(&path)?;

    // Act
    let second = SingleInstanceLock::acquire(&path).map(|_lock| ());

    // Assert
    assert_eq!(second, Err(LockError::Held));
    Ok(())
}

#[test]
fn test_lock_drop_releases_for_reacquire() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("runtime.sock.lock");
    let first = SingleInstanceLock::acquire(&path)?;

    // Act
    drop(first);
    let second = SingleInstanceLock::acquire(&path).map(|_lock| ());

    // Assert
    assert_eq!(second, Ok(()));
    Ok(())
}

#[test]
fn test_lock_acquire_creates_a_0600_file() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("runtime.sock.lock");
    let _lock = SingleInstanceLock::acquire(&path)?;

    // Act
    let mode = mode_of(&path)?;

    // Assert
    assert_eq!(mode, 0o600);
    Ok(())
}

#[test]
fn test_lock_acquire_restores_a_loose_mode_to_0600() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("runtime.sock.lock");
    std::fs::write(&path, b"")?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644))?;

    // Act
    let _lock = SingleInstanceLock::acquire(&path)?;
    let mode = mode_of(&path)?;

    // Assert
    assert_eq!(mode, 0o600);
    Ok(())
}

#[test]
fn test_lock_acquire_does_not_truncate_the_lock_file() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("runtime.sock.lock");
    std::fs::write(&path, b"keep")?;

    // Act
    let _lock = SingleInstanceLock::acquire(&path)?;
    let content = std::fs::read(&path)?;

    // Assert
    assert_eq!(content, b"keep".to_vec());
    Ok(())
}

#[test]
fn test_lock_acquire_missing_parent_returns_io_error() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("missing").join("runtime.sock.lock");

    // Act
    let result = SingleInstanceLock::acquire(&path).map(|_lock| ());

    // Assert
    assert_eq!(result, Err(LockError::Io(io::ErrorKind::NotFound)));
    Ok(())
}

#[test]
fn test_lock_error_display_names_each_variant() {
    // Act
    let held = LockError::Held.to_string();
    let io = LockError::Io(io::ErrorKind::PermissionDenied).to_string();

    // Assert
    assert_eq!(held, "the single-instance lock is held by another instance");
    assert_eq!(
        io,
        "the single-instance lock operation failed: PermissionDenied"
    );
}

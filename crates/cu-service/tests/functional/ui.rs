// SPDX-License-Identifier: LicenseRef-Proprietary

//! RT72 desktop-access state file over the real filesystem (`ui14`).

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use cu_core::access::{
    AccessError, DESKTOP_ACCESS_FILE, DESKTOP_ACCESS_VERSION, DesktopAccessFile, atomic_write_json,
    read_json_or_default, read_json_versioned,
};
use serde_json::Value;

fn path_in(root: &Path) -> PathBuf {
    root.join(DESKTOP_ACCESS_FILE)
}

fn mode_of(path: &Path) -> Result<u32, Box<dyn std::error::Error>> {
    Ok(fs::metadata(path)?.permissions().mode() & 0o777)
}

fn dir_entries(directory: &Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut names: Vec<String> = fs::read_dir(directory)?
        .map(|entry| entry.map(|item| item.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<_>, _>>()?;
    names.sort();
    Ok(names)
}

fn lock_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".lock");
    PathBuf::from(name)
}

fn assert_envelope_round_trip_and_mode() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = path_in(root.path());
    let file = DesktopAccessFile {
        version: DESKTOP_ACCESS_VERSION,
        enabled: false,
        updated_at: 42,
    };

    // Act
    atomic_write_json(&path, &file)?;
    let read = read_json_versioned::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION)?;
    let defaulted = read_json_or_default::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION)?;
    let raw: Value = serde_json::from_slice(&fs::read(&path)?)?;

    // Assert
    assert_eq!(mode_of(&path)?, 0o600);
    assert_eq!(read, file);
    assert_eq!(defaulted, file);
    let keys: BTreeSet<&str> = raw
        .as_object()
        .map(|object| object.keys().map(String::as_str).collect())
        .unwrap_or_default();
    assert_eq!(keys, BTreeSet::from(["enabled", "updated_at", "version"]));
    assert_eq!(raw["version"], serde_json::json!(DESKTOP_ACCESS_VERSION));
    assert_eq!(raw["enabled"], serde_json::json!(false));
    assert_eq!(raw["updated_at"], serde_json::json!(42));
    Ok(())
}

fn assert_absent_default() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = path_in(root.path());

    // Act
    let value = read_json_or_default::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION)?;

    // Assert
    assert_eq!(
        value,
        DesktopAccessFile {
            version: DESKTOP_ACCESS_VERSION,
            enabled: true,
            updated_at: 0,
        }
    );
    assert!(!path.exists());
    Ok(())
}

fn assert_version_mismatch_aborts() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = path_in(root.path());
    let existing = br#"{"version":2,"enabled":false,"updated_at":5}"#.to_vec();
    fs::write(&path, &existing)?;
    let next = DesktopAccessFile {
        version: DESKTOP_ACCESS_VERSION,
        enabled: true,
        updated_at: 6,
    };

    // Act
    let read: Result<DesktopAccessFile, AccessError> =
        read_json_versioned(&path, DESKTOP_ACCESS_VERSION);
    let defaulted: Result<DesktopAccessFile, AccessError> =
        read_json_or_default(&path, DESKTOP_ACCESS_VERSION);
    let wrote = atomic_write_json(&path, &next);

    // Assert
    let expected_read: Result<DesktopAccessFile, AccessError> =
        Err(AccessError::VersionMismatch { found: 2 });
    let expected_write: Result<(), AccessError> = Err(AccessError::VersionMismatch { found: 2 });
    assert_eq!(read, expected_read);
    assert_eq!(defaulted, expected_read);
    assert_eq!(wrote, expected_write);
    assert_eq!(fs::read(&path)?, existing);
    Ok(())
}

fn assert_failed_rename_keeps_old_file() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = path_in(root.path());
    let old = DesktopAccessFile {
        version: DESKTOP_ACCESS_VERSION,
        enabled: false,
        updated_at: 11,
    };
    atomic_write_json(&path, &old)?;
    let old_bytes = fs::read(&path)?;
    let new = DesktopAccessFile {
        version: DESKTOP_ACCESS_VERSION,
        enabled: true,
        updated_at: 22,
    };
    let lock_status = Command::new("chflags").arg("uchg").arg(&path).status()?;
    assert!(
        lock_status.success(),
        "chflags uchg marks the file immutable"
    );

    // Act
    let result = atomic_write_json(&path, &new);
    let unlock_status = Command::new("chflags").arg("nouchg").arg(&path).status()?;

    // Assert
    assert!(
        unlock_status.success(),
        "chflags nouchg clears immutability"
    );
    assert!(matches!(result, Err(AccessError::RenameFailed(_))));
    assert_eq!(fs::read(&path)?, old_bytes);
    assert_eq!(
        dir_entries(root.path())?,
        vec![DESKTOP_ACCESS_FILE.to_owned()]
    );
    Ok(())
}

fn assert_lock_held_refusal() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = path_in(root.path());
    let old = DesktopAccessFile {
        version: DESKTOP_ACCESS_VERSION,
        enabled: false,
        updated_at: 11,
    };
    atomic_write_json(&path, &old)?;
    let old_bytes = fs::read(&path)?;
    let lock = lock_path(&path);
    fs::write(&lock, b"held")?;
    let new = DesktopAccessFile {
        version: DESKTOP_ACCESS_VERSION,
        enabled: true,
        updated_at: 22,
    };

    // Act
    let result = atomic_write_json(&path, &new);

    // Assert
    assert_eq!(result, Err(AccessError::LockHeld));
    assert_eq!(fs::read(&path)?, old_bytes);
    assert_eq!(fs::read(&lock)?, b"held".to_vec());
    Ok(())
}

fn assert_atomic_overwrite() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let path = path_in(root.path());
    let old = DesktopAccessFile {
        version: DESKTOP_ACCESS_VERSION,
        enabled: false,
        updated_at: 11,
    };
    atomic_write_json(&path, &old)?;
    let new = DesktopAccessFile {
        version: DESKTOP_ACCESS_VERSION,
        enabled: true,
        updated_at: 22,
    };

    // Act
    atomic_write_json(&path, &new)?;
    let read = read_json_versioned::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION)?;

    // Assert
    assert_eq!(read, new);
    assert_eq!(mode_of(&path)?, 0o600);
    assert_eq!(
        dir_entries(root.path())?,
        vec![DESKTOP_ACCESS_FILE.to_owned()]
    );
    Ok(())
}

#[test]
fn ui14_desktop_access_file() -> Result<(), Box<dyn std::error::Error>> {
    // Act and assert: each scenario uses a fresh temporary directory.
    assert_envelope_round_trip_and_mode()?;
    assert_absent_default()?;
    assert_version_mismatch_aborts()?;
    assert_failed_rename_keeps_old_file()?;
    assert_lock_held_refusal()?;
    assert_atomic_overwrite()?;
    Ok(())
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the versioned state envelope, atomic writes and the
//! desktop-access tool gate (RT72).

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::Serialize;

use super::{
    AccessError, DEFAULT_MENU_BAR_ICON, DESKTOP_ACCESS_FILE, DESKTOP_ACCESS_VERSION,
    DesktopAccessFile, MENU_BAR_ICONS, SETTINGS_FILE, SETTINGS_VERSION, SettingsFile,
    atomic_write_json, atomic_write_json_with, is_valid_menu_bar_icon, read_json_or_default,
    read_json_versioned, read_settings, tool_requires_desktop_access,
};
use crate::paths::InstallPaths;

#[derive(Serialize)]
struct UnversionedSettings {
    enabled: bool,
}

#[derive(Serialize)]
struct UnserializableValue {
    version: u32,
    keys: BTreeMap<(u8, u8), u8>,
}

fn temp_root(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "anton-cu-access-{label}-{}-{serial}",
        std::process::id()
    ))
}

fn prepared_root(label: &str) -> Result<(PathBuf, InstallPaths), Box<dyn std::error::Error>> {
    let root = temp_root(label);
    let paths = InstallPaths::new(&root);
    paths.ensure_root()?;
    Ok((root, paths))
}

fn lock_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".lock");
    PathBuf::from(name)
}

fn entries(directory: &Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut names: Vec<String> = fs::read_dir(directory)?
        .map(|entry| entry.map(|item| item.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<_>, _>>()?;
    names.sort();
    Ok(names)
}

#[test]
fn test_access_file_constants_are_fixed() {
    // Arrange
    let desktop_file = DESKTOP_ACCESS_FILE;
    let settings_file = SETTINGS_FILE;
    let desktop_version = DESKTOP_ACCESS_VERSION;
    let settings_version = SETTINGS_VERSION;

    // Act
    let values = (
        desktop_file,
        settings_file,
        desktop_version,
        settings_version,
    );

    // Assert
    assert_eq!(
        values,
        ("desktop-access.json", "settings.json", 1_u32, 1_u32)
    );
}

#[test]
fn test_access_desktop_access_default_is_enabled() {
    // Arrange
    let expected = DesktopAccessFile {
        version: DESKTOP_ACCESS_VERSION,
        enabled: true,
        updated_at: 0,
    };

    // Act
    let actual = DesktopAccessFile::default();

    // Assert
    assert_eq!(actual, expected);
}

#[test]
fn test_access_settings_default_has_version_one() {
    // Arrange
    let expected = SettingsFile {
        version: SETTINGS_VERSION,
        recording_limit_s: None,
        launch_at_login: None,
        menu_bar_icon: None,
    };

    // Act
    let actual = SettingsFile::default();

    // Assert
    assert_eq!(actual, expected);
}

#[test]
fn test_access_desktop_access_round_trip_preserves_fields() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let (root, paths) = prepared_root("desktop-round-trip")?;
    let path = paths.desktop_access();
    let value = DesktopAccessFile {
        version: DESKTOP_ACCESS_VERSION,
        enabled: false,
        updated_at: 1_700_000_000,
    };

    // Act
    atomic_write_json(&path, &value)?;
    let read = read_json_versioned::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION)?;
    let raw: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;

    // Assert
    assert_eq!(read, value);
    assert_eq!(
        raw,
        serde_json::json!({
            "version": 1,
            "enabled": false,
            "updated_at": 1_700_000_000_u64,
        })
    );
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_settings_round_trip_preserves_version() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("settings-round-trip")?;
    let path = paths.settings();
    let value = SettingsFile {
        version: SETTINGS_VERSION,
        recording_limit_s: None,
        launch_at_login: None,
        menu_bar_icon: None,
    };

    // Act
    atomic_write_json(&path, &value)?;
    let read = read_json_versioned::<SettingsFile>(&path, SETTINGS_VERSION)?;
    let raw: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;

    // Assert
    assert_eq!(read, value);
    assert_eq!(raw, serde_json::json!({ "version": 1 }));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_settings_default_recording_limit_is_1800() {
    // Arrange
    let settings = SettingsFile::default();

    // Act
    let limit = settings.recording_limit();

    // Assert
    assert_eq!(limit, Duration::from_secs(1800));
}

#[test]
fn test_access_settings_recording_limit_round_trips() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("settings-recording-limit")?;
    let path = paths.settings();
    let value = SettingsFile {
        version: SETTINGS_VERSION,
        recording_limit_s: Some(60),
        launch_at_login: None,
        menu_bar_icon: None,
    };

    // Act
    atomic_write_json(&path, &value)?;
    let read = read_json_versioned::<SettingsFile>(&path, SETTINGS_VERSION)?;
    let raw: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
    let limit = read.recording_limit();

    // Assert
    assert_eq!(read, value);
    assert_eq!(
        raw,
        serde_json::json!({ "version": 1, "recording_limit_s": 60 })
    );
    assert_eq!(limit, Duration::from_secs(60));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_settings_recording_limit_zero_is_kept() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("settings-recording-limit-zero")?;
    let path = paths.settings();
    let value = SettingsFile {
        version: SETTINGS_VERSION,
        recording_limit_s: Some(0),
        launch_at_login: None,
        menu_bar_icon: None,
    };

    // Act
    atomic_write_json(&path, &value)?;
    let read = read_json_versioned::<SettingsFile>(&path, SETTINGS_VERSION)?;
    let limit = read.recording_limit();

    // Assert
    assert_eq!(read.recording_limit_s, Some(0));
    assert_eq!(limit, Duration::ZERO);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_settings_effective_defaults_are_launch_true_shield_and_1800() {
    // Arrange
    let settings = SettingsFile::default();

    // Act
    let values = (
        settings.effective_launch_at_login(),
        settings.effective_menu_bar_icon().to_owned(),
        settings.effective_recording_limit_s(),
    );

    // Assert
    assert_eq!(values, (true, DEFAULT_MENU_BAR_ICON.to_owned(), 1800_u64));
    assert_eq!(DEFAULT_MENU_BAR_ICON, "shield");
}

#[test]
fn test_access_settings_effective_reads_persisted_fields() {
    // Arrange
    let settings = SettingsFile {
        version: SETTINGS_VERSION,
        recording_limit_s: Some(90),
        launch_at_login: Some(false),
        menu_bar_icon: Some("grid".to_owned()),
    };

    // Act
    let values = (
        settings.effective_launch_at_login(),
        settings.effective_menu_bar_icon().to_owned(),
        settings.effective_recording_limit_s(),
    );

    // Assert
    assert_eq!(values, (false, "grid".to_owned(), 90_u64));
}

#[test]
fn test_access_settings_round_trip_preserves_launch_and_icon()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("settings-launch-icon")?;
    let path = paths.settings();
    let value = SettingsFile {
        version: SETTINGS_VERSION,
        recording_limit_s: Some(120),
        launch_at_login: Some(true),
        menu_bar_icon: Some("a-mark".to_owned()),
    };

    // Act
    atomic_write_json(&path, &value)?;
    let read = read_json_versioned::<SettingsFile>(&path, SETTINGS_VERSION)?;
    let raw: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;

    // Assert
    assert_eq!(read, value);
    assert_eq!(
        raw,
        serde_json::json!({
            "version": 1,
            "recording_limit_s": 120,
            "launch_at_login": true,
            "menu_bar_icon": "a-mark",
        })
    );
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_settings_skip_serializing_absent_optional_fields()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("settings-skip-none")?;
    let path = paths.settings();
    let value = SettingsFile {
        version: SETTINGS_VERSION,
        recording_limit_s: None,
        launch_at_login: None,
        menu_bar_icon: Some("shield".to_owned()),
    };

    // Act
    atomic_write_json(&path, &value)?;
    let raw: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;

    // Assert
    assert_eq!(
        raw,
        serde_json::json!({ "version": 1, "menu_bar_icon": "shield" })
    );
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_settings_legacy_file_without_new_fields_parses()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("settings-legacy")?;
    let path = paths.settings();
    fs::write(&path, br#"{"version":1}"#)?;

    // Act
    let read = read_json_or_default::<SettingsFile>(&path, SETTINGS_VERSION)?;

    // Assert
    assert_eq!(read, SettingsFile::default());
    assert!(read.effective_launch_at_login());
    assert_eq!(read.effective_menu_bar_icon(), "shield");
    assert_eq!(read.effective_recording_limit_s(), 1800);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_settings_deny_unknown_fields_rejects_unknown_key()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("settings-unknown-key")?;
    let path = paths.settings();
    fs::write(&path, br#"{"version":1,"theme":"dark"}"#)?;

    // Act
    let result = read_json_versioned::<SettingsFile>(&path, SETTINGS_VERSION);

    // Assert
    assert_eq!(result, Err(AccessError::Json));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_settings_absent_file_returns_defaults() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let (root, paths) = prepared_root("read-settings-absent")?;
    let path = paths.settings();

    // Act
    let read = read_settings(&path)?;

    // Assert
    assert_eq!(read, SettingsFile::default());
    assert_eq!(read.effective_recording_limit_s(), 1800);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_settings_persisted_values() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("read-settings-persisted")?;
    let path = paths.settings();
    let expected = SettingsFile {
        version: SETTINGS_VERSION,
        recording_limit_s: Some(60),
        launch_at_login: Some(false),
        menu_bar_icon: Some("grid".to_owned()),
    };
    atomic_write_json(&path, &expected)?;

    // Act
    let read = read_settings(&path)?;

    // Assert
    assert_eq!(read, expected);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_settings_malformed_file_returns_json_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("read-settings-malformed")?;
    let path = paths.settings();
    fs::write(&path, b"not json")?;

    // Act
    let result = read_settings(&path);

    // Assert
    assert_eq!(result, Err(AccessError::Json));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_settings_version_mismatch_returns_version_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("read-settings-version")?;
    let path = paths.settings();
    fs::write(&path, br#"{"version":2}"#)?;

    // Act
    let result = read_settings(&path);

    // Assert
    assert_eq!(result, Err(AccessError::VersionMismatch { found: 2 }));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_menu_bar_icon_allow_list_accepts_each_icon() {
    // Arrange
    let names = MENU_BAR_ICONS;

    // Act
    let results = (
        is_valid_menu_bar_icon("a-mark"),
        is_valid_menu_bar_icon("shield"),
        is_valid_menu_bar_icon("grid"),
    );

    // Assert
    assert_eq!(names, ["a-mark", "shield", "grid"]);
    assert_eq!(results, (true, true, true));
}

#[test]
fn test_access_menu_bar_icon_allow_list_rejects_other_names() {
    // Act
    let results = (
        is_valid_menu_bar_icon(""),
        is_valid_menu_bar_icon("sparkle"),
        is_valid_menu_bar_icon("Shield"),
        is_valid_menu_bar_icon("checkmark.shield"),
    );

    // Assert
    assert_eq!(results, (false, false, false, false));
}

#[test]
fn test_access_desktop_access_write_sets_0600_mode() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("desktop-mode")?;
    let path = paths.desktop_access();

    // Act
    atomic_write_json(&path, &DesktopAccessFile::default())?;
    let mode = fs::metadata(&path)?.permissions().mode() & 0o777;

    // Assert
    assert_eq!(mode, 0o600);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_settings_write_sets_0600_mode() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("settings-mode")?;
    let path = paths.settings();

    // Act
    atomic_write_json(&path, &SettingsFile::default())?;
    let mode = fs::metadata(&path)?.permissions().mode() & 0o777;

    // Assert
    assert_eq!(mode, 0o600);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_or_default_absent_desktop_access_returns_enabled_default()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("absent-desktop")?;
    let path = paths.desktop_access();
    let expected = DesktopAccessFile {
        version: DESKTOP_ACCESS_VERSION,
        enabled: true,
        updated_at: 0,
    };

    // Act
    let read = read_json_or_default::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION)?;

    // Assert
    assert_eq!(read, expected);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_or_default_absent_settings_returns_default()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("absent-settings")?;
    let path = paths.settings();

    // Act
    let read = read_json_or_default::<SettingsFile>(&path, SETTINGS_VERSION)?;

    // Assert
    assert_eq!(read, SettingsFile::default());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_or_default_returns_existing_value() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("existing-default")?;
    let path = paths.desktop_access();
    let value = DesktopAccessFile {
        version: DESKTOP_ACCESS_VERSION,
        enabled: false,
        updated_at: 42,
    };
    atomic_write_json(&path, &value)?;

    // Act
    let read = read_json_or_default::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION)?;

    // Assert
    assert_eq!(read, value);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_versioned_refuses_future_version() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("read-future");
    fs::create_dir_all(&root)?;
    let path = root.join(DESKTOP_ACCESS_FILE);
    fs::write(&path, br#"{"version":2,"enabled":false,"updated_at":5}"#)?;

    // Act
    let result = read_json_versioned::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION);

    // Assert
    assert_eq!(result, Err(AccessError::VersionMismatch { found: 2 }));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_or_default_refuses_future_version() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("default-future");
    fs::create_dir_all(&root)?;
    let path = root.join(DESKTOP_ACCESS_FILE);
    fs::write(&path, br#"{"version":2,"enabled":true,"updated_at":0}"#)?;

    // Act
    let result = read_json_or_default::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION);

    // Assert
    assert_eq!(result, Err(AccessError::VersionMismatch { found: 2 }));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_versioned_malformed_json_returns_json() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = temp_root("read-malformed");
    fs::create_dir_all(&root)?;
    let path = root.join(DESKTOP_ACCESS_FILE);
    fs::write(&path, b"not json")?;

    // Act
    let result = read_json_versioned::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION);

    // Assert
    assert_eq!(result, Err(AccessError::Json));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_or_default_malformed_file_returns_json()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("default-malformed");
    fs::create_dir_all(&root)?;
    let path = root.join(DESKTOP_ACCESS_FILE);
    let raw = b"not json";
    fs::write(&path, raw)?;

    // Act
    let result = read_json_or_default::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION);

    // Assert
    assert_eq!(result, Err(AccessError::Json));
    assert_eq!(fs::read(&path)?, raw.to_vec());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_versioned_missing_version_returns_json()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("read-missing-version");
    fs::create_dir_all(&root)?;
    let path = root.join(DESKTOP_ACCESS_FILE);
    fs::write(&path, br#"{"enabled":true,"updated_at":0}"#)?;

    // Act
    let result = read_json_versioned::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION);

    // Assert
    assert_eq!(result, Err(AccessError::Json));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_versioned_non_numeric_version_returns_json()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("read-text-version");
    fs::create_dir_all(&root)?;
    let path = root.join(DESKTOP_ACCESS_FILE);
    fs::write(&path, br#"{"version":"1","enabled":true,"updated_at":0}"#)?;

    // Act
    let result = read_json_versioned::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION);

    // Assert
    assert_eq!(result, Err(AccessError::Json));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_versioned_out_of_range_version_returns_json()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("read-large-version");
    fs::create_dir_all(&root)?;
    let path = root.join(DESKTOP_ACCESS_FILE);
    fs::write(
        &path,
        br#"{"version":4294967296,"enabled":true,"updated_at":0}"#,
    )?;

    // Act
    let result = read_json_versioned::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION);

    // Assert
    assert_eq!(result, Err(AccessError::Json));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_versioned_missing_field_returns_json() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = temp_root("read-missing-field");
    fs::create_dir_all(&root)?;
    let path = root.join(DESKTOP_ACCESS_FILE);
    fs::write(&path, br#"{"version":1,"enabled":true}"#)?;

    // Act
    let result = read_json_versioned::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION);

    // Assert
    assert_eq!(result, Err(AccessError::Json));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_versioned_unknown_field_returns_json() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = temp_root("read-unknown-field");
    fs::create_dir_all(&root)?;
    let path = root.join(DESKTOP_ACCESS_FILE);
    fs::write(
        &path,
        br#"{"version":1,"enabled":true,"updated_at":0,"extra":true}"#,
    )?;

    // Act
    let result = read_json_versioned::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION);

    // Assert
    assert_eq!(result, Err(AccessError::Json));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_versioned_missing_file_returns_io_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("read-missing-file")?;
    let path = paths.desktop_access();

    // Act
    let result = read_json_versioned::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION);

    // Assert
    assert_eq!(result, Err(AccessError::Io(io::ErrorKind::NotFound)));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_read_or_default_propagates_other_io_error() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = temp_root("default-io");
    fs::create_dir_all(&root)?;
    let blocker = root.join("blocker");
    fs::write(&blocker, b"not a directory")?;
    let path = blocker.join(DESKTOP_ACCESS_FILE);

    // Act
    let result = read_json_or_default::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION);

    // Assert
    assert!(matches!(result, Err(AccessError::Io(_))));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_atomic_write_replaces_existing_same_version()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("write-same-version")?;
    let path = paths.desktop_access();
    let old = DesktopAccessFile {
        version: DESKTOP_ACCESS_VERSION,
        enabled: false,
        updated_at: 1,
    };
    let new = DesktopAccessFile {
        version: DESKTOP_ACCESS_VERSION,
        enabled: true,
        updated_at: 2,
    };
    atomic_write_json(&path, &old)?;

    // Act
    let result = atomic_write_json(&path, &new);

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        read_json_versioned::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION)?,
        new
    );
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_atomic_write_refuses_existing_future_version()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("write-future")?;
    let path = paths.desktop_access();
    let future = br#"{"version":2,"enabled":false,"updated_at":5}"#;
    fs::write(&path, future)?;
    let value = DesktopAccessFile {
        version: DESKTOP_ACCESS_VERSION,
        enabled: true,
        updated_at: 9,
    };

    // Act
    let result = atomic_write_json(&path, &value);

    // Assert
    assert_eq!(result, Err(AccessError::VersionMismatch { found: 2 }));
    assert_eq!(fs::read(&path)?, future.to_vec());
    assert_eq!(entries(&root)?, vec![DESKTOP_ACCESS_FILE.to_owned()]);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_atomic_write_refuses_malformed_existing_file()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("write-malformed")?;
    let path = paths.desktop_access();
    let raw = b"not json";
    fs::write(&path, raw)?;

    // Act
    let result = atomic_write_json(&path, &DesktopAccessFile::default());

    // Assert
    assert_eq!(result, Err(AccessError::Json));
    assert_eq!(fs::read(&path)?, raw.to_vec());
    assert_eq!(entries(&root)?, vec![DESKTOP_ACCESS_FILE.to_owned()]);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_atomic_write_refuses_unversioned_existing_file()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("write-unversioned-existing")?;
    let path = paths.desktop_access();
    let raw = br#"{"enabled":true}"#;
    fs::write(&path, raw)?;

    // Act
    let result = atomic_write_json(&path, &DesktopAccessFile::default());

    // Assert
    assert_eq!(result, Err(AccessError::Json));
    assert_eq!(fs::read(&path)?, raw.to_vec());
    assert_eq!(entries(&root)?, vec![DESKTOP_ACCESS_FILE.to_owned()]);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_atomic_write_requires_version_field() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("write-unversioned-value");
    fs::create_dir_all(&root)?;
    let path = root.join(SETTINGS_FILE);
    let value = UnversionedSettings { enabled: true };

    // Act
    let result = atomic_write_json(&path, &value);

    // Assert
    assert_eq!(result, Err(AccessError::Json));
    assert!(!path.exists());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_atomic_write_serialize_failure_returns_json()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("write-unserializable");
    fs::create_dir_all(&root)?;
    let path = root.join(SETTINGS_FILE);
    let mut keys = BTreeMap::new();
    keys.insert((1_u8, 2_u8), 3_u8);
    let value = UnserializableValue {
        version: SETTINGS_VERSION,
        keys,
    };

    // Act
    let result = atomic_write_json(&path, &value);

    // Assert
    assert_eq!(result, Err(AccessError::Json));
    assert!(!path.exists());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_atomic_write_existing_directory_returns_io_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("write-directory")?;
    let path = paths.desktop_access();
    fs::create_dir(&path)?;

    // Act
    let result = atomic_write_json(&path, &DesktopAccessFile::default());

    // Assert
    assert!(matches!(result, Err(AccessError::Io(_))));
    assert_eq!(entries(&root)?, vec![DESKTOP_ACCESS_FILE.to_owned()]);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_atomic_write_missing_parent_returns_io_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = temp_root("write-missing-parent");
    fs::create_dir_all(&root)?;
    let path = root.join("missing").join(DESKTOP_ACCESS_FILE);

    // Act
    let result = atomic_write_json(&path, &DesktopAccessFile::default());

    // Assert
    assert_eq!(result, Err(AccessError::Io(io::ErrorKind::NotFound)));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_atomic_write_empty_path_returns_invalid_input() {
    // Arrange
    let value = DesktopAccessFile::default();

    // Act
    let result = atomic_write_json(Path::new(""), &value);

    // Assert
    assert_eq!(result, Err(AccessError::Io(io::ErrorKind::InvalidInput)));
}

#[test]
fn test_access_atomic_write_parent_dir_name_returns_invalid_input() {
    // Arrange
    let value = DesktopAccessFile::default();

    // Act
    let result = atomic_write_json(Path::new("foo/.."), &value);

    // Assert
    assert_eq!(result, Err(AccessError::Io(io::ErrorKind::InvalidInput)));
}

#[test]
fn test_access_atomic_write_lock_held_returns_lock_held() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let (root, paths) = prepared_root("lock-held")?;
    let path = paths.desktop_access();
    let lock = lock_path(&path);
    fs::write(&lock, b"held")?;

    // Act
    let result = atomic_write_json(&path, &DesktopAccessFile::default());

    // Assert
    assert_eq!(result, Err(AccessError::LockHeld));
    assert_eq!(fs::read(&lock)?, b"held".to_vec());
    assert!(!path.exists());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_atomic_write_reclaims_stale_lock_with_dead_pid()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a lock left behind by a process that already exited.
    let (root, paths) = prepared_root("stale-lock")?;
    let path = paths.desktop_access();
    let lock = lock_path(&path);
    let mut child = std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg("exit 0")
        .spawn()?;
    let dead_pid = child.id();
    child.wait()?;
    fs::write(&lock, dead_pid.to_string())?;

    // Act
    let result = atomic_write_json(&path, &DesktopAccessFile::default());

    // Assert
    assert_eq!(result, Ok(()));
    assert!(!lock.exists());
    assert_eq!(
        read_json_versioned::<DesktopAccessFile>(&path, DESKTOP_ACCESS_VERSION)?,
        DesktopAccessFile::default()
    );
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_atomic_write_lock_with_current_pid_returns_lock_held()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the lock records this live process.
    let (root, paths) = prepared_root("live-lock")?;
    let path = paths.desktop_access();
    let lock = lock_path(&path);
    let owner = std::process::id().to_string();
    fs::write(&lock, &owner)?;

    // Act
    let result = atomic_write_json(&path, &DesktopAccessFile::default());

    // Assert
    assert_eq!(result, Err(AccessError::LockHeld));
    assert_eq!(fs::read_to_string(&lock)?, owner);
    assert!(!path.exists());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_atomic_write_lock_with_zero_pid_returns_lock_held()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: pid zero names no process and must never be treated as stale.
    let (root, paths) = prepared_root("zero-pid-lock")?;
    let path = paths.desktop_access();
    let lock = lock_path(&path);
    fs::write(&lock, "0")?;

    // Act
    let result = atomic_write_json(&path, &DesktopAccessFile::default());

    // Assert
    assert_eq!(result, Err(AccessError::LockHeld));
    assert_eq!(fs::read_to_string(&lock)?, "0");
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_create_temp_retries_nonce_on_already_exists()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the first candidate path already exists.
    let root = temp_root("temp-nonce-retry");
    fs::create_dir_all(&root)?;
    let path = root.join(DESKTOP_ACCESS_FILE);
    let taken = super::temp_candidate(&path, 7)?;
    fs::write(&taken, b"taken")?;
    let mut nonces = [7_u64, 8_u64].into_iter();

    // Act
    let (candidate, _file) = super::create_temp_with(&path, || nonces.next().unwrap_or(9))?;

    // Assert
    assert_eq!(candidate, super::temp_candidate(&path, 8)?);
    assert!(candidate.exists());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_create_temp_exhausted_nonce_collisions_returns_already_exists()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: every attempt hands out the same taken nonce.
    let root = temp_root("temp-nonce-exhausted");
    fs::create_dir_all(&root)?;
    let path = root.join(DESKTOP_ACCESS_FILE);
    let taken = super::temp_candidate(&path, 3)?;
    fs::write(&taken, b"taken")?;

    // Act
    let result = super::create_temp_with(&path, || 3_u64);

    // Assert
    assert_eq!(
        result.map(|(candidate, _file)| candidate),
        Err(AccessError::Io(io::ErrorKind::AlreadyExists))
    );
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_versioned_trait_reports_the_envelope_version() {
    assert_eq!(
        super::Versioned::version(&DesktopAccessFile::default()),
        DESKTOP_ACCESS_VERSION
    );
    assert_eq!(
        super::Versioned::version(&SettingsFile::default()),
        SETTINGS_VERSION
    );
}

#[test]
fn test_access_atomic_write_releases_lock_on_success() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("lock-release")?;
    let path = paths.desktop_access();

    // Act
    let result = atomic_write_json(&path, &DesktopAccessFile::default());

    // Assert
    assert_eq!(result, Ok(()));
    assert!(!lock_path(&path).exists());
    assert_eq!(entries(&root)?, vec![DESKTOP_ACCESS_FILE.to_owned()]);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_atomic_write_failed_rename_keeps_old_file() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let (root, paths) = prepared_root("rename-failure")?;
    let path = paths.desktop_access();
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

    // Act
    let result = atomic_write_json_with(&path, &new, &|temp| fs::remove_file(temp));

    // Assert
    assert_eq!(
        result,
        Err(AccessError::RenameFailed(io::ErrorKind::NotFound))
    );
    assert_eq!(fs::read(&path)?, old_bytes);
    assert_eq!(entries(&root)?, vec![DESKTOP_ACCESS_FILE.to_owned()]);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_atomic_write_hook_error_releases_lock_and_keeps_old_file()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (root, paths) = prepared_root("hook-error")?;
    let path = paths.desktop_access();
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

    // Act
    let result = atomic_write_json_with(&path, &new, &|_temp| {
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    });

    // Assert
    assert_eq!(
        result,
        Err(AccessError::Io(io::ErrorKind::PermissionDenied))
    );
    assert_eq!(fs::read(&path)?, old_bytes);
    assert_eq!(entries(&root)?, vec![DESKTOP_ACCESS_FILE.to_owned()]);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_access_error_display_returns_each_message() {
    // Arrange
    let version = AccessError::VersionMismatch { found: 2 };
    let rename = AccessError::RenameFailed(io::ErrorKind::PermissionDenied);
    let held = AccessError::LockHeld;
    let io_error = AccessError::Io(io::ErrorKind::NotFound);
    let json = AccessError::Json;

    // Act
    let version_message = version.to_string();
    let rename_message = rename.to_string();
    let held_message = held.to_string();
    let io_message = io_error.to_string();
    let json_message = json.to_string();

    // Assert
    assert_eq!(
        version_message,
        "the state file version is 2, not the supported version"
    );
    assert_eq!(rename_message, "the atomic rename failed: PermissionDenied");
    assert_eq!(held_message, "the state file lock is held");
    assert_eq!(io_message, "a state file operation failed: NotFound");
    assert_eq!(json_message, "the state file is not valid JSON");
}

#[test]
fn test_access_tool_launch_app_requires_desktop_access() {
    // Arrange
    let tool = "launch_app";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(required);
}

#[test]
fn test_access_tool_activate_window_requires_desktop_access() {
    // Arrange
    let tool = "activate_window";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(required);
}

#[test]
fn test_access_tool_click_requires_desktop_access() {
    // Arrange
    let tool = "click";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(required);
}

#[test]
fn test_access_tool_type_text_requires_desktop_access() {
    // Arrange
    let tool = "type_text";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(required);
}

#[test]
fn test_access_tool_press_key_requires_desktop_access() {
    // Arrange
    let tool = "press_key";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(required);
}

#[test]
fn test_access_tool_scroll_requires_desktop_access() {
    // Arrange
    let tool = "scroll";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(required);
}

#[test]
fn test_access_tool_set_value_requires_desktop_access() {
    // Arrange
    let tool = "set_value";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(required);
}

#[test]
fn test_access_tool_perform_secondary_action_requires_desktop_access() {
    // Arrange
    let tool = "perform_secondary_action";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(required);
}

#[test]
fn test_access_tool_select_text_requires_desktop_access() {
    // Arrange
    let tool = "select_text";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(required);
}

#[test]
fn test_access_tool_paste_requires_desktop_access() {
    // Arrange
    let tool = "paste";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(required);
}

#[test]
fn test_access_tool_drag_requires_desktop_access() {
    // Arrange
    let tool = "drag";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(required);
}

#[test]
fn test_access_tool_drag_paths_requires_desktop_access() {
    // Arrange
    let tool = "drag_paths";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(required);
}

#[test]
fn test_access_tool_debug_tap_requires_desktop_access() {
    // Arrange
    let tool = "debug_tap";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(required);
}

#[test]
fn test_access_tool_list_apps_is_exempt_from_desktop_access() {
    // Arrange
    let tool = "list_apps";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(!required);
}

#[test]
fn test_access_tool_list_windows_is_exempt_from_desktop_access() {
    // Arrange
    let tool = "list_windows";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(!required);
}

#[test]
fn test_access_tool_get_window_is_exempt_from_desktop_access() {
    // Arrange
    let tool = "get_window";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(!required);
}

#[test]
fn test_access_tool_get_app_state_is_exempt_from_desktop_access() {
    // Arrange
    let tool = "get_app_state";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(!required);
}

#[test]
fn test_access_tool_get_window_state_is_exempt_from_desktop_access() {
    // Arrange
    let tool = "get_window_state";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(!required);
}

#[test]
fn test_access_tool_subscribe_system_state_is_exempt_from_desktop_access() {
    // Arrange
    let tool = "subscribe_system_state";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(!required);
}

#[test]
fn test_access_tool_get_system_state_is_exempt_from_desktop_access() {
    // Arrange
    let tool = "get_system_state";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(!required);
}

#[test]
fn test_access_tool_unsubscribe_system_state_is_exempt_from_desktop_access() {
    // Arrange
    let tool = "unsubscribe_system_state";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(!required);
}

#[test]
fn test_access_unknown_tool_is_exempt_from_desktop_access() {
    // Arrange
    let tool = "unknown_tool";

    // Act
    let required = tool_requires_desktop_access(tool);

    // Assert
    assert!(!required);
}

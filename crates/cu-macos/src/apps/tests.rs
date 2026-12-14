// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `list_apps` merge, sort and scan rules.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use cu_core::platform::AppEntry;

/// A per-test temporary home directory removed on drop.
struct TempHome {
    path: PathBuf,
}

/// The counter that keeps two temp homes in one process apart.
static NEXT_HOME: AtomicU64 = AtomicU64::new(0);

impl TempHome {
    /// Create an empty temporary home directory.
    fn new() -> io::Result<Self> {
        let id = NEXT_HOME.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("anton-cu-apps-{}-{id}", std::process::id()));
        std::fs::create_dir_all(&path)?;
        Ok(Self { path })
    }

    /// Return the home directory path.
    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempHome {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

use super::{
    MacApps, installed_apps_in, is_app_bundle, is_targetable, merge_apps, running_entry, scan_roots,
};

fn entry(name: &str, bundle_id: &str, pid: i32) -> AppEntry {
    AppEntry::new(name, bundle_id, pid)
}

#[test]
fn test_apps_new_keeps_the_home_directory() {
    // Act
    let apps = MacApps::new("/Users/ada");

    // Assert
    assert_eq!(apps.home(), Path::new("/Users/ada"));
}

#[test]
fn test_apps_merge_running_wins_on_bundle_id() {
    // Arrange
    let installed = vec![entry("Ada", "com.example.ada", 0)];
    let running = vec![entry("Ada Running", "com.example.ada", 42)];

    // Act
    let merged = merge_apps(installed, running);

    // Assert
    assert_eq!(merged, vec![entry("Ada Running", "com.example.ada", 42)]);
}

#[test]
fn test_apps_merge_keeps_installed_app_with_pid_zero() {
    // Arrange
    let installed = vec![entry("Ada", "com.example.ada", 0)];

    // Act
    let merged = merge_apps(installed, Vec::new());

    // Assert
    assert_eq!(merged, vec![entry("Ada", "com.example.ada", 0)]);
}

#[test]
fn test_apps_merge_sorts_by_name_case_insensitive() {
    // Arrange
    let installed = vec![
        entry("zeta", "com.example.zeta", 0),
        entry("Alpha", "com.example.alpha", 0),
    ];

    // Act
    let merged = merge_apps(installed, Vec::new());

    // Assert
    assert_eq!(
        merged
            .iter()
            .map(|app| app.name.as_str())
            .collect::<Vec<&str>>(),
        vec!["Alpha", "zeta"]
    );
}

#[test]
fn test_apps_merge_breaks_name_tie_by_bundle_id() {
    // Arrange
    let installed = vec![
        entry("Same", "com.example.b", 0),
        entry("Same", "com.example.a", 0),
    ];

    // Act
    let merged = merge_apps(installed, Vec::new());

    // Assert
    assert_eq!(
        merged
            .iter()
            .map(|app| app.bundle_id.as_str())
            .collect::<Vec<&str>>(),
        vec!["com.example.a", "com.example.b"]
    );
}

#[test]
fn test_apps_merge_drops_empty_name() {
    // Arrange
    let installed = vec![entry("", "com.example.empty", 0)];

    // Act
    let merged = merge_apps(installed, Vec::new());

    // Assert
    assert_eq!(merged, Vec::new());
}

#[test]
fn test_apps_merge_drops_empty_bundle_id() {
    // Arrange
    let installed = vec![entry("No id", "", 0)];

    // Act
    let merged = merge_apps(installed, Vec::new());

    // Assert
    assert_eq!(merged, Vec::new());
}

#[test]
fn test_apps_scan_roots_cover_user_system_and_home() {
    // Arrange
    let home = Path::new("/Users/ada");

    // Act
    let roots = scan_roots(home);

    // Assert
    assert_eq!(
        roots,
        vec![
            PathBuf::from("/Applications"),
            PathBuf::from("/System/Applications"),
            PathBuf::from("/Users/ada/Applications"),
        ]
    );
}

#[test]
fn test_apps_is_app_bundle_matches_dot_app_directory() {
    assert!(is_app_bundle(Path::new("/Applications/Ada.app")));
}

#[test]
fn test_apps_is_app_bundle_rejects_other_directory() {
    assert!(!is_app_bundle(Path::new("/Applications/Ada")));
}

/// Build an `Info.plist` document from its dictionary entries.
fn plist(entries: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\"><dict>{entries}</dict></plist>\n"
    )
}

/// Build one string entry of an `Info.plist` dictionary.
fn string_entry(key: &str, value: &str) -> String {
    format!("<key>{key}</key><string>{value}</string>")
}

/// Write one `.app` bundle with `info` under `root`.
fn write_bundle(
    root: &Path,
    app_name: &str,
    info: &str,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let bundle = root.join(app_name);
    let contents = bundle.join("Contents");
    std::fs::create_dir_all(&contents)?;
    std::fs::write(contents.join("Info.plist"), info)?;
    Ok(bundle)
}

#[test]
fn test_apps_is_targetable_accepts_a_regular_app() {
    assert!(is_targetable(false, false));
}

#[test]
fn test_apps_is_targetable_rejects_a_terminated_app() {
    assert!(!is_targetable(true, false));
}

#[test]
fn test_apps_is_targetable_rejects_a_prohibited_app() {
    assert!(!is_targetable(false, true));
}

#[test]
fn test_apps_is_targetable_rejects_a_terminated_prohibited_app() {
    assert!(!is_targetable(true, true));
}

#[test]
fn test_apps_running_entry_uses_name_and_pid() {
    // Act
    let listed = running_entry(Some("com.example.ada"), Some("Ada"), 42);

    // Assert
    assert_eq!(listed, Some(entry("Ada", "com.example.ada", 42)));
}

#[test]
fn test_apps_running_entry_falls_back_to_bundle_id_for_empty_name() {
    // Act
    let listed = running_entry(Some("com.example.ada"), Some(""), 42);

    // Assert
    assert_eq!(
        listed,
        Some(entry("com.example.ada", "com.example.ada", 42))
    );
}

#[test]
fn test_apps_running_entry_falls_back_to_bundle_id_for_absent_name() {
    // Act
    let listed = running_entry(Some("com.example.ada"), None, 42);

    // Assert
    assert_eq!(
        listed,
        Some(entry("com.example.ada", "com.example.ada", 42))
    );
}

#[test]
fn test_apps_running_entry_returns_none_for_empty_bundle_id() {
    // Act
    let listed = running_entry(Some(""), Some("Ada"), 42);

    // Assert
    assert_eq!(listed, None);
}

#[test]
fn test_apps_running_entry_returns_none_for_absent_bundle_id() {
    // Act
    let listed = running_entry(None, Some("Ada"), 42);

    // Assert
    assert_eq!(listed, None);
}

#[test]
fn test_apps_scan_prefers_display_name_over_bundle_name() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let home = TempHome::new()?;
    let apps = home.path().join("Applications");
    let info = plist(&format!(
        "{}{}{}",
        string_entry("CFBundleIdentifier", "com.example.ada"),
        string_entry("CFBundleDisplayName", "Ada Display"),
        string_entry("CFBundleName", "Ada Name")
    ));
    write_bundle(&apps, "Ada.app", &info)?;

    // Act
    let listed = installed_apps_in(&[apps]);

    // Assert
    assert_eq!(listed, vec![entry("Ada Display", "com.example.ada", 0)]);
    Ok(())
}

#[test]
fn test_apps_scan_falls_back_to_bundle_name() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let home = TempHome::new()?;
    let apps = home.path().join("Applications");
    let info = plist(&format!(
        "{}{}",
        string_entry("CFBundleIdentifier", "com.example.ada"),
        string_entry("CFBundleName", "Ada Name")
    ));
    write_bundle(&apps, "Ada.app", &info)?;

    // Act
    let listed = installed_apps_in(&[apps]);

    // Assert
    assert_eq!(listed, vec![entry("Ada Name", "com.example.ada", 0)]);
    Ok(())
}

#[test]
fn test_apps_scan_falls_back_to_the_file_stem() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let home = TempHome::new()?;
    let apps = home.path().join("Applications");
    let info = plist(&string_entry("CFBundleIdentifier", "com.example.ada"));
    write_bundle(&apps, "Ada.app", &info)?;

    // Act
    let listed = installed_apps_in(&[apps]);

    // Assert
    assert_eq!(listed, vec![entry("Ada", "com.example.ada", 0)]);
    Ok(())
}

#[test]
fn test_apps_scan_skips_a_non_string_display_name() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let home = TempHome::new()?;
    let apps = home.path().join("Applications");
    let info = plist(&format!(
        "{}{}{}",
        string_entry("CFBundleIdentifier", "com.example.ada"),
        "<key>CFBundleDisplayName</key><integer>7</integer>",
        string_entry("CFBundleName", "Ada Name")
    ));
    write_bundle(&apps, "Ada.app", &info)?;

    // Act
    let listed = installed_apps_in(&[apps]);

    // Assert
    assert_eq!(listed, vec![entry("Ada Name", "com.example.ada", 0)]);
    Ok(())
}

#[test]
fn test_apps_scan_skips_a_bundle_without_identifier() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let home = TempHome::new()?;
    let apps = home.path().join("Applications");
    let info = plist(&string_entry("CFBundleDisplayName", "Ada"));
    write_bundle(&apps, "Ada.app", &info)?;

    // Act
    let listed = installed_apps_in(&[apps]);

    // Assert
    assert_eq!(listed, Vec::new());
    Ok(())
}

#[test]
fn test_apps_scan_skips_a_bundle_with_an_empty_name() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let home = TempHome::new()?;
    let apps = home.path().join("Applications");
    let info = plist(&format!(
        "{}{}{}",
        string_entry("CFBundleIdentifier", "com.example.ada"),
        string_entry("CFBundleDisplayName", ""),
        string_entry("CFBundleName", "")
    ));
    write_bundle(&apps, "Ada.app", &info)?;

    // Act
    let listed = installed_apps_in(&[apps]);

    // Assert
    assert_eq!(listed, Vec::new());
    Ok(())
}

#[test]
fn test_apps_scan_skips_a_bundle_with_an_empty_identifier() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let home = TempHome::new()?;
    let apps = home.path().join("Applications");
    let info = plist(&format!(
        "{}{}",
        string_entry("CFBundleIdentifier", ""),
        string_entry("CFBundleDisplayName", "Ada")
    ));
    write_bundle(&apps, "Ada.app", &info)?;

    // Act
    let listed = installed_apps_in(&[apps]);

    // Assert
    assert_eq!(listed, Vec::new());
    Ok(())
}

#[test]
fn test_apps_scan_skips_a_non_app_child() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let home = TempHome::new()?;
    let apps = home.path().join("Applications");
    let info = plist(&string_entry("CFBundleIdentifier", "com.example.ada"));
    write_bundle(&apps, "Notes", &info)?;

    // Act
    let listed = installed_apps_in(&[apps]);

    // Assert
    assert_eq!(listed, Vec::new());
    Ok(())
}

#[test]
fn test_apps_scan_skips_a_missing_root() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let home = TempHome::new()?;
    let missing = home.path().join("Applications");

    // Act
    let listed = installed_apps_in(&[missing]);

    // Assert
    assert_eq!(listed, Vec::new());
    Ok(())
}

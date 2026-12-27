// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `list_apps` merge, sort and scan rules.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::input::pending_writes::PendingEditorWrites;
use cu_core::observation::snapshot::AxSnapshot;
use cu_core::platform::{
    AppClassification, AppEntry, AppId, AppLabel, AppUsage, CaptureRequest,
    MockObservationProvider, NodeAttrs, NodeRef, ObservationProvider, PermissionStatus,
    Permissions, PlatformError, PlatformWindow, ProcessAndWindows, SupplementalWindow,
    WindowBounds,
};

use objc2_foundation::NSDate;

use crate::ffi::{RawAxWindow, RawCgWindowInfo};
use crate::input::secondary_action::MacSecondaryActionHost;
use crate::permissions::{
    FullDiskAccessState, PermissionRuntime, PermissionSeams, PermissionValues,
};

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
        if let Err(error) = std::fs::remove_dir_all(&self.path) {
            assert_eq!(
                error.kind(),
                io::ErrorKind::NotFound,
                "temp home cleanup failed for {}",
                self.path.display()
            );
        }
    }
}

use mockall::predicate::eq;

use super::{
    LaunchDateSource, LaunchSeams, MacApps, MockLaunchDateSource, MockUsageMetadataSource,
    ProbeSeam, RunningAppView, SpotlightUsageMetadata, UsageMetadataSource, WorkspaceOps,
    activate_application_with, app_label_for, format_last_used_date, frontmost_pid_from,
    installed_apps_in, installed_bundle_path, is_app_bundle, is_targetable, launch_app_with,
    list_apps_with, merge_apps, running_app_ids, running_apps_from, running_bundle_path_from,
    running_entry, scan_roots, usage_from_parts,
};

fn default_ops() -> WorkspaceOps {
    WorkspaceOps {
        running: Arc::new(Vec::<AppEntry>::new),
        installed: Arc::new(|_| Vec::new()),
        open: Arc::new(|_, _| Ok(true)),
        now: Arc::new(|| Duration::ZERO),
        sleep: Arc::new(|_| {}),
        frontmost: Arc::new(|| None),
        running_pids: Arc::new(Vec::<i32>::new),
        activate: Arc::new(|_, _| false),
        cg_windows: Arc::new(|| Ok(Vec::new())),
        supplemental: Arc::new(|_, _| Ok(Vec::new())),
        usage: Arc::new(MockUsageMetadataSource::new()),
    }
}

fn test_permission_runtime() -> PermissionRuntime {
    PermissionRuntime::with_seams(PermissionSeams {
        probe_ax: Arc::new(|| true),
        probe_screen: Arc::new(|| false),
        probe_fda: Arc::new(|| Ok(FullDiskAccessState::Absent)),
        clock: Arc::new(crate::ctxmenu::SystemClock),
        sleeper: Arc::new(|_| {}),
        os_version: Arc::new(|| (27, 3)),
        stop: Arc::new(|| false),
        override_pane_verified: false,
    })
}

fn test_mac_runtime() -> (Arc<Mutex<PendingEditorWrites>>, MacSecondaryActionHost) {
    let pending_writes = Arc::new(Mutex::new(PendingEditorWrites::new()));
    let secondary_action = MacSecondaryActionHost::system_with_pending(Arc::clone(&pending_writes));
    (pending_writes, secondary_action)
}

fn test_mac_apps(ops: WorkspaceOps) -> MacApps {
    let (pending_writes, secondary_action) = test_mac_runtime();
    MacApps {
        home: PathBuf::from("/Users/ada"),
        ops,
        probes: ProbeSeam::new(|| false, || false),
        permission_runtime: test_permission_runtime(),
        observation: Arc::new(MockObservationProvider::new()),
        launch_date: Arc::new(MockLaunchDateSource::new()),
        pending_writes,
        secondary_action,
    }
}

fn test_mac_apps_with_probes(probes: ProbeSeam) -> MacApps {
    MacApps::with_probes("/Users/ada", probes)
}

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
fn test_apps_app_label_for_finds_running_pid_and_drops_empty_fields() {
    // Arrange
    let entries = vec![
        AppEntry::new("Ada", "com.example.ada", 42),
        AppEntry::new("", "", 7),
    ];

    // Act
    let found = app_label_for(&entries, 42);
    let empty = app_label_for(&entries, 7);
    let missing = app_label_for(&entries, 99);

    // Assert
    assert_eq!(
        (found, empty, missing),
        (
            Some(cu_core::platform::AppLabel {
                bundle_id: Some("com.example.ada".to_owned()),
                name: Some("Ada".to_owned()),
            }),
            Some(cu_core::platform::AppLabel {
                bundle_id: None,
                name: None,
            }),
            None,
        )
    );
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
fn test_apps_merge_sorts_by_localized_case_insensitive_name() {
    // Arrange: ordinal lowercase would put äpple and Éclair after zeta; the
    // macOS localized comparator keeps them in alphabetical order and the
    // case-insensitive tie falls back to the bundle id.
    let installed = vec![
        entry("zeta", "com.example.zeta", 0),
        entry("äpple", "com.example.apple", 0),
        entry("Alpha", "com.example.alpha1", 0),
        entry("alpha", "com.example.alpha2", 0),
        entry("Éclair", "com.example.eclair", 0),
        entry("Beta", "com.example.beta", 0),
        entry("eagle", "com.example.eagle", 0),
    ];
    let expected = vec![
        ("Alpha", "com.example.alpha1"),
        ("alpha", "com.example.alpha2"),
        ("äpple", "com.example.apple"),
        ("Beta", "com.example.beta"),
        ("eagle", "com.example.eagle"),
        ("Éclair", "com.example.eclair"),
        ("zeta", "com.example.zeta"),
    ];

    // Act
    let merged = merge_apps(installed, Vec::new());

    // Assert
    assert_eq!(
        merged
            .iter()
            .map(|app| (app.name.as_str(), app.bundle_id.as_str()))
            .collect::<Vec<(&str, &str)>>(),
        expected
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
    let running = vec![entry("No id running", "", 7)];

    // Act
    let merged = merge_apps(installed, running);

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
    assert!(is_targetable(false, false, false, false));
}

#[test]
fn test_apps_is_targetable_rejects_a_terminated_app() {
    assert!(!is_targetable(true, false, false, false));
}

#[test]
fn test_apps_is_targetable_rejects_a_prohibited_app() {
    assert!(!is_targetable(false, true, false, true));
}

#[test]
fn test_apps_is_targetable_rejects_a_terminated_prohibited_app() {
    assert!(!is_targetable(true, true, false, true));
}

#[test]
fn test_apps_is_targetable_accepts_an_accessory_app_with_a_window() {
    assert!(is_targetable(false, false, true, true));
}

#[test]
fn test_apps_is_targetable_rejects_an_accessory_app_without_a_window() {
    assert!(!is_targetable(false, false, true, false));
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

#[test]
fn test_apps_running_app_ids_maps_bundle_ids() {
    // Arrange
    let entries = vec![
        entry("Ada", "com.example.ada", 42),
        entry("Bo", "com.example.bo", 7),
    ];

    // Act
    let ids = running_app_ids(entries);

    // Assert
    assert_eq!(
        ids,
        vec![
            cu_core::platform::AppId::new("com.example.ada"),
            cu_core::platform::AppId::new("com.example.bo"),
        ]
    );
}

#[test]
fn test_permissions_status_maps_false_false() {
    let apps = test_mac_apps_with_probes(ProbeSeam::new(|| false, || false));

    let result = Permissions::status(&apps);

    assert_eq!(
        result,
        PermissionStatus {
            accessibility: false,
            screen_recording: false,
        }
    );
}

#[test]
fn test_permissions_status_maps_true_false() {
    let apps = test_mac_apps_with_probes(ProbeSeam::new(|| true, || false));

    let result = Permissions::status(&apps);

    assert_eq!(
        result,
        PermissionStatus {
            accessibility: true,
            screen_recording: false,
        }
    );
}

#[test]
fn test_permissions_status_maps_false_true() {
    let apps = test_mac_apps_with_probes(ProbeSeam::new(|| false, || true));

    let result = Permissions::status(&apps);

    assert_eq!(
        result,
        PermissionStatus {
            accessibility: false,
            screen_recording: true,
        }
    );
}

#[test]
fn test_permissions_status_maps_true_true() {
    let apps = test_mac_apps_with_probes(ProbeSeam::new(|| true, || true));

    let result = Permissions::status(&apps);

    assert_eq!(
        result,
        PermissionStatus {
            accessibility: true,
            screen_recording: true,
        }
    );
}

fn raw_cg_window(
    window_number: Option<i64>,
    owner_pid: Option<i64>,
    layer: Option<i64>,
    bounds: Option<WindowBounds>,
    title: Option<&str>,
) -> RawCgWindowInfo {
    RawCgWindowInfo {
        window_number,
        owner_pid,
        layer,
        bounds,
        title: title.map(str::to_owned),
    }
}

fn bounds(width: f64, height: f64) -> WindowBounds {
    WindowBounds {
        x: 1.0,
        y: 2.0,
        width,
        height,
    }
}

#[test]
fn test_apps_windows_maps_raw_entries_and_skips_missing_fields() {
    let mut ops = default_ops();
    ops.cg_windows = Arc::new(|| {
        Ok(vec![
            raw_cg_window(
                Some(10),
                Some(42),
                Some(0),
                Some(bounds(300.0, 200.0)),
                Some("Main"),
            ),
            raw_cg_window(Some(11), Some(43), Some(1), Some(bounds(50.0, 40.0)), None),
            raw_cg_window(
                None,
                Some(42),
                Some(0),
                Some(bounds(1.0, 1.0)),
                Some("No id"),
            ),
            raw_cg_window(Some(12), None, Some(0), Some(bounds(1.0, 1.0)), None),
            raw_cg_window(Some(13), Some(42), None, Some(bounds(1.0, 1.0)), None),
            raw_cg_window(Some(14), Some(42), Some(0), None, None),
            raw_cg_window(Some(-1), Some(42), Some(0), Some(bounds(1.0, 1.0)), None),
            raw_cg_window(
                Some(i64::from(u32::MAX) + 1),
                Some(42),
                Some(0),
                Some(bounds(1.0, 1.0)),
                None,
            ),
            raw_cg_window(
                Some(15),
                Some(i64::from(i32::MAX) + 1),
                Some(0),
                Some(bounds(1.0, 1.0)),
                None,
            ),
            raw_cg_window(
                Some(16),
                Some(42),
                Some(i64::from(i32::MAX) + 1),
                Some(bounds(1.0, 1.0)),
                None,
            ),
        ])
    });
    let apps = test_mac_apps(ops);

    let result = ProcessAndWindows::windows(&apps);

    assert_eq!(
        result,
        Ok(vec![
            PlatformWindow {
                window_id: 10,
                pid: 42,
                layer: 0,
                bounds: bounds(300.0, 200.0),
                title: "Main".to_owned(),
            },
            PlatformWindow {
                window_id: 11,
                pid: 43,
                layer: 1,
                bounds: bounds(50.0, 40.0),
                title: String::new(),
            },
        ])
    );
}

#[test]
fn test_apps_windows_maps_typed_error_from_seam() {
    let mut ops = default_ops();
    ops.cg_windows = Arc::new(|| Err(PlatformError::Unavailable));
    let apps = test_mac_apps(ops);

    let result = ProcessAndWindows::windows(&apps);

    assert_eq!(result, Err(PlatformError::Unavailable));
}

fn raw_ax_window(
    window_id: Option<u32>,
    subrole: Option<&str>,
    title: Option<&str>,
    position: Option<[f64; 2]>,
    size: Option<[f64; 2]>,
) -> RawAxWindow {
    RawAxWindow {
        window_id,
        subrole: subrole.map(str::to_owned),
        title: title.map(str::to_owned),
        position,
        size,
    }
}

#[test]
fn test_apps_supplemental_windows_maps_raw_entries_and_skips_missing_fields() {
    let seen = Arc::new(AtomicU64::new(0));
    let record = Arc::clone(&seen);
    let mut ops = default_ops();
    ops.supplemental = Arc::new(move |pid, timeout| {
        record.store(
            ((pid as u32 as u64) << 32) | u64::from(timeout.to_bits()),
            Ordering::Relaxed,
        );
        Ok(vec![
            raw_ax_window(
                Some(7),
                Some("AXStandardWindow"),
                Some("Main"),
                Some([1.0, 2.0]),
                Some([30.0, 40.0]),
            ),
            raw_ax_window(Some(8), None, None, Some([0.0, 0.0]), Some([10.0, 20.0])),
            raw_ax_window(
                None,
                Some("AXStandardWindow"),
                Some("No id"),
                Some([1.0, 2.0]),
                Some([30.0, 40.0]),
            ),
            raw_ax_window(
                Some(0),
                Some("AXStandardWindow"),
                Some("Zero"),
                Some([1.0, 2.0]),
                Some([30.0, 40.0]),
            ),
            raw_ax_window(
                Some(9),
                Some("AXStandardWindow"),
                Some("No pos"),
                None,
                Some([30.0, 40.0]),
            ),
            raw_ax_window(
                Some(10),
                Some("AXStandardWindow"),
                Some("No size"),
                Some([1.0, 2.0]),
                None,
            ),
        ])
    });
    let apps = test_mac_apps(ops);

    let result = ProcessAndWindows::supplemental_windows(&apps, 42, 0.2);

    assert_eq!(
        result,
        Ok(vec![
            SupplementalWindow {
                window_id: 7,
                subrole: "AXStandardWindow".to_owned(),
                title: "Main".to_owned(),
                bounds: WindowBounds {
                    x: 1.0,
                    y: 2.0,
                    width: 30.0,
                    height: 40.0,
                },
            },
            SupplementalWindow {
                window_id: 8,
                subrole: String::new(),
                title: String::new(),
                bounds: WindowBounds {
                    x: 0.0,
                    y: 0.0,
                    width: 10.0,
                    height: 20.0,
                },
            },
        ])
    );
    assert_eq!(
        seen.load(Ordering::Relaxed),
        (42_u64 << 32) | u64::from(0.2_f32.to_bits())
    );
}

#[test]
fn test_apps_supplemental_windows_maps_typed_error_from_seam() {
    let mut ops = default_ops();
    ops.supplemental = Arc::new(|_, _| Err(PlatformError::TimedOut));
    let apps = test_mac_apps(ops);

    let result = ProcessAndWindows::supplemental_windows(&apps, 42, 0.2);

    assert_eq!(result, Err(PlatformError::TimedOut));
}

#[test]
fn test_apps_mac_apps_observation_provider_delegates_to_the_delegate() {
    let mut provider = MockObservationProvider::new();
    provider
        .expect_read_node_attrs()
        .withf(|node| node.index() == 1)
        .times(1)
        .returning(|_| {
            Ok(NodeAttrs {
                role: Some("AXButton".to_owned()),
                ..NodeAttrs::default()
            })
        });
    provider
        .expect_set_messaging_timeout()
        .withf(|seconds| *seconds == 0.2)
        .times(1)
        .returning(|_| ());
    provider
        .expect_classify_app()
        .withf(|pid| *pid == 42)
        .times(1)
        .returning(|_| AppClassification {
            is_electron: true,
            ..AppClassification::default()
        });
    provider
        .expect_prime_chromium_ax()
        .withf(|pid| *pid == 42)
        .times(1)
        .returning(|_| ());
    provider
        .expect_acquire_monitor()
        .withf(|pid| *pid == 42)
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .withf(|request| request.pid == 42 && request.window_id == Some(7))
        .times(1)
        .returning(|request| {
            Ok(AxSnapshot {
                pid: request.pid,
                primary_window_id: request.window_id,
                ..AxSnapshot::default()
            })
        });
    provider
        .expect_readback_capture()
        .withf(|pid, window_id| *pid == 42 && *window_id == Some(7))
        .times(1)
        .returning(|_, _| Ok(()));
    let mut apps = test_mac_apps(default_ops());
    apps.observation = Arc::new(provider);
    let request = CaptureRequest {
        pid: 42,
        window_id: Some(7),
    };

    let attrs = ObservationProvider::read_node_attrs(&apps, &NodeRef::new(1));
    ObservationProvider::set_messaging_timeout(&apps, 0.2);
    let classification = ObservationProvider::classify_app(&apps, 42);
    ObservationProvider::prime_chromium_ax(&apps, 42);
    let monitor = ObservationProvider::acquire_monitor(&apps, 42);
    let captured = ObservationProvider::capture_snapshot(&apps, &request);
    let readback = ObservationProvider::readback_capture(&apps, 42, Some(7));

    assert_eq!(
        attrs,
        Ok(NodeAttrs {
            role: Some("AXButton".to_owned()),
            ..NodeAttrs::default()
        })
    );
    assert_eq!(
        classification,
        AppClassification {
            is_electron: true,
            has_cef: false,
            has_chromium_input_surface: false,
        }
    );
    assert_eq!(
        (
            monitor,
            captured.map(|snapshot| snapshot.primary_window_id),
            readback,
        ),
        (Ok(()), Ok(Some(7)), Ok(()))
    );
}

fn running_view(
    terminated: bool,
    prohibited: bool,
    accessory: bool,
    bundle_id: Option<&str>,
    name: Option<&str>,
    pid: i32,
) -> RunningAppView {
    RunningAppView {
        terminated,
        prohibited,
        accessory,
        bundle_id: bundle_id.map(str::to_owned),
        name: name.map(str::to_owned),
        pid,
    }
}

#[test]
fn test_apps_running_apps_from_filters_and_maps_entries() {
    let entries = running_apps_from(
        [
            running_view(
                false,
                false,
                false,
                Some("com.example.ada"),
                Some("Ada"),
                42,
            ),
            running_view(
                true,
                false,
                false,
                Some("com.example.dead"),
                Some("Dead"),
                7,
            ),
            running_view(false, true, false, Some("com.example.bg"), Some("Bg"), 8),
            running_view(false, false, false, None, Some("No id"), 9),
            running_view(false, false, false, Some(""), Some("Empty id"), 10),
            running_view(
                false,
                false,
                false,
                Some("com.example.fallback"),
                Some(""),
                11,
            ),
        ],
        &BTreeSet::new(),
    );

    assert_eq!(
        entries,
        vec![
            entry("Ada", "com.example.ada", 42),
            entry("com.example.fallback", "com.example.fallback", 11),
        ]
    );
}

#[test]
fn test_apps_running_apps_from_keeps_accessory_app_with_window() {
    // Arrange
    let views = [running_view(
        false,
        false,
        true,
        Some("com.example.menubar"),
        Some("Menu Bar"),
        42,
    )];
    let window_pids = BTreeSet::from([42]);

    // Act
    let entries = running_apps_from(views, &window_pids);

    // Assert
    assert_eq!(entries, vec![entry("Menu Bar", "com.example.menubar", 42)]);
}

#[test]
fn test_apps_running_apps_from_drops_accessory_app_without_window() {
    // Arrange
    let views = [running_view(
        false,
        false,
        true,
        Some("com.example.menubar"),
        Some("Menu Bar"),
        42,
    )];
    let window_pids = BTreeSet::from([7]);

    // Act
    let entries = running_apps_from(views, &window_pids);

    // Assert
    assert_eq!(entries, Vec::<AppEntry>::new());
}

#[test]
fn test_apps_running_apps_from_drops_prohibited_app_even_with_window() {
    // Arrange
    let views = [running_view(
        false,
        true,
        false,
        Some("com.example.bg"),
        Some("Bg"),
        42,
    )];
    let window_pids = BTreeSet::from([42]);

    // Act
    let entries = running_apps_from(views, &window_pids);

    // Assert
    assert_eq!(entries, Vec::<AppEntry>::new());
}

#[test]
fn test_apps_list_apps_with_running_only_skips_installed_scan() {
    let installed_called = Cell::new(false);
    let listed = list_apps_with(true, vec![entry("Ada", "com.example.ada", 42)], || {
        installed_called.set(true);
        vec![entry("Installed", "com.example.installed", 0)]
    });

    assert_eq!(listed, vec![entry("Ada", "com.example.ada", 42)]);
    assert!(!installed_called.get());
}

#[test]
fn test_apps_list_apps_with_full_scope_merges_installed_entries() {
    let listed = list_apps_with(false, vec![entry("Ada", "com.example.ada", 42)], || {
        vec![entry("Bo", "com.example.bo", 0)]
    });

    assert_eq!(
        listed,
        vec![
            entry("Ada", "com.example.ada", 42),
            entry("Bo", "com.example.bo", 0),
        ]
    );
}

#[test]
fn test_apps_launch_app_with_dotted_name_uses_bundle_flag_and_returns_pid() {
    let opened = RefCell::new(Vec::<(String, String)>::new());
    let running_calls = Cell::new(0_usize);
    let open = |flag: &str, app: &str| {
        opened.borrow_mut().push((flag.to_owned(), app.to_owned()));
        Ok(true)
    };
    let running = || {
        running_calls.set(running_calls.get() + 1);
        vec![entry("Ada", "com.example.ada", 42)]
    };
    let now = || Duration::ZERO;
    let sleep = |_: Duration| {};
    let seams = LaunchSeams {
        open: &open,
        running: &running,
        now: &now,
        sleep: &sleep,
    };

    let result = launch_app_with("com.example.ada", Duration::from_secs(2), &seams);

    assert_eq!(result, Ok(Some(42)));
    assert_eq!(
        opened.borrow().clone(),
        vec![("-b".to_owned(), "com.example.ada".to_owned())]
    );
    assert_eq!(running_calls.get(), 1);
}

#[test]
fn test_apps_launch_app_with_plain_name_uses_application_flag() {
    let opened = RefCell::new(Vec::<(String, String)>::new());
    let open = |flag: &str, app: &str| {
        opened.borrow_mut().push((flag.to_owned(), app.to_owned()));
        Ok(true)
    };
    let running = || vec![entry("Safari", "com.apple.Safari", 77)];
    let now = || Duration::ZERO;
    let sleep = |_: Duration| {};
    let seams = LaunchSeams {
        open: &open,
        running: &running,
        now: &now,
        sleep: &sleep,
    };

    let result = launch_app_with("Safari", Duration::from_secs(2), &seams);

    assert_eq!(result, Ok(Some(77)));
    assert_eq!(
        opened.borrow().clone(),
        vec![("-a".to_owned(), "Safari".to_owned())]
    );
}

#[test]
fn test_apps_launch_app_with_failed_open_returns_none_without_polling() {
    let running_calls = Cell::new(0_usize);
    let open = |_: &str, _: &str| Ok(false);
    let running = || {
        running_calls.set(running_calls.get() + 1);
        Vec::<AppEntry>::new()
    };
    let now = || Duration::ZERO;
    let sleep = |_: Duration| {};
    let seams = LaunchSeams {
        open: &open,
        running: &running,
        now: &now,
        sleep: &sleep,
    };

    let result = launch_app_with("Safari", Duration::from_secs(2), &seams);

    assert_eq!(result, Ok(None));
    assert_eq!(running_calls.get(), 0);
}

#[test]
fn test_apps_launch_app_with_open_error_returns_unavailable() {
    let running_calls = Cell::new(0_usize);
    let open = |_: &str, _: &str| Err(PlatformError::Unavailable);
    let running = || {
        running_calls.set(running_calls.get() + 1);
        Vec::<AppEntry>::new()
    };
    let now = || Duration::ZERO;
    let sleep = |_: Duration| {};
    let seams = LaunchSeams {
        open: &open,
        running: &running,
        now: &now,
        sleep: &sleep,
    };

    let result = launch_app_with("Safari", Duration::from_secs(2), &seams);

    assert_eq!(result, Err(PlatformError::Unavailable));
    assert_eq!(running_calls.get(), 0);
}

#[test]
fn test_apps_launch_app_with_timeout_returns_none_and_backs_off() {
    let now = Cell::new(Duration::ZERO);
    let sleeps = RefCell::new(Vec::new());
    let running_calls = Cell::new(0_usize);
    let open = |_: &str, _: &str| Ok(true);
    let running = || {
        running_calls.set(running_calls.get() + 1);
        Vec::<AppEntry>::new()
    };
    let now_reader = || now.get();
    let sleep = |wait: Duration| {
        sleeps.borrow_mut().push(wait);
        now.set(now.get() + wait);
    };
    let seams = LaunchSeams {
        open: &open,
        running: &running,
        now: &now_reader,
        sleep: &sleep,
    };

    let result = launch_app_with("Ghost", Duration::from_millis(100), &seams);

    assert_eq!(result, Ok(None));
    assert_eq!(
        sleeps.borrow().clone(),
        vec![
            Duration::from_millis(10),
            Duration::from_millis(20),
            Duration::from_millis(40),
            Duration::from_millis(30),
        ]
    );
    assert_eq!(running_calls.get(), 5);
    assert_eq!(now.get(), Duration::from_millis(100));
}

#[test]
fn test_apps_launch_app_with_retry_skips_zero_pid_and_returns_pid() {
    let now = Cell::new(Duration::ZERO);
    let polls = Cell::new(0_usize);
    let open = |_: &str, _: &str| Ok(true);
    let running = || {
        let poll = polls.get();
        polls.set(poll + 1);
        match poll {
            0 => vec![entry("Ghost", "com.example.ghost", 0)],
            1 => vec![entry("Ghost", "com.example.ghost", 99)],
            _ => Vec::new(),
        }
    };
    let now_reader = || now.get();
    let sleep = |wait: Duration| now.set(now.get() + wait);
    let seams = LaunchSeams {
        open: &open,
        running: &running,
        now: &now_reader,
        sleep: &sleep,
    };

    let result = launch_app_with("com.example.ghost", Duration::from_secs(2), &seams);

    assert_eq!(result, Ok(Some(99)));
    assert_eq!(polls.get(), 2);
    assert_eq!(now.get(), Duration::from_millis(10));
}

#[test]
fn test_apps_launch_app_with_max_timeout_saturates_deadline() {
    let now = Cell::new(Duration::from_secs(1));
    let polls = Cell::new(0_usize);
    let open = |_: &str, _: &str| Ok(true);
    let running = || {
        polls.set(polls.get() + 1);
        Vec::<AppEntry>::new()
    };
    let now_reader = || now.get();
    let sleep = |_: Duration| now.set(Duration::MAX);
    let seams = LaunchSeams {
        open: &open,
        running: &running,
        now: &now_reader,
        sleep: &sleep,
    };

    let result = launch_app_with("Ghost", Duration::MAX, &seams);

    assert_eq!(result, Ok(None));
    assert_eq!(polls.get(), 2);
}

#[test]
fn test_apps_frontmost_pid_from_maps_a_present_application() {
    let result = frontmost_pid_from(Some(42_i32), |pid| *pid);

    assert_eq!(result, Some(42));
}

#[test]
fn test_apps_frontmost_pid_from_returns_none_for_absent_application() {
    let result = frontmost_pid_from(None::<i32>, |pid| *pid);

    assert_eq!(result, None);
}

#[test]
fn test_apps_activate_application_with_missing_pid_returns_unavailable() {
    let activated = Cell::new(false);
    let result = activate_application_with(42, None, [7, 8], |_, _| {
        activated.set(true);
        true
    });

    assert_eq!(result, Err(PlatformError::Unavailable));
    assert!(!activated.get());
}

#[test]
fn test_apps_activate_application_with_matching_pid_returns_ok() {
    let activated = Cell::new(None::<(i32, Option<u32>)>);
    let result = activate_application_with(42, Some(7), [7, 42, 8], |pid, window_id| {
        activated.set(Some((pid, window_id)));
        true
    });

    assert_eq!(result, Ok(()));
    assert_eq!(activated.get(), Some((42, Some(7))));
}

#[test]
fn test_apps_activate_application_with_refused_activation_returns_denied() {
    let activated = Cell::new(false);
    let result = activate_application_with(42, Some(7), [7, 42, 8], |_, _| {
        activated.set(true);
        false
    });

    assert_eq!(result, Err(PlatformError::Denied));
    assert!(activated.get());
}

#[test]
fn rt25_activate_no_raise_honors_window_id() {
    let seen = Arc::new(AtomicU64::new(0));
    let record = Arc::clone(&seen);
    let mut ops = default_ops();
    ops.running_pids = Arc::new(|| vec![42]);
    ops.activate = Arc::new(move |pid, window_id| {
        let id = u64::from(window_id.unwrap_or(u32::MAX));
        record.store(((pid as u32 as u64) << 32) | id, Ordering::Relaxed);
        pid == 42 && window_id == Some(7)
    });
    let apps = test_mac_apps(ops);

    let result = ProcessAndWindows::activate_application(&apps, 42, Some(7));

    assert_eq!(result, Ok(()));
    assert_eq!(
        seen.load(Ordering::Relaxed),
        (42_u64 << 32) | u64::from(7_u32)
    );
}

#[test]
fn test_apps_mac_apps_running_apps_maps_seam_entries() {
    let mut ops = default_ops();
    ops.running = Arc::new(|| vec![entry("Ada", "com.example.ada", 42)]);
    let apps = test_mac_apps(ops);

    let result = ProcessAndWindows::running_apps(&apps);

    assert_eq!(result, Ok(vec![AppId::new("com.example.ada")]));
}

#[test]
fn test_apps_mac_apps_list_apps_running_only_skips_seam_installed_entries() {
    let installed_calls = Arc::new(AtomicUsize::new(0));
    let calls = Arc::clone(&installed_calls);
    let mut ops = default_ops();
    ops.running = Arc::new(|| vec![entry("Ada", "com.example.ada", 42)]);
    ops.installed = Arc::new(move |_| {
        calls.fetch_add(1, Ordering::Relaxed);
        vec![entry("Installed", "com.example.installed", 0)]
    });
    let apps = test_mac_apps(ops);

    let result = ProcessAndWindows::list_apps(&apps, true);

    assert_eq!(result, Ok(vec![entry("Ada", "com.example.ada", 42)]));
    assert_eq!(installed_calls.load(Ordering::Relaxed), 0);
}

#[test]
fn test_apps_mac_apps_list_apps_full_merges_seam_installed_entries() {
    let installed_calls = Arc::new(AtomicUsize::new(0));
    let calls = Arc::clone(&installed_calls);
    let mut ops = default_ops();
    ops.running = Arc::new(|| vec![entry("Ada", "com.example.ada", 42)]);
    ops.installed = Arc::new(move |_| {
        calls.fetch_add(1, Ordering::Relaxed);
        vec![entry("Bo", "com.example.bo", 0)]
    });
    let apps = test_mac_apps(ops);

    let result = ProcessAndWindows::list_apps(&apps, false);

    assert_eq!(
        result,
        Ok(vec![
            entry("Ada", "com.example.ada", 42),
            entry("Bo", "com.example.bo", 0),
        ])
    );
    assert_eq!(installed_calls.load(Ordering::Relaxed), 1);
}

#[test]
fn test_apps_mac_apps_app_label_uses_seam_running_entries() {
    let mut ops = default_ops();
    ops.running = Arc::new(|| vec![entry("Ada", "com.example.ada", 42)]);
    let apps = test_mac_apps(ops);

    let result = ProcessAndWindows::app_label(&apps, 42);

    assert_eq!(
        result,
        Some(AppLabel {
            bundle_id: Some("com.example.ada".to_owned()),
            name: Some("Ada".to_owned()),
        })
    );
}

#[test]
fn test_apps_mac_apps_launch_app_uses_seam_callbacks() {
    let opened = Arc::new(AtomicBool::new(false));
    let record = Arc::clone(&opened);
    let mut ops = default_ops();
    ops.open = Arc::new(move |flag, app| {
        record.store(flag == "-b" && app == "com.example.ada", Ordering::Relaxed);
        Ok(true)
    });
    ops.running = Arc::new(|| vec![entry("Ada", "com.example.ada", 42)]);
    let apps = test_mac_apps(ops);

    let result = ProcessAndWindows::launch_app(&apps, "com.example.ada", Duration::from_secs(2));

    assert_eq!(result, Ok(Some(42)));
    assert!(opened.load(Ordering::Relaxed));
}

#[test]
fn test_apps_mac_apps_frontmost_pid_uses_seam_callback() {
    let mut ops = default_ops();
    ops.frontmost = Arc::new(|| Some(42));
    let apps = test_mac_apps(ops);

    let result = ProcessAndWindows::frontmost_pid(&apps);

    assert_eq!(result, Some(42));
}

#[test]
fn test_apps_mac_apps_activate_application_uses_seam_pids_and_activation() {
    let activated = Arc::new(AtomicBool::new(false));
    let record = Arc::clone(&activated);
    let mut ops = default_ops();
    ops.running_pids = Arc::new(|| vec![7, 42]);
    ops.activate = Arc::new(move |pid, window_id| {
        record.store(pid == 42 && window_id.is_none(), Ordering::Relaxed);
        true
    });
    let apps = test_mac_apps(ops);

    let result = ProcessAndWindows::activate_application(&apps, 42, None);

    assert_eq!(result, Ok(()));
    assert!(activated.load(Ordering::Relaxed));
}

#[test]
fn test_apps_mac_apps_clock_uses_seam_now() {
    let mut ops = default_ops();
    ops.now = Arc::new(|| Duration::from_millis(5));
    let apps = test_mac_apps(ops);

    let result = cu_core::clock::Clock::now(&apps);

    assert_eq!(result, Duration::from_millis(5));
}

#[test]
fn test_apps_mac_apps_launch_date_bits_delegates_to_the_launch_date_source() {
    // Arrange
    let mut source = MockLaunchDateSource::new();
    source
        .expect_launch_date_bits()
        .with(eq(42))
        .times(1)
        .return_const(Some(0x0123_4567_89ab_cdef));
    let (pending_writes, secondary_action) = test_mac_runtime();
    let apps = MacApps {
        home: PathBuf::from("/Users/ada"),
        ops: default_ops(),
        probes: ProbeSeam::new(|| false, || false),
        permission_runtime: test_permission_runtime(),
        observation: Arc::new(MockObservationProvider::new()),
        launch_date: Arc::new(source),
        pending_writes,
        secondary_action,
    };

    // Act
    let bits = apps.launch_date_bits(42);

    // Assert
    assert_eq!(bits, Some(0x0123_4567_89ab_cdef));
}

#[test]
fn test_apps_system_launch_date_reports_none_for_missing_pid() {
    // Arrange / Act
    let bits = super::SystemLaunchDate.launch_date_bits(i32::MAX);

    // Assert
    assert_eq!(bits, None);
}

#[test]
fn test_apps_mac_apps_debug_shows_home_only() {
    let apps = test_mac_apps(default_ops());

    let rendered = format!("{apps:?}");

    assert_eq!(rendered, "MacApps { home: \"/Users/ada\" }");
    assert_eq!(apps, MacApps::new("/Users/ada"));
}

#[test]
fn test_apps_system_operations_tolerate_the_host() {
    let home = std::env::temp_dir();
    let apps = MacApps::new(home.clone());
    let pid = i32::try_from(std::process::id()).expect("process id fits in i32");
    assert_eq!(Permissions::status(&apps), Permissions::status(&apps));

    match ProcessAndWindows::windows(&apps) {
        Ok(windows) => {
            assert!(windows.iter().all(|window| window.bounds.width >= 0.0));
        }
        Err(error) => assert_eq!(error, PlatformError::Unavailable),
    }
    match ProcessAndWindows::supplemental_windows(&apps, pid, 0.2) {
        Ok(windows) => {
            assert!(windows.iter().all(|window| window.window_id != 0));
        }
        Err(error) => assert_eq!(error, PlatformError::Unavailable),
    }
    if let Some(label) = ProcessAndWindows::app_label(&apps, pid) {
        assert!(label.bundle_id.is_some() || label.name.is_some());
    }
    if let Some(frontmost) = ProcessAndWindows::frontmost_pid(&apps) {
        assert!(frontmost > 0);
    }
    assert_eq!(
        ObservationProvider::classify_app(&apps, pid),
        ObservationProvider::classify_app(&apps, pid)
    );
    assert!(matches!(
        ObservationProvider::acquire_monitor(&apps, pid),
        Ok(()) | Err(PlatformError::Unavailable)
    ));
    assert!(matches!(
        ObservationProvider::readback_capture(&apps, pid, None),
        Ok(()) | Err(PlatformError::Unavailable)
    ));
    match ObservationProvider::capture_snapshot(
        &apps,
        &CaptureRequest {
            pid,
            window_id: None,
        },
    ) {
        Ok(snapshot) => {
            assert_eq!(snapshot.pid, pid);
            assert_eq!(snapshot.node_count, snapshot.nodes.len());
        }
        Err(error) => assert_eq!(error, PlatformError::Unavailable),
    }

    assert_eq!(apps.home(), home.as_path());
}

#[test]
fn test_apps_sleep_uses_the_injected_sleep_seam() {
    let slept = Arc::new(std::sync::Mutex::new(Vec::new()));
    let recorded = Arc::clone(&slept);
    let mut ops = default_ops();
    ops.sleep = Arc::new(move |duration| {
        let _ = recorded.lock().map(|mut values| values.push(duration));
    });
    let apps = test_mac_apps(ops);

    apps.sleep(Duration::from_millis(7));

    assert_eq!(
        slept.lock().ok().map(|values| values.to_vec()),
        Some(vec![Duration::from_millis(7)])
    );
}

#[test]
fn test_apps_permission_runtime_exposes_the_injected_seams() {
    // Arrange
    let apps = test_mac_apps(default_ops());

    // Act
    let values = apps.permission_runtime().probe();

    // Assert
    assert_eq!(
        values,
        PermissionValues {
            accessibility: true,
            screen_recording: false,
        }
    );
}

#[test]
fn test_apps_new_builds_a_permission_runtime() {
    // Act
    let apps = MacApps::new("/Users/ada");

    // Assert
    assert_eq!(
        format!("{:?}", apps.permission_runtime()),
        "PermissionRuntime { override_pane_verified: false, .. }"
    );
}

#[test]
fn test_apps_mac_apps_app_usage_delegates_to_usage_source() {
    // Arrange
    let expected = AppUsage {
        last_used_date: Some("2026-12-27T12:34:56Z".to_owned()),
        use_count: Some(7),
    };
    let mut source = MockUsageMetadataSource::new();
    source
        .expect_usage_metadata()
        .with(eq("com.example.ada"))
        .times(1)
        .returning({
            let expected = expected.clone();
            move |_| Some(expected.clone())
        });
    let mut ops = default_ops();
    ops.usage = Arc::new(source);
    let apps = test_mac_apps(ops);

    // Act
    let usage = ProcessAndWindows::app_usage(&apps, "com.example.ada");

    // Assert
    assert_eq!(usage, Some(expected));
}

#[test]
fn test_apps_mac_apps_app_usage_returns_none_when_source_returns_none() {
    // Arrange
    let mut source = MockUsageMetadataSource::new();
    source
        .expect_usage_metadata()
        .with(eq("com.example.ada"))
        .times(1)
        .returning(|_| None);
    let mut ops = default_ops();
    ops.usage = Arc::new(source);
    let apps = test_mac_apps(ops);

    // Act
    let usage = ProcessAndWindows::app_usage(&apps, "com.example.ada");

    // Assert
    assert_eq!(usage, None);
}

#[test]
fn test_apps_spotlight_usage_metadata_returns_none_for_missing_bundle() {
    // Arrange
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let record = Arc::clone(&seen);
    let source = SpotlightUsageMetadata::with_bundle_path(move |bundle_id| {
        let _ = record
            .lock()
            .map(|mut values| values.push(bundle_id.to_owned()));
        None
    });

    // Act
    let usage = source.usage_metadata("com.example.missing");

    // Assert
    assert_eq!(usage, None);
    assert_eq!(
        seen.lock().ok().map(|values| values.to_vec()),
        Some(vec!["com.example.missing".to_owned()])
    );
}

#[test]
fn test_apps_spotlight_usage_metadata_returns_none_for_unindexed_bundle()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let home = TempHome::new()?;
    let missing = home.path().join("Missing.app");
    let resolved = missing.clone();
    let source = SpotlightUsageMetadata::with_bundle_path(move |_| Some(resolved.clone()));

    // Act
    let usage = source.usage_metadata("com.example.missing");

    // Assert
    assert_eq!(usage, None);
    Ok(())
}

#[test]
fn test_apps_format_last_used_date_returns_iso8601_utc_seconds() {
    // Arrange
    let date = NSDate::dateWithTimeIntervalSince1970(1_798_374_896.0);

    // Act
    let formatted = format_last_used_date(&date);

    // Assert
    assert_eq!(formatted, "2026-12-27T12:34:56Z");
}

#[test]
fn test_apps_usage_from_parts_returns_none_when_both_absent() {
    // Act
    let usage = usage_from_parts(None, None);

    // Assert
    assert_eq!(usage, None);
}

#[test]
fn test_apps_usage_from_parts_maps_both_fields() {
    // Act
    let usage = usage_from_parts(Some("2026-12-27T12:34:56Z".to_owned()), Some(7));

    // Assert
    assert_eq!(
        usage,
        Some(AppUsage {
            last_used_date: Some("2026-12-27T12:34:56Z".to_owned()),
            use_count: Some(7),
        })
    );
}

#[test]
fn test_apps_usage_from_parts_maps_a_single_field() {
    // Act
    let usage = usage_from_parts(None, Some(4));

    // Assert
    assert_eq!(
        usage,
        Some(AppUsage {
            last_used_date: None,
            use_count: Some(4),
        })
    );
}

#[test]
fn test_apps_installed_bundle_path_finds_matching_bundle() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let home = TempHome::new()?;
    let apps = home.path().join("Applications");
    let info = plist(&string_entry("CFBundleIdentifier", "com.example.ada"));
    let bundle = write_bundle(&apps, "Ada.app", &info)?;

    // Act
    let found = installed_bundle_path("com.example.ada", &[apps]);

    // Assert
    assert_eq!(found, Some(bundle));
    Ok(())
}

#[test]
fn test_apps_installed_bundle_path_returns_none_for_missing_bundle()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let home = TempHome::new()?;
    let apps = home.path().join("Applications");
    let info = plist(&string_entry("CFBundleIdentifier", "com.example.ada"));
    write_bundle(&apps, "Ada.app", &info)?;

    // Act
    let found = installed_bundle_path("com.example.bo", &[apps]);

    // Assert
    assert_eq!(found, None);
    Ok(())
}

#[test]
fn test_apps_installed_bundle_path_skips_missing_root() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let home = TempHome::new()?;
    let missing = home.path().join("Applications");

    // Act
    let found = installed_bundle_path("com.example.ada", &[missing]);

    // Assert
    assert_eq!(found, None);
    Ok(())
}

#[test]
fn test_apps_installed_bundle_path_skips_non_app_child() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let home = TempHome::new()?;
    let apps = home.path().join("Applications");
    let info = plist(&string_entry("CFBundleIdentifier", "com.example.ada"));
    write_bundle(&apps, "Notes", &info)?;

    // Act
    let found = installed_bundle_path("com.example.ada", &[apps]);

    // Assert
    assert_eq!(found, None);
    Ok(())
}

#[test]
fn test_apps_running_bundle_path_from_returns_matching_path() {
    // Arrange
    let applications = vec![
        (
            Some("com.example.ada".to_owned()),
            Some(PathBuf::from("/Applications/Ada.app")),
        ),
        (
            Some("com.example.bo".to_owned()),
            Some(PathBuf::from("/Applications/Bo.app")),
        ),
    ];

    // Act
    let found = running_bundle_path_from("com.example.bo", applications);

    // Assert
    assert_eq!(found, Some(PathBuf::from("/Applications/Bo.app")));
}

#[test]
fn test_apps_running_bundle_path_from_skips_match_without_path() {
    // Arrange
    let applications = vec![
        (Some("com.example.ada".to_owned()), None),
        (
            Some("com.example.ada".to_owned()),
            Some(PathBuf::from("/Applications/Ada.app")),
        ),
    ];

    // Act
    let found = running_bundle_path_from("com.example.ada", applications);

    // Assert
    assert_eq!(found, Some(PathBuf::from("/Applications/Ada.app")));
}

#[test]
fn test_apps_running_bundle_path_from_returns_none_for_missing_bundle() {
    // Arrange
    let applications = vec![
        (None, None),
        (
            Some("com.example.bo".to_owned()),
            Some(PathBuf::from("/Applications/Bo.app")),
        ),
    ];

    // Act
    let found = running_bundle_path_from("com.example.ada", applications);

    // Assert
    assert_eq!(found, None);
}

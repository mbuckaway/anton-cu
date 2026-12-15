// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `list_apps` merge, sort and scan rules.

use std::cell::{Cell, RefCell};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use cu_core::platform::{AppEntry, AppId, AppLabel, PlatformError, ProcessAndWindows};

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

use super::{
    LaunchSeams, MacApps, RunningAppView, WorkspaceOps, activate_application_with, app_label_for,
    frontmost_pid_from, installed_apps_in, is_app_bundle, is_targetable, launch_app_with,
    list_apps_with, merge_apps, running_app_ids, running_apps_from, running_entry, scan_roots,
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
        activate_pid: Arc::new(|_| false),
    }
}

fn test_mac_apps(ops: WorkspaceOps) -> MacApps {
    MacApps {
        home: PathBuf::from("/Users/ada"),
        ops,
    }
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
fn test_apps_platform_observation_methods_return_typed_unavailable() {
    // Arrange
    let apps = MacApps::new("/Users/ada");
    let request = cu_core::platform::CaptureRequest {
        pid: 42,
        window_id: Some(7),
    };

    // Act
    let windows = cu_core::platform::ProcessAndWindows::windows(&apps);
    let supplemental = cu_core::platform::ProcessAndWindows::supplemental_windows(&apps, 42, 0.2);
    let permissions = cu_core::platform::Permissions::status(&apps);
    let attrs = cu_core::platform::ObservationProvider::read_node_attrs(
        &apps,
        &cu_core::platform::NodeRef::new(1),
    );
    let classification = cu_core::platform::ObservationProvider::classify_app(&apps, 42);
    cu_core::platform::ObservationProvider::prime_chromium_ax(&apps, 42);
    cu_core::platform::ObservationProvider::set_messaging_timeout(&apps, 0.2);
    let monitor = cu_core::platform::ObservationProvider::acquire_monitor(&apps, 42);
    let captured = cu_core::platform::ObservationProvider::capture_snapshot(&apps, &request);
    let readback = cu_core::platform::ObservationProvider::readback_capture(&apps, 42, Some(7));
    let first = cu_core::clock::Clock::now(&apps);
    let second = cu_core::clock::Clock::now(&apps);

    // Assert
    assert_eq!(
        (
            windows,
            supplemental,
            permissions,
            attrs,
            classification,
            monitor,
            captured,
            readback,
        ),
        (
            Err(cu_core::platform::PlatformError::Unavailable),
            Err(cu_core::platform::PlatformError::Unavailable),
            cu_core::platform::PermissionStatus {
                accessibility: false,
                screen_recording: false,
            },
            Err(cu_core::platform::AxError::MultiAttribute),
            cu_core::platform::AppClassification::default(),
            Err(cu_core::platform::PlatformError::Unavailable),
            Err(cu_core::platform::PlatformError::Unavailable),
            Err(cu_core::platform::PlatformError::Unavailable),
        )
    );
    assert!(second >= first);
}

fn running_view(
    terminated: bool,
    prohibited: bool,
    bundle_id: Option<&str>,
    name: Option<&str>,
    pid: i32,
) -> RunningAppView {
    RunningAppView {
        terminated,
        prohibited,
        bundle_id: bundle_id.map(str::to_owned),
        name: name.map(str::to_owned),
        pid,
    }
}

#[test]
fn test_apps_running_apps_from_filters_and_maps_entries() {
    let entries = running_apps_from([
        running_view(false, false, Some("com.example.ada"), Some("Ada"), 42),
        running_view(true, false, Some("com.example.dead"), Some("Dead"), 7),
        running_view(false, true, Some("com.example.bg"), Some("Bg"), 8),
        running_view(false, false, None, Some("No id"), 9),
        running_view(false, false, Some(""), Some("Empty id"), 10),
        running_view(false, false, Some("com.example.fallback"), Some(""), 11),
    ]);

    assert_eq!(
        entries,
        vec![
            entry("Ada", "com.example.ada", 42),
            entry("com.example.fallback", "com.example.fallback", 11),
        ]
    );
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
    let result = activate_application_with(
        42,
        [7, 8],
        |pid| *pid,
        |_| {
            activated.set(true);
            true
        },
    );

    assert_eq!(result, Err(PlatformError::Unavailable));
    assert!(!activated.get());
}

#[test]
fn test_apps_activate_application_with_matching_pid_returns_ok() {
    let activated = Cell::new(None::<i32>);
    let result = activate_application_with(
        42,
        [7, 42, 8],
        |pid| *pid,
        |pid| {
            activated.set(Some(*pid));
            true
        },
    );

    assert_eq!(result, Ok(()));
    assert_eq!(activated.get(), Some(42));
}

#[test]
fn test_apps_activate_application_with_refused_activation_returns_denied() {
    let activated = Cell::new(false);
    let result = activate_application_with(
        42,
        [7, 42, 8],
        |pid| *pid,
        |_| {
            activated.set(true);
            false
        },
    );

    assert_eq!(result, Err(PlatformError::Denied));
    assert!(activated.get());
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
    ops.activate_pid = Arc::new(move |pid| {
        record.store(pid == 42, Ordering::Relaxed);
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
fn test_apps_mac_apps_debug_shows_home_only() {
    let apps = test_mac_apps(default_ops());

    let rendered = format!("{apps:?}");

    assert_eq!(rendered, "MacApps { home: \"/Users/ada\" }");
    assert_eq!(apps, MacApps::new("/Users/ada"));
}

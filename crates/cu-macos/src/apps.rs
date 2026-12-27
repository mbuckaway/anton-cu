// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `list_apps` implementation over AppKit and the file system.
//!
//! The crate scans the three application roots for `.app` bundles and merges
//! the `NSWorkspace` running apps on top. A running app wins on its bundle id,
//! and the result is sorted by localized case-insensitive name, then bundle id
//! (`source-inventory.md:198`; `tool-schemas.json` `list_apps`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use cu_core::clock::Clock;
use cu_core::input::pending_writes::PendingEditorWrites;
use cu_core::observation::snapshot::AxSnapshot;
use cu_core::platform::{
    AppClassification, AppEntry, AppId, AppLabel, AppUsage, AxError, CaptureRequest, NodeAttrs,
    NodeRef, ObservationProvider, PermissionStatus, Permissions, PlatformError, PlatformWindow,
    ProcessAndWindows, SupplementalWindow, WindowBounds,
};
use objc2::AnyThread;
use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};
use objc2_foundation::{
    NSBundle, NSDate, NSISO8601DateFormatOptions, NSISO8601DateFormatter, NSMetadataItem, NSNumber,
    NSString, NSURL,
};

use crate::ax::chromium::{BundleInfoSource, SystemBundleInfo};
use crate::ax::live::LiveObservation;
use crate::ffi::{RawAxWindow, RawCgWindowInfo};
use crate::input::secondary_action::MacSecondaryActionHost;
use crate::permissions::PermissionRuntime;

/// Return the monotonic uptime since the process first read the clock.
fn monotonic_now() -> Duration {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed()
}

/// The system application roots.
const SYSTEM_ROOTS: [&str; 2] = ["/Applications", "/System/Applications"];

/// The `Info.plist` keys that carry a display name, in preference order.
const NAME_KEYS: [&str; 2] = ["CFBundleDisplayName", "CFBundleName"];

/// The first wait between launch-app pid polls.
const LAUNCH_POLL_INITIAL: Duration = Duration::from_millis(10);

/// The largest wait between launch-app pid polls.
const LAUNCH_POLL_MAX: Duration = Duration::from_millis(100);

type RunningEntriesFn = dyn Fn() -> Vec<AppEntry> + Send + Sync;
type InstalledEntriesFn = dyn Fn(&Path) -> Vec<AppEntry> + Send + Sync;
type OpenFn = dyn Fn(&str, &str) -> Result<bool, PlatformError> + Send + Sync;
type DurationFn = dyn Fn() -> Duration + Send + Sync;
type SleepFn = dyn Fn(Duration) + Send + Sync;
type FrontmostFn = dyn Fn() -> Option<i32> + Send + Sync;
type RunningPidsFn = dyn Fn() -> Vec<i32> + Send + Sync;
type ActivateFn = dyn Fn(i32, Option<u32>) -> bool + Send + Sync;
type CgWindowsFn = dyn Fn() -> Result<Vec<RawCgWindowInfo>, PlatformError> + Send + Sync;
type SupplementalFn = dyn Fn(i32, f32) -> Result<Vec<RawAxWindow>, PlatformError> + Send + Sync;
type BundlePathFn = dyn Fn(&str) -> Option<PathBuf> + Send + Sync;

/// The permission probes used by [`MacApps`].
#[derive(Clone)]
pub(crate) struct ProbeSeam {
    accessibility: Arc<dyn Fn() -> bool + Send + Sync>,
    screen_recording: Arc<dyn Fn() -> bool + Send + Sync>,
}

impl ProbeSeam {
    /// Create a probe seam from two injected probes.
    pub(crate) fn new(
        accessibility: impl Fn() -> bool + Send + Sync + 'static,
        screen_recording: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Self {
        Self {
            accessibility: Arc::new(accessibility),
            screen_recording: Arc::new(screen_recording),
        }
    }

    fn system() -> Self {
        Self::new(
            crate::ffi::accessibility_trusted,
            crate::ffi::screen_recording_granted,
        )
    }
}

/// The command and workspace callbacks that back [`MacApps`].
#[derive(Clone)]
struct WorkspaceOps {
    running: Arc<RunningEntriesFn>,
    installed: Arc<InstalledEntriesFn>,
    open: Arc<OpenFn>,
    now: Arc<DurationFn>,
    sleep: Arc<SleepFn>,
    frontmost: Arc<FrontmostFn>,
    running_pids: Arc<RunningPidsFn>,
    activate: Arc<ActivateFn>,
    cg_windows: Arc<CgWindowsFn>,
    supplemental: Arc<SupplementalFn>,
    usage: Arc<dyn UsageMetadataSource>,
}

impl WorkspaceOps {
    fn system(home: &Path) -> Self {
        Self {
            running: Arc::new(running_apps),
            installed: Arc::new(installed_apps),
            open: Arc::new(|flag, app| {
                Command::new("/usr/bin/open")
                    .arg("-g")
                    .arg(flag)
                    .arg(app)
                    .status()
                    .map(|status| status.success())
                    .map_err(|_| PlatformError::Unavailable)
            }),
            now: Arc::new(monotonic_now),
            sleep: Arc::new(std::thread::sleep),
            frontmost: Arc::new(|| {
                frontmost_pid_from(
                    NSWorkspace::sharedWorkspace().frontmostApplication(),
                    |application| application.processIdentifier(),
                )
            }),
            running_pids: Arc::new(|| {
                let workspace = NSWorkspace::sharedWorkspace();
                let applications = workspace.runningApplications();
                applications
                    .iter()
                    .map(|application| application.processIdentifier())
                    .collect()
            }),
            activate: Arc::new(|pid, window_id| {
                crate::ffi::activate_no_raise(pid, window_id).is_ok()
            }),
            cg_windows: Arc::new(crate::ffi::copy_on_screen_windows),
            supplemental: Arc::new(|pid, timeout_seconds| {
                crate::ffi::copy_application_windows(pid, timeout_seconds)
                    .map_err(PlatformError::from)
            }),
            usage: Arc::new(SpotlightUsageMetadata::system(home.to_path_buf())),
        }
    }
}

/// Read read-only usage metadata for one application bundle.
#[cfg_attr(test, mockall::automock)]
pub(crate) trait UsageMetadataSource: Send + Sync {
    /// Return the usage metadata for `bundle_id`, when available.
    fn usage_metadata(&self, bundle_id: &str) -> Option<AppUsage>;
}

/// The Spotlight attribute that stores the last-used timestamp.
const SPOTLIGHT_LAST_USED_ATTRIBUTE: &str = "kMDItemLastUsedDate";

/// The Spotlight attribute that stores the use count.
const SPOTLIGHT_USE_COUNT_ATTRIBUTE: &str = "kMDItemUseCount";

/// Spotlight usage source that resolves bundle paths and reads metadata.
struct SpotlightUsageMetadata {
    bundle_path: Arc<BundlePathFn>,
}

impl SpotlightUsageMetadata {
    fn system(home: PathBuf) -> Self {
        Self {
            bundle_path: Arc::new(move |bundle_id| bundle_path_for(bundle_id, &home)),
        }
    }

    #[cfg(test)]
    fn with_bundle_path(
        bundle_path: impl Fn(&str) -> Option<PathBuf> + Send + Sync + 'static,
    ) -> Self {
        Self {
            bundle_path: Arc::new(bundle_path),
        }
    }
}

impl UsageMetadataSource for SpotlightUsageMetadata {
    fn usage_metadata(&self, bundle_id: &str) -> Option<AppUsage> {
        let path = (self.bundle_path)(bundle_id)?;
        spotlight_usage(&path)
    }
}

/// Read the launch-date bits of one running process.
#[cfg_attr(test, mockall::automock)]
pub(crate) trait LaunchDateSource: Send + Sync {
    /// Return the 64-bit launch-date value for `pid`, when known.
    fn launch_date_bits(&self, pid: i32) -> Option<u64>;
}

struct SystemLaunchDate;

impl LaunchDateSource for SystemLaunchDate {
    fn launch_date_bits(&self, pid: i32) -> Option<u64> {
        let application = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
        let seconds = application.launchDate()?.timeIntervalSince1970();
        Some(seconds.to_bits())
    }
}

/// The `list_apps` implementation for the current user.
#[derive(Clone)]
pub struct MacApps {
    home: PathBuf,
    ops: WorkspaceOps,
    probes: ProbeSeam,
    permission_runtime: PermissionRuntime,
    observation: Arc<dyn ObservationProvider + Send + Sync>,
    launch_date: Arc<dyn LaunchDateSource>,
    pending_writes: Arc<Mutex<PendingEditorWrites>>,
    secondary_action: MacSecondaryActionHost,
}

impl fmt::Debug for MacApps {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MacApps")
            .field("home", &self.home)
            .finish()
    }
}

impl PartialEq for MacApps {
    fn eq(&self, other: &Self) -> bool {
        self.home == other.home
    }
}

impl Eq for MacApps {}

impl MacApps {
    /// Create the lister for `home`.
    #[must_use]
    pub fn new(home: impl Into<PathBuf>) -> Self {
        let home = home.into();
        let ops = WorkspaceOps::system(&home);
        let label_ops = ops.clone();
        let app_label = Arc::new(move |pid| app_label_for(&(label_ops.running)(), pid));
        let bundle_info: Arc<dyn BundleInfoSource> = Arc::new(SystemBundleInfo);
        let pending_writes = Arc::new(Mutex::new(PendingEditorWrites::new()));
        let secondary_action =
            MacSecondaryActionHost::system_with_pending(Arc::clone(&pending_writes));
        Self {
            home,
            ops,
            probes: ProbeSeam::system(),
            permission_runtime: PermissionRuntime::system(),
            observation: Arc::new(LiveObservation::system(app_label, bundle_info)),
            launch_date: Arc::new(SystemLaunchDate),
            pending_writes,
            secondary_action,
        }
    }

    /// Create a test lister with injected permission probes.
    #[cfg(test)]
    pub(crate) fn with_probes(home: impl Into<PathBuf>, probes: ProbeSeam) -> Self {
        let mut apps = Self::new(home);
        apps.probes = probes;
        apps
    }

    /// Return the home directory whose `Applications` folder is scanned.
    #[must_use]
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// Return the TCC permission runtime for this host.
    #[must_use]
    pub fn permission_runtime(&self) -> &PermissionRuntime {
        &self.permission_runtime
    }

    /// Return the launch-date bits for `pid`, when measurable.
    #[must_use]
    pub fn launch_date_bits(&self, pid: i32) -> Option<u64> {
        self.launch_date.launch_date_bits(pid)
    }

    /// Return the shared pending-editor-write table.
    #[must_use]
    pub fn pending_writes_table(&self) -> Arc<Mutex<PendingEditorWrites>> {
        Arc::clone(&self.pending_writes)
    }

    /// Return the secondary-action host backed by the shared pending table.
    #[must_use]
    pub fn secondary_action_host_ref(&self) -> &MacSecondaryActionHost {
        &self.secondary_action
    }

    /// Wait `duration` on the platform sleep seam.
    pub fn sleep(&self, duration: Duration) {
        (self.ops.sleep)(duration);
    }
}

impl ProcessAndWindows for MacApps {
    fn running_apps(&self) -> Result<Vec<AppId>, PlatformError> {
        Ok(running_app_ids((self.ops.running)()))
    }

    fn list_apps(&self, running_only: bool) -> Result<Vec<AppEntry>, PlatformError> {
        let running = (self.ops.running)();
        Ok(list_apps_with(running_only, running, || {
            (self.ops.installed)(&self.home)
        }))
    }

    fn app_usage(&self, bundle_id: &str) -> Option<AppUsage> {
        self.ops.usage.usage_metadata(bundle_id)
    }

    fn windows(&self) -> Result<Vec<PlatformWindow>, PlatformError> {
        let raw = (self.ops.cg_windows)()?;
        Ok(platform_windows_from(raw))
    }

    fn supplemental_windows(
        &self,
        pid: i32,
        timeout_seconds: f32,
    ) -> Result<Vec<SupplementalWindow>, PlatformError> {
        let raw = (self.ops.supplemental)(pid, timeout_seconds)?;
        Ok(supplemental_windows_from(raw))
    }

    fn app_label(&self, pid: i32) -> Option<AppLabel> {
        app_label_for(&(self.ops.running)(), pid)
    }

    fn launch_app(&self, app: &str, timeout: Duration) -> Result<Option<i32>, PlatformError> {
        let seams = LaunchSeams {
            open: &*self.ops.open,
            running: &*self.ops.running,
            now: &*self.ops.now,
            sleep: &*self.ops.sleep,
        };
        launch_app_with(app, timeout, &seams)
    }

    fn frontmost_pid(&self) -> Option<i32> {
        (self.ops.frontmost)()
    }

    fn activate_application(&self, pid: i32, window_id: Option<u32>) -> Result<(), PlatformError> {
        let pids = (self.ops.running_pids)();
        activate_application_with(pid, window_id, pids, |candidate, id| {
            (self.ops.activate)(candidate, id)
        })
    }
}

/// One running-application view read from the workspace.
struct RunningAppView {
    terminated: bool,
    prohibited: bool,
    accessory: bool,
    bundle_id: Option<String>,
    name: Option<String>,
    pid: i32,
}

/// Filter and map running-application views into targetable entries.
fn running_apps_from(
    apps: impl IntoIterator<Item = RunningAppView>,
    window_pids: &BTreeSet<i32>,
) -> Vec<AppEntry> {
    apps.into_iter()
        .filter(|app| {
            is_targetable(
                app.terminated,
                app.prohibited,
                app.accessory,
                window_pids.contains(&app.pid),
            )
        })
        .filter_map(|app| running_entry(app.bundle_id.as_deref(), app.name.as_deref(), app.pid))
        .collect()
}

/// Merge running entries with the installed entries that `installed` returns.
fn list_apps_with(
    running_only: bool,
    running: Vec<AppEntry>,
    installed: impl FnOnce() -> Vec<AppEntry>,
) -> Vec<AppEntry> {
    if running_only {
        merge_apps(Vec::new(), running)
    } else {
        merge_apps(installed(), running)
    }
}

/// The command and workspace callbacks used by [`launch_app_with`].
struct LaunchSeams<'a> {
    open: &'a dyn Fn(&str, &str) -> Result<bool, PlatformError>,
    running: &'a dyn Fn() -> Vec<AppEntry>,
    now: &'a dyn Fn() -> Duration,
    sleep: &'a dyn Fn(Duration),
}

/// Open an app and poll for its pid until `timeout`.
fn launch_app_with(
    app: &str,
    timeout: Duration,
    seams: &LaunchSeams<'_>,
) -> Result<Option<i32>, PlatformError> {
    let flag = if app.contains('.') { "-b" } else { "-a" };
    let opened = (seams.open)(flag, app)?;
    if !opened {
        return Ok(None);
    }
    let deadline = (seams.now)().checked_add(timeout).unwrap_or(Duration::MAX);
    let mut wait = LAUNCH_POLL_INITIAL;
    loop {
        let launched = (seams.running)()
            .into_iter()
            .find(|entry| entry.pid > 0 && (entry.bundle_id == app || entry.name == app));
        if let Some(entry) = launched {
            return Ok(Some(entry.pid));
        }
        let current = (seams.now)();
        if current >= deadline {
            return Ok(None);
        }
        let wait_for = wait.min(deadline.saturating_sub(current));
        (seams.sleep)(wait_for);
        wait = wait.saturating_mul(2).min(LAUNCH_POLL_MAX);
    }
}

/// Map an optional frontmost application through its process id.
fn frontmost_pid_from<A>(frontmost: Option<A>, process_id: impl FnOnce(&A) -> i32) -> Option<i32> {
    frontmost.map(|application| process_id(&application))
}

/// Find the matching application and activate it without raising a window.
fn activate_application_with(
    pid: i32,
    window_id: Option<u32>,
    pids: impl IntoIterator<Item = i32>,
    activate: impl FnOnce(i32, Option<u32>) -> bool,
) -> Result<(), PlatformError> {
    let Some(candidate) = pids.into_iter().find(|candidate| *candidate == pid) else {
        return Err(PlatformError::Unavailable);
    };
    if activate(candidate, window_id) {
        Ok(())
    } else {
        Err(PlatformError::Denied)
    }
}

/// Map raw CGWindow records to platform windows, skipping missing required fields.
fn platform_windows_from(raw: Vec<RawCgWindowInfo>) -> Vec<PlatformWindow> {
    raw.into_iter().filter_map(platform_window_from).collect()
}

fn platform_window_from(raw: RawCgWindowInfo) -> Option<PlatformWindow> {
    let window_id = u32::try_from(raw.window_number?).ok()?;
    let pid = i32::try_from(raw.owner_pid?).ok()?;
    let layer = i32::try_from(raw.layer?).ok()?;
    let bounds = raw.bounds?;
    Some(PlatformWindow {
        window_id,
        pid,
        layer,
        bounds,
        title: raw.title.unwrap_or_default(),
    })
}

/// Map raw AX window records to supplemental windows, skipping missing required fields.
fn supplemental_windows_from(raw: Vec<RawAxWindow>) -> Vec<SupplementalWindow> {
    raw.into_iter()
        .filter_map(supplemental_window_from)
        .collect()
}

fn supplemental_window_from(raw: RawAxWindow) -> Option<SupplementalWindow> {
    let window_id = raw.window_id.filter(|window_id| *window_id != 0)?;
    let [x, y] = raw.position?;
    let [width, height] = raw.size?;
    Some(SupplementalWindow {
        window_id,
        subrole: raw.subrole.unwrap_or_default(),
        title: raw.title.unwrap_or_default(),
        bounds: WindowBounds {
            x,
            y,
            width,
            height,
        },
    })
}

/// Build the app label for one running pid from the running app list.
fn app_label_for(entries: &[AppEntry], pid: i32) -> Option<AppLabel> {
    let entry = entries.iter().find(|entry| entry.pid == pid)?;
    Some(AppLabel {
        bundle_id: (!entry.bundle_id.is_empty()).then(|| entry.bundle_id.clone()),
        name: (!entry.name.is_empty()).then(|| entry.name.clone()),
    })
}

impl Clock for MacApps {
    fn now(&self) -> Duration {
        (self.ops.now)()
    }
}

impl Permissions for MacApps {
    fn status(&self) -> PermissionStatus {
        PermissionStatus {
            accessibility: (self.probes.accessibility)(),
            screen_recording: (self.probes.screen_recording)(),
        }
    }
}

impl ObservationProvider for MacApps {
    fn read_node_attrs(&self, node: &NodeRef) -> Result<NodeAttrs, AxError> {
        self.observation.read_node_attrs(node)
    }

    fn set_messaging_timeout(&self, seconds: f32) {
        self.observation.set_messaging_timeout(seconds);
    }

    fn classify_app(&self, pid: i32) -> AppClassification {
        self.observation.classify_app(pid)
    }

    fn prime_chromium_ax(&self, pid: i32) {
        self.observation.prime_chromium_ax(pid);
    }

    fn acquire_monitor(&self, pid: i32) -> Result<(), PlatformError> {
        self.observation.acquire_monitor(pid)
    }

    fn capture_snapshot(&self, request: &CaptureRequest) -> Result<AxSnapshot, PlatformError> {
        self.observation.capture_snapshot(request)
    }

    fn readback_capture(&self, pid: i32, window_id: Option<u32>) -> Result<(), PlatformError> {
        self.observation.readback_capture(pid, window_id)
    }
}

/// Map running app entries to their bundle identifiers.
fn running_app_ids(entries: Vec<AppEntry>) -> Vec<AppId> {
    entries
        .into_iter()
        .map(|entry| AppId::new(entry.bundle_id))
        .collect()
}

/// Compare two app names with the source's localized case-insensitive order.
fn compare_app_names(left: &str, right: &str) -> std::cmp::Ordering {
    NSString::from_str(left)
        .localizedCaseInsensitiveCompare(&NSString::from_str(right))
        .into()
}

/// Merge installed and running apps and sort the result.
///
/// A running entry replaces an installed entry with the same bundle id. An
/// entry with an empty name or bundle id is dropped. Names sort by localized
/// case-insensitive compare, with ties broken by bundle id (`list-apps.md`
/// §3 step 8).
#[must_use]
pub fn merge_apps(installed: Vec<AppEntry>, running: Vec<AppEntry>) -> Vec<AppEntry> {
    let mut merged: BTreeMap<String, AppEntry> = BTreeMap::new();
    for entry in installed {
        if !entry.bundle_id.is_empty() {
            merged.insert(entry.bundle_id.clone(), entry);
        }
    }
    for entry in running {
        if !entry.bundle_id.is_empty() {
            merged.insert(entry.bundle_id.clone(), entry);
        }
    }
    let mut entries: Vec<AppEntry> = merged
        .into_values()
        .filter(|entry| !entry.name.is_empty())
        .collect();
    entries.sort_by(|left, right| {
        compare_app_names(&left.name, &right.name)
            .then_with(|| left.bundle_id.cmp(&right.bundle_id))
    });
    entries
}

/// Return the three application roots, with the user root under `home`.
#[must_use]
pub fn scan_roots(home: &Path) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = SYSTEM_ROOTS.iter().map(PathBuf::from).collect();
    roots.push(home.join("Applications"));
    roots
}

/// Return true when `path` names an `.app` directory.
#[must_use]
pub fn is_app_bundle(path: &Path) -> bool {
    path.extension().and_then(|extension| extension.to_str()) == Some("app")
}

/// Scan the three application roots under `home`.
fn installed_apps(home: &Path) -> Vec<AppEntry> {
    installed_apps_in(&scan_roots(home))
}

/// Scan `roots` for installed application bundles.
fn installed_apps_in(roots: &[PathBuf]) -> Vec<AppEntry> {
    let mut entries = Vec::new();
    for root in roots {
        let Ok(children) = std::fs::read_dir(root) else {
            continue;
        };
        for child in children.flatten() {
            let path = child.path();
            if !is_app_bundle(&path) {
                continue;
            }
            if let Some(entry) = bundle_entry(&path) {
                entries.push(entry);
            }
        }
    }
    entries
}

/// Read one bundle's identifier and name, or return `None`.
fn bundle_entry(path: &Path) -> Option<AppEntry> {
    let text = path.to_str()?;
    let bundle = NSBundle::bundleWithPath(&NSString::from_str(text))?;
    let bundle_id = bundle.bundleIdentifier()?.to_string();
    let name = NAME_KEYS
        .iter()
        .find_map(|key| info_string(&bundle, key))
        .or_else(|| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .map(str::to_owned)
        })?;
    if bundle_id.is_empty() || name.is_empty() {
        return None;
    }
    Some(AppEntry::new(name, bundle_id, 0))
}

/// Read one `Info.plist` string value.
fn info_string(bundle: &NSBundle, key: &str) -> Option<String> {
    let value = bundle.objectForInfoDictionaryKey(&NSString::from_str(key))?;
    let text = value.downcast::<NSString>().ok()?;
    Some(text.to_string())
}

/// Resolve the bundle path for `bundle_id` from running apps, then installed roots.
fn bundle_path_for(bundle_id: &str, home: &Path) -> Option<PathBuf> {
    running_bundle_path(bundle_id).or_else(|| installed_bundle_path(bundle_id, &scan_roots(home)))
}

/// Find the bundle path of a running app with `bundle_id`.
fn running_bundle_path(bundle_id: &str) -> Option<PathBuf> {
    let applications = NSWorkspace::sharedWorkspace().runningApplications();
    let views = applications.iter().map(|application| {
        let path = application
            .bundleURL()
            .and_then(|url| url.path())
            .map(|path| PathBuf::from(path.to_string()));
        (
            application.bundleIdentifier().map(|id| id.to_string()),
            path,
        )
    });
    running_bundle_path_from(bundle_id, views)
}

/// Find the first running app view whose bundle id matches and has a path.
fn running_bundle_path_from(
    bundle_id: &str,
    applications: impl IntoIterator<Item = (Option<String>, Option<PathBuf>)>,
) -> Option<PathBuf> {
    applications.into_iter().find_map(|(app_id, path)| {
        if app_id.as_deref() == Some(bundle_id) {
            path
        } else {
            None
        }
    })
}

/// Return the installed bundle path with `bundle_id` under `roots`.
fn installed_bundle_path(bundle_id: &str, roots: &[PathBuf]) -> Option<PathBuf> {
    roots
        .iter()
        .find_map(|root| installed_bundle_in_root(bundle_id, root))
}

/// Scan one root for an `.app` bundle with `bundle_id`.
fn installed_bundle_in_root(bundle_id: &str, root: &Path) -> Option<PathBuf> {
    let children = std::fs::read_dir(root).ok()?;
    children
        .flatten()
        .map(|child| child.path())
        .find(|path| is_app_bundle(path) && bundle_identifier(path).as_deref() == Some(bundle_id))
}

/// Read the bundle identifier of one bundle path.
fn bundle_identifier(path: &Path) -> Option<String> {
    let text = path.to_str()?;
    let bundle = NSBundle::bundleWithPath(&NSString::from_str(text))?;
    Some(bundle.bundleIdentifier()?.to_string())
}

/// Read Spotlight usage metadata for the bundle at `path`.
fn spotlight_usage(path: &Path) -> Option<AppUsage> {
    let text = path.to_str()?;
    let url = NSURL::fileURLWithPath(&NSString::from_str(text));
    let item = NSMetadataItem::initWithURL(NSMetadataItem::alloc(), &url)?;
    let last_used_date = item
        .valueForAttribute(&NSString::from_str(SPOTLIGHT_LAST_USED_ATTRIBUTE))
        .and_then(|value| value.downcast::<NSDate>().ok())
        .map(|date| format_last_used_date(&date));
    let use_count = item
        .valueForAttribute(&NSString::from_str(SPOTLIGHT_USE_COUNT_ATTRIBUTE))
        .and_then(|value| value.downcast::<NSNumber>().ok())
        .map(|count| count.longLongValue());
    usage_from_parts(last_used_date, use_count)
}

/// Format `date` as an ISO 8601 UTC timestamp with seconds precision.
fn format_last_used_date(date: &NSDate) -> String {
    let formatter = NSISO8601DateFormatter::new();
    formatter.setFormatOptions(NSISO8601DateFormatOptions::WithInternetDateTime);
    formatter.stringFromDate(date).to_string()
}

/// Combine the present Spotlight attribute values into usage metadata.
fn usage_from_parts(last_used_date: Option<String>, use_count: Option<i64>) -> Option<AppUsage> {
    if last_used_date.is_none() && use_count.is_none() {
        return None;
    }
    Some(AppUsage {
        last_used_date,
        use_count,
    })
}

/// Return the pids of the on-screen windows that the source filters against.
fn running_window_pids() -> BTreeSet<i32> {
    let Ok(windows) = crate::ffi::copy_on_screen_windows() else {
        return BTreeSet::new();
    };
    windows
        .iter()
        .filter_map(|window| window.owner_pid)
        .filter_map(|pid| i32::try_from(pid).ok())
        .collect()
}

/// Return the running apps that a tool can target.
fn running_apps() -> Vec<AppEntry> {
    let workspace = NSWorkspace::sharedWorkspace();
    let apps = workspace.runningApplications();
    let window_pids = running_window_pids();
    let views = apps.iter().map(|app| RunningAppView {
        terminated: app.isTerminated(),
        prohibited: app.activationPolicy() == NSApplicationActivationPolicy::Prohibited,
        accessory: app.activationPolicy() == NSApplicationActivationPolicy::Accessory,
        bundle_id: app.bundleIdentifier().map(|value| value.to_string()),
        name: app.localizedName().map(|value| value.to_string()),
        pid: app.processIdentifier(),
    });
    running_apps_from(views, &window_pids)
}

/// Return true when the running app is targetable.
///
/// A regular app is always targetable; an accessory app (menu-bar app) is
/// targetable only when it owns an on-screen window (`list-apps.md` §3 step 4).
fn is_targetable(terminated: bool, prohibited: bool, accessory: bool, has_window: bool) -> bool {
    !terminated && !prohibited && (!accessory || has_window)
}

/// Build an entry for one running application.
///
/// Return `None` for an absent or empty bundle id. An absent or empty name
/// falls back to the bundle id.
fn running_entry(bundle_id: Option<&str>, name: Option<&str>, pid: i32) -> Option<AppEntry> {
    let bundle_id = bundle_id?;
    if bundle_id.is_empty() {
        return None;
    }
    let name = name.filter(|name| !name.is_empty()).unwrap_or(bundle_id);
    Some(AppEntry::new(name, bundle_id, pid))
}

#[cfg(test)]
mod tests;

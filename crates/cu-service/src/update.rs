// SPDX-License-Identifier: LicenseRef-Proprietary

//! Update composition for the service (RE9 RT93/RT94).
//!
//! This is the only crate that carries the network client (`ureq`) and the
//! macOS platform implementation. The trust chain lives in `cu-core::update`:
//! the contract checks the minisign signature over `SHA256SUMS` with the
//! embedded public key before it reads or accepts a per-asset digest.
//!
//! The short-lived `anton-cu update` helper reads the prepared recovery
//! journal, refuses an unreadable stored schema before any platform call, runs
//! the apply state machine once and writes `auto-upgrade-status.json`. It
//! prints one JSON line and never retries unattended.

use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use cu_core::clock::Clock;
use cu_core::paths::InstallPaths;
use cu_core::update::UpdateError;
use cu_core::update::apply::{
    self, UpdatePlatform, backup_path_for, build_recovery_journal, create_staging_dir,
};
use cu_core::update::check::{
    DOWNLOADS_BASE_URL, FixtureFetcher, FixtureSource, RELEASES_LATEST_URL, ReleaseFetcher,
    ReleaseInfo, ReleaseSource, check_for_update, download_verified_asset, url_file_name,
    version_is_newer,
};
use cu_core::update::env::{UPDATE_STATE_DIR_ENV, UpdateEnv, update_env};
use cu_core::update::fence::{
    ACTIVITY_LEASE_FILE, INHERITED_MAINTENANCE_ENV, LEASE_DIR, LeaseError, LeasePlatform,
    RecordingActivityLease,
};
use cu_core::update::state::{self, AutoUpgradeStatus, FileIdentity};
use cu_macos::launchd::{LaunchAgent, LaunchAgentError, LaunchAgentState};
use serde_json::{Value, json};

/// The production minisign trust root embedded in the app.
pub const EMBEDDED_PUBLIC_KEY: &[u8] = include_bytes!("../../../packaging/minisign.pub");

/// The explicit User-Agent prefix.
pub const USER_AGENT_PREFIX: &str = "anton-cu/";

/// The bundle identifier of the installed app.
pub const UPDATE_BUNDLE_ID: &str = "io.github.mbuckaway.anton-cu";

/// Return the deterministic `User-Agent` value for `current_version`.
#[must_use]
pub fn user_agent(current_version: &str) -> String {
    format!("{USER_AGENT_PREFIX}{current_version}")
}

/// Return the only headers sent on a release request.
///
/// No user, machine or usage data is added.
#[must_use]
pub fn request_headers(current_version: &str) -> Vec<(&'static str, String)> {
    vec![("User-Agent", user_agent(current_version))]
}

fn build_request(url: &str, current_version: &str) -> ureq::Request {
    let mut request = ureq::get(url);
    for (name, value) in request_headers(current_version) {
        request = request.set(name, &value);
    }
    request
}

/// Parse the GitHub `releases/latest` body and compare its tag with `current`.
///
/// # Errors
///
/// Return [`UpdateError::DownloadFailed`] for malformed JSON, a missing
/// `tag_name` or malformed versions.
pub fn parse_latest_version(body: &str, current: &str) -> Result<Option<String>, UpdateError> {
    let value: Value = serde_json::from_str(body).map_err(|_| UpdateError::DownloadFailed)?;
    let tag = value
        .get("tag_name")
        .and_then(Value::as_str)
        .ok_or(UpdateError::DownloadFailed)?;
    let version = match tag.strip_prefix('v') {
        Some(rest) => rest,
        None => tag,
    };
    if version_is_newer(version, current)? {
        Ok(Some(version.to_owned()))
    } else {
        Ok(None)
    }
}

/// The GitHub Releases client: the only network implementation (RD-7/RD-9).
#[derive(Debug, Clone)]
pub struct GitHubReleases {
    current_version: String,
}

impl GitHubReleases {
    /// Build the client for a runtime version.
    #[must_use]
    pub fn new(current_version: impl Into<String>) -> Self {
        Self {
            current_version: current_version.into(),
        }
    }

    fn get(&self, url: &str) -> Result<Vec<u8>, UpdateError> {
        let request = build_request(url, &self.current_version);
        let response = request.call().map_err(|_| UpdateError::DownloadFailed)?;
        let mut reader = response.into_reader();
        let mut bytes = Vec::new();
        reader
            .read_to_end(&mut bytes)
            .map_err(|_| UpdateError::DownloadFailed)?;
        Ok(bytes)
    }
}

impl ReleaseSource for GitHubReleases {
    fn latest_version(&self, current: &str) -> Result<Option<String>, UpdateError> {
        let bytes = self.get(RELEASES_LATEST_URL)?;
        let body = std::str::from_utf8(&bytes).map_err(|_| UpdateError::DownloadFailed)?;
        parse_latest_version(body, current)
    }
}

impl ReleaseFetcher for GitHubReleases {
    fn fetch(&self, url: &str) -> Result<Vec<u8>, UpdateError> {
        let allowed = url
            .strip_prefix(DOWNLOADS_BASE_URL)
            .is_some_and(|rest| rest.starts_with('/'));
        if !allowed {
            return Err(UpdateError::DownloadFailed);
        }
        self.get(url)
    }
}

/// The result of the user-initiated `update.check`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckOutcome {
    /// A newer release is available and verified.
    Available(ReleaseInfo),
    /// The current version is up to date.
    UpToDate,
}

/// The validated arguments of `update.prepare`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrepareRequest {
    /// The release version.
    pub version: String,
    /// The deterministic DMG asset URL.
    pub asset_url: String,
    /// The expected SHA-256 digest.
    pub sha256: String,
    /// The deterministic `SHA256SUMS.minisig` URL.
    pub signature_url: String,
}

/// The update seam consumed by the admin handlers.
pub trait UpdateService {
    /// Run the user-initiated release check.
    ///
    /// # Errors
    ///
    /// Return a typed fetch, signature or checksum error.
    fn check(&self) -> Result<CheckOutcome, UpdateError>;

    /// Re-verify the trust chain, stage the app and write the recovery journal.
    ///
    /// # Errors
    ///
    /// Return a typed verification, staging or state error.
    fn prepare(&self, request: &PrepareRequest) -> Result<(), UpdateError>;
}

struct ZeroClock;

impl Clock for ZeroClock {
    fn now(&self) -> Duration {
        Duration::ZERO
    }
}

/// The production update service composed for the admin ops.
pub struct UpdateManager {
    current_version: String,
    env: UpdateEnv,
    state_dir: Option<PathBuf>,
    staging_root: PathBuf,
    source: Box<dyn ReleaseSource + Send + Sync>,
    fetcher: Box<dyn ReleaseFetcher + Send + Sync>,
    clock: Arc<dyn Clock + Send + Sync>,
    platform: Box<dyn UpdatePlatform + Send + Sync>,
    public_key: Vec<u8>,
}

impl UpdateManager {
    /// Build a manager from explicit seams.
    #[must_use]
    pub fn new(
        current_version: &str,
        state_root: Option<PathBuf>,
        env: &UpdateEnv,
        staging_root: PathBuf,
        clock: Arc<dyn Clock + Send + Sync>,
        platform: Box<dyn UpdatePlatform + Send + Sync>,
        public_key: Vec<u8>,
    ) -> Self {
        let current_version = current_version.to_owned();
        let (source, fetcher): (
            Box<dyn ReleaseSource + Send + Sync>,
            Box<dyn ReleaseFetcher + Send + Sync>,
        ) = match &env.manifest {
            Some(root) => (
                Box::new(FixtureSource::new(root)),
                Box::new(FixtureFetcher::new(root)),
            ),
            None => (
                Box::new(GitHubReleases::new(current_version.clone())),
                Box::new(GitHubReleases::new(current_version.clone())),
            ),
        };
        let state_dir = env.state_dir.clone().or(state_root);
        Self {
            current_version,
            env: env.clone(),
            state_dir,
            staging_root,
            source,
            fetcher,
            clock,
            platform,
            public_key,
        }
    }

    /// Build the production service: GitHub Releases or the fixture override,
    /// the embedded public key and the macOS platform.
    #[must_use]
    pub fn production(
        current_version: &str,
        state_root: Option<PathBuf>,
        lookup: impl Fn(&str) -> Option<String>,
        staging_root: PathBuf,
        clock: Option<Arc<dyn Clock + Send + Sync>>,
    ) -> Self {
        let env = update_env(lookup);
        let clock = clock.unwrap_or_else(|| Arc::new(ZeroClock));
        Self::new(
            current_version,
            state_root,
            &env,
            staging_root,
            clock,
            Box::new(MacUpdatePlatform::new()),
            EMBEDDED_PUBLIC_KEY.to_vec(),
        )
    }

    fn stage_into(
        &self,
        staging_dir: &Path,
        state_dir: &Path,
        request: &PrepareRequest,
        asset: &[u8],
    ) -> Result<(), UpdateError> {
        let name = url_file_name(&request.asset_url).map_err(|_| UpdateError::StagingFailed)?;
        let dmg_path = staging_dir.join(name);
        state::write_private_file(&dmg_path, asset).map_err(|_| UpdateError::StagingFailed)?;
        let staged_app = self
            .platform
            .extract_app_from_dmg(&dmg_path, staging_dir, &request.version)
            .map_err(|_| UpdateError::StagingFailed)?;
        let destination = self
            .platform
            .current_app_bundle()
            .map_err(|_| UpdateError::StagingFailed)?;
        let backup = backup_path_for(&destination).map_err(|_| UpdateError::StagingFailed)?;
        let owner_pid = i32::try_from(std::process::id()).unwrap_or(i32::MAX);
        let journal = build_recovery_journal(
            self.platform.as_ref(),
            &destination,
            &backup,
            &staged_app,
            owner_pid,
            self.clock.now().as_secs_f64(),
        )
        .map_err(|_| UpdateError::StagingFailed)?;
        state::write_recovery_journal(state_dir, &journal)
    }
}

impl UpdateService for UpdateManager {
    fn check(&self) -> Result<CheckOutcome, UpdateError> {
        if self.env.no_check {
            return Ok(CheckOutcome::UpToDate);
        }
        let outcome = match check_for_update(
            self.source.as_ref(),
            self.fetcher.as_ref(),
            &self.current_version,
            &self.public_key,
        )? {
            Some(info) => CheckOutcome::Available(info),
            None => CheckOutcome::UpToDate,
        };
        if let Some(dir) = self.state_dir.as_deref() {
            let latest = match &outcome {
                CheckOutcome::Available(info) => info.version.clone(),
                CheckOutcome::UpToDate => self.current_version.clone(),
            };
            let source_id = if self.env.manifest.is_some() {
                "fixture"
            } else {
                "github-releases"
            };
            let state = cu_core::update::state::UpdateState::new(
                latest,
                self.clock.now().as_secs_f64(),
                Some(source_id.to_owned()),
            );
            cu_core::update::state::write_update_state(dir, &state)?;
        }
        Ok(outcome)
    }

    fn prepare(&self, request: &PrepareRequest) -> Result<(), UpdateError> {
        let asset = download_verified_asset(
            self.fetcher.as_ref(),
            &request.signature_url,
            &request.asset_url,
            &request.sha256,
            &self.public_key,
        )?;
        let state_dir = self
            .state_dir
            .as_deref()
            .ok_or(UpdateError::StagingFailed)?;
        let staging_dir = create_staging_dir(&self.staging_root)?;
        let result = self.stage_into(&staging_dir, state_dir, request, &asset);
        if result.is_err() {
            let _ = fs::remove_dir_all(&staging_dir);
        }
        result
    }
}

/// The successful outcome of the short-lived update helper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateOutcome {
    /// The version that the helper applied and verified.
    pub version: String,
}

/// Resolve the update state directory for the helper.
///
/// A non-empty `ANTON_CU_UPDATE_STATE_DIR` wins. Otherwise return the install
/// state root from `InstallPaths::resolve`, which also honors
/// `ANTON_CU_DATA_DIR`.
#[must_use]
pub fn update_state_dir(lookup: &impl Fn(&str) -> Option<String>, home: &Path) -> PathBuf {
    match lookup(UPDATE_STATE_DIR_ENV).filter(|value| !value.is_empty()) {
        Some(value) => PathBuf::from(value),
        None => InstallPaths::resolve(|key| lookup(key), home)
            .state_root()
            .to_path_buf(),
    }
}

/// Return the one-line JSON result of the update helper.
#[must_use]
pub fn update_result_json(result: &Result<UpdateOutcome, UpdateError>) -> String {
    match result {
        Ok(_) => "{\"ok\":true}".to_owned(),
        Err(error) => format!("{{\"ok\":false,\"error_code\":\"{}\"}}", error.error_code()),
    }
}

/// Write the one-line JSON result and a trailing newline to `out`.
///
/// # Errors
///
/// Return the writer error.
pub fn write_update_result(
    out: &mut impl Write,
    result: &Result<UpdateOutcome, UpdateError>,
) -> io::Result<()> {
    writeln!(out, "{}", update_result_json(result))
}

/// Validate an inherited maintenance lease descriptor against `state_dir`.
///
/// # Errors
///
/// Return [`UpdateError::ApplyFailed`] when `fd` is negative, the lease file
/// is absent, its device, inode or owner uid does not match, or the file
/// cannot be inspected.
pub fn validate_inherited_maintenance(
    fd: i32,
    state_dir: &Path,
    expected_uid: u32,
) -> Result<(), UpdateError> {
    validate_inherited_maintenance_lease(fd, state_dir, expected_uid).map_err(lease_error_to_update)
}

fn validate_inherited_maintenance_lease(
    fd: i32,
    state_dir: &Path,
    expected_uid: u32,
) -> Result<(), LeaseError> {
    if fd < 0 {
        return Err(LeaseError::InvalidDescriptor);
    }
    let lease_path = state_dir.join(LEASE_DIR).join(ACTIVITY_LEASE_FILE);
    let matches = cu_macos::lease::fd_matches_path_with_owner(fd, &lease_path, expected_uid)
        .map_err(|_| LeaseError::Io)?;
    if matches {
        Ok(())
    } else {
        Err(LeaseError::InvalidDescriptor)
    }
}

fn lease_error_to_update(error: LeaseError) -> UpdateError {
    match error {
        LeaseError::BlockedByRecording | LeaseError::RecordingActive => {
            UpdateError::BlockedRecording
        }
        LeaseError::BlockedByOperation | LeaseError::MaintenanceActive => {
            UpdateError::BlockedOperation
        }
        LeaseError::InvalidDescriptor | LeaseError::Io => UpdateError::ApplyFailed,
    }
}

fn parse_inherited_maintenance_fd(raw: &str) -> Result<i32, UpdateError> {
    let value = raw
        .trim()
        .parse::<u32>()
        .map_err(|_| UpdateError::ApplyFailed)?;
    i32::try_from(value).map_err(|_| UpdateError::ApplyFailed)
}

/// Apply the prepared update in `state_dir` with `platform`.
///
/// The helper reads the recovery journal, refuses an unreadable stored update
/// schema before any platform call, acquires the maintenance lease, then runs
/// the apply state machine once. A valid inherited maintenance descriptor
/// holds the lease without a second acquisition. On success it records a
/// succeeded status; on apply failure it records the typed error code. A
/// missing journal returns [`UpdateError::NotPrepared`] without a state write.
///
/// # Errors
///
/// Return [`UpdateError::NotPrepared`] when no journal exists,
/// [`UpdateError::SchemaUnreadable`] when the journal or stored update state
/// cannot be decoded, [`UpdateError::BlockedRecording`] when a live recording
/// lease blocks the update, [`UpdateError::BlockedOperation`] when another
/// maintenance lease is active, [`UpdateError::ApplyFailed`] when the
/// candidate version, the inherited descriptor or the apply state machine
/// fails, and any status-write error.
pub fn run_update_with_platform(
    platform: &dyn UpdatePlatform,
    state_dir: &Path,
) -> Result<UpdateOutcome, UpdateError> {
    run_update_guarded(platform, state_dir, &MacLeasePlatform::new(), None)
}

fn run_update_guarded(
    platform: &dyn UpdatePlatform,
    state_dir: &Path,
    lease_platform: &dyn LeasePlatform,
    inherited_env: Option<String>,
) -> Result<UpdateOutcome, UpdateError> {
    let Some(journal) = state::read_recovery_journal(state_dir)? else {
        return Err(UpdateError::NotPrepared);
    };
    let _stored_state = state::read_update_state(state_dir)?;
    let _lease = match inherited_env {
        Some(raw) => {
            let fd = parse_inherited_maintenance_fd(&raw)?;
            validate_inherited_maintenance(fd, state_dir, lease_platform.current_uid())?;
            None
        }
        None => {
            RecordingActivityLease::require_maintenance(state_dir, lease_platform)
                .map_err(lease_error_to_update)?;
            let lease = RecordingActivityLease::acquire_maintenance(state_dir, lease_platform)
                .map_err(lease_error_to_update)?;
            Some(lease)
        }
    };
    let candidate = PathBuf::from(&journal.candidate.open_runtime_directory);
    let version = match bundle_version(&candidate) {
        Ok(version) => version,
        Err(error) => {
            state::write_auto_upgrade_status(
                state_dir,
                &AutoUpgradeStatus::failed(error.error_code()),
            )?;
            return Err(error);
        }
    };
    match apply::apply_prepared_update(platform, state_dir, &version) {
        Ok(()) => {
            state::write_auto_upgrade_status(state_dir, &AutoUpgradeStatus::succeeded(&version))?;
            Ok(UpdateOutcome { version })
        }
        Err(error) => {
            state::write_auto_upgrade_status(
                state_dir,
                &AutoUpgradeStatus::failed(error.error_code()),
            )?;
            Err(error)
        }
    }
}

/// Run the update helper for `home` with the macOS platform.
///
/// # Errors
///
/// Return the typed update failure from [`run_update_with_platform`].
pub fn run_update(home: &str) -> Result<UpdateOutcome, UpdateError> {
    run_update_with(
        &MacUpdatePlatform::new(),
        &cu_core::config::env_value,
        Path::new(home),
    )
}

fn run_update_with(
    platform: &dyn UpdatePlatform,
    lookup: &impl Fn(&str) -> Option<String>,
    home: &Path,
) -> Result<UpdateOutcome, UpdateError> {
    let state_dir = update_state_dir(lookup, home);
    let inherited_env = lookup(INHERITED_MAINTENANCE_ENV);
    run_update_guarded(
        platform,
        &state_dir,
        &MacLeasePlatform::new(),
        inherited_env,
    )
}

fn bundle_version(app: &Path) -> Result<String, UpdateError> {
    let info_plist = app.join("Contents").join("Info.plist");
    let bytes = fs::read(&info_plist).map_err(|_| UpdateError::ApplyFailed)?;
    let text = std::str::from_utf8(&bytes).map_err(|_| UpdateError::ApplyFailed)?;
    plist_string_value(text, "CFBundleShortVersionString").ok_or(UpdateError::ApplyFailed)
}

fn plist_string_value(text: &str, key: &str) -> Option<String> {
    let key_marker = format!("<key>{key}</key>");
    let after_key = text.split_once(&key_marker)?.1;
    let after_open = after_key.split_once("<string>")?.1;
    let (value, _) = after_open.split_once("</string>")?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

/// Return the enclosing `.app` bundle of an executable path.
#[must_use]
pub fn app_bundle_from_exe(exe: &Path) -> Option<PathBuf> {
    exe.ancestors()
        .find(|ancestor| ancestor.extension().and_then(|ext| ext.to_str()) == Some("app"))
        .map(Path::to_path_buf)
}

/// Return the `AntonCU.app` directory inside a mounted DMG volume.
///
/// # Errors
///
/// Return [`UpdateError::StagingFailed`] when the app is absent.
pub fn find_app_in_mount(mount: &Path) -> Result<PathBuf, UpdateError> {
    let candidate = mount.join("AntonCU.app");
    if candidate.is_dir() {
        Ok(candidate)
    } else {
        Err(UpdateError::StagingFailed)
    }
}

/// The production activity-lease platform (RT129).
///
/// `process_alive` runs `/bin/ps -p <pid> -o pid=` as a bounded child, then
/// compares the process start time from `proc_pidinfo(PROC_PIDTBSDINFO)` with
/// the lease's `startedAt`; a pid that now names a process started later is a
/// reused pid and is reported stale, and a missing kernel record falls back to
/// pid liveness alone. `process_started_at` returns the kernel start time the
/// lease records, `try_lock_exclusive` takes a non-blocking exclusive `flock`
/// through the macOS lease seam, and `current_uid` reads the process uid
/// through the same seam.
#[derive(Debug, Clone, Copy, Default)]
pub struct MacLeasePlatform;

impl MacLeasePlatform {
    /// Build the production lease platform.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

fn pid_is_running(pid: u32) -> bool {
    let pid_text = pid.to_string();
    let Ok(output) = Command::new("/bin/ps")
        .args(["-p", pid_text.as_str(), "-o", "pid="])
        .output()
    else {
        return false;
    };
    output.status.success() && String::from_utf8_lossy(&output.stdout).trim() == pid_text
}

/// Return whether the process is alive from its pid check and start time.
///
/// A live pid is stale when its process started after the recorded
/// `started_at`; when the start time is unavailable the pid check alone
/// decides.
fn lease_process_alive(alive: bool, start_time: Option<f64>, started_at: f64) -> bool {
    if !alive {
        return false;
    }
    start_time.is_none_or(|actual| actual <= started_at)
}

impl LeasePlatform for MacLeasePlatform {
    fn process_alive(&self, pid: u32, started_at: f64) -> bool {
        let alive = pid_is_running(pid);
        let start_time = if alive {
            cu_macos::lease::process_start_time(pid)
        } else {
            None
        };
        lease_process_alive(alive, start_time, started_at)
    }

    fn process_started_at(&self, pid: u32) -> Option<f64> {
        cu_macos::lease::process_start_time(pid)
    }

    fn current_pid(&self) -> u32 {
        std::process::id()
    }

    fn current_uid(&self) -> u32 {
        cu_macos::lease::current_uid()
    }

    fn try_lock_exclusive(&self, file: &fs::File) -> io::Result<bool> {
        cu_macos::lease::try_lock_exclusive(file)
    }
}

/// The macOS update platform implementation.
///
/// `extract_app_from_dmg` mounts the DMG read-only with `hdiutil`, copies the
/// app with `ditto`, verifies it with `codesign` and `PlistBuddy`, and detaches
/// the volume on every path. The apply methods belong to the short-lived
/// update helper: they stop the launch agent, copy bundles with `ditto`,
/// start the agent through its `SMAppService` registration or a `launchctl
/// kickstart`, and wait with bounded polls for the service socket and a
/// healthy version.
pub struct MacUpdatePlatform {
    destination: Option<PathBuf>,
    state_dir: Option<PathBuf>,
    runner: Box<dyn CommandRunner>,
    launch_agent: Box<dyn LaunchAgentRunner>,
    sleeper: Box<dyn Fn(Duration) + Send + Sync>,
}

impl fmt::Debug for MacUpdatePlatform {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MacUpdatePlatform")
            .field("destination", &self.destination)
            .field("state_dir", &self.state_dir)
            .finish_non_exhaustive()
    }
}

impl Default for MacUpdatePlatform {
    fn default() -> Self {
        Self::new()
    }
}

impl MacUpdatePlatform {
    /// Build the macOS platform implementation.
    #[must_use]
    pub fn new() -> Self {
        Self {
            destination: None,
            state_dir: None,
            runner: Box::new(SystemCommandRunner),
            launch_agent: Box::new(SystemLaunchAgentRunner),
            sleeper: Box::new(std::thread::sleep),
        }
    }

    #[cfg(test)]
    fn with_seams(
        destination: PathBuf,
        state_dir: PathBuf,
        runner: Box<dyn CommandRunner>,
        sleeper: Box<dyn Fn(Duration) + Send + Sync>,
    ) -> Self {
        Self {
            destination: Some(destination),
            state_dir: Some(state_dir),
            runner,
            launch_agent: Box::new(MockLaunchAgentRunner::new()),
            sleeper,
        }
    }

    #[cfg(test)]
    fn with_launch_agent(mut self, launch_agent: Box<dyn LaunchAgentRunner>) -> Self {
        self.launch_agent = launch_agent;
        self
    }

    fn destination(&self) -> Result<PathBuf, UpdateError> {
        match &self.destination {
            Some(path) => Ok(path.clone()),
            None => self.current_app_bundle(),
        }
    }

    fn state_dir(&self) -> Result<PathBuf, UpdateError> {
        match &self.state_dir {
            Some(path) => Ok(path.clone()),
            None => {
                let home = cu_core::config::env_value("HOME").ok_or(UpdateError::ApplyFailed)?;
                Ok(update_state_dir(
                    &cu_core::config::env_value,
                    Path::new(&home),
                ))
            }
        }
    }

    fn uid(&self) -> Result<String, UpdateError> {
        let output = self.runner.run(&CommandRequest {
            program: PathBuf::from(ID_PATH),
            args: vec!["-u".to_owned()],
        })?;
        if !output.success {
            return Err(UpdateError::ApplyFailed);
        }
        let uid = output.stdout.trim().to_owned();
        if uid.is_empty() {
            return Err(UpdateError::ApplyFailed);
        }
        Ok(uid)
    }

    fn launchctl_print(&self, target: &str) -> Result<bool, UpdateError> {
        let output = self.runner.run(&CommandRequest {
            program: PathBuf::from(LAUNCHCTL_PATH),
            args: vec!["print".to_owned(), target.to_owned()],
        })?;
        Ok(output.success)
    }

    fn wait_for_unload(&self, target: &str) -> Result<(), UpdateError> {
        for _ in 0..STOP_WAIT_ATTEMPTS {
            if !self.launchctl_print(target)? {
                return Ok(());
            }
            (self.sleeper)(WAIT_INTERVAL);
        }
        Err(UpdateError::ApplyFailed)
    }

    /// Kickstart `target`. Return `Ok(false)` when launchd reports the job is not loaded.
    fn kickstart(&self, target: &str) -> Result<bool, UpdateError> {
        let output = self.runner.run(&CommandRequest {
            program: PathBuf::from(LAUNCHCTL_PATH),
            args: vec!["kickstart".to_owned(), "-k".to_owned(), target.to_owned()],
        })?;
        if output.success {
            return Ok(true);
        }
        if launchctl_service_not_found(&output) {
            return Ok(false);
        }
        Err(UpdateError::ApplyFailed)
    }

    fn ensure_agent_started(&self) -> Result<(), UpdateError> {
        match self
            .launch_agent
            .status()
            .map_err(|_| UpdateError::ApplyFailed)?
        {
            LaunchAgentState::NotRegistered => self
                .launch_agent
                .register()
                .map_err(|_| UpdateError::ApplyFailed),
            LaunchAgentState::Registered => self.restart_registered_agent(),
        }
    }

    fn restart_registered_agent(&self) -> Result<(), UpdateError> {
        let uid = self.uid()?;
        let target = launchctl_target(&uid, cu_macos::launchd::LAUNCH_AGENT_LABEL);
        if self.kickstart(&target)? {
            return Ok(());
        }
        self.launch_agent
            .register()
            .map_err(|_| UpdateError::ApplyFailed)
    }

    fn wait_for_socket(&self, socket: &Path) -> Result<(), UpdateError> {
        for _ in 0..WAIT_ATTEMPTS {
            if socket.exists() {
                return Ok(());
            }
            (self.sleeper)(WAIT_INTERVAL);
        }
        Err(UpdateError::ApplyFailed)
    }

    fn version_matches(&self, binary: &Path, expected_version: &str) -> Result<bool, UpdateError> {
        let output = self.runner.run(&CommandRequest {
            program: binary.to_path_buf(),
            args: vec!["--version".to_owned()],
        })?;
        Ok(output.success && output.stdout.trim() == expected_version)
    }

    fn ditto(&self, source: &Path, destination: &Path) -> Result<(), UpdateError> {
        let output = self.runner.run(&CommandRequest {
            program: PathBuf::from(DITTO_PATH),
            args: vec![
                source.to_string_lossy().into_owned(),
                destination.to_string_lossy().into_owned(),
            ],
        })?;
        if output.success {
            Ok(())
        } else {
            Err(UpdateError::ApplyFailed)
        }
    }
}

const LAUNCHCTL_PATH: &str = "/bin/launchctl";
const ID_PATH: &str = "/usr/bin/id";
const DITTO_PATH: &str = "/usr/bin/ditto";
const LAUNCH_AGENT_PLIST_FILE: &str = "io.github.mbuckaway.anton-cu.service.plist";
const LAUNCHCTL_NOT_FOUND_CODE: i32 = 113;
const LAUNCHCTL_NOT_FOUND_TEXT: &str = "Could not find specified service";
/// The launchd text for a missing job on `launchctl kickstart`.
const LAUNCHCTL_SERVICE_NOT_FOUND_TEXT: &str = "Could not find service";
/// The launchd error code that macOS 27 prints for a missing service.
const LAUNCHCTL_NO_SUCH_PROCESS_CODE: i32 = 3;
/// The macOS 27 text for a missing service on `launchctl bootout`.
const LAUNCHCTL_NO_SUCH_PROCESS_TEXT: &str = "No such process";
const STOP_WAIT_ATTEMPTS: usize = 25;
const WAIT_ATTEMPTS: usize = 150;
const WAIT_INTERVAL: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, PartialEq, Eq)]
struct CommandRequest {
    program: PathBuf,
    args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CommandOutput {
    success: bool,
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

#[cfg_attr(test, mockall::automock)]
trait CommandRunner: Send + Sync {
    fn run(&self, request: &CommandRequest) -> Result<CommandOutput, UpdateError>;
}

struct SystemCommandRunner;

impl CommandRunner for SystemCommandRunner {
    fn run(&self, request: &CommandRequest) -> Result<CommandOutput, UpdateError> {
        let output = Command::new(&request.program)
            .args(&request.args)
            .output()
            .map_err(|_| UpdateError::ApplyFailed)?;
        Ok(CommandOutput {
            success: output.status.success(),
            code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}

#[cfg_attr(test, mockall::automock)]
trait LaunchAgentRunner: Send + Sync {
    fn status(&self) -> Result<LaunchAgentState, LaunchAgentError>;
    fn register(&self) -> Result<(), LaunchAgentError>;
}

struct SystemLaunchAgentRunner;

impl LaunchAgentRunner for SystemLaunchAgentRunner {
    fn status(&self) -> Result<LaunchAgentState, LaunchAgentError> {
        LaunchAgent::system().status()
    }

    fn register(&self) -> Result<(), LaunchAgentError> {
        LaunchAgent::system().register()
    }
}

fn launchctl_target(uid: &str, label: &str) -> String {
    format!("gui/{uid}/{label}")
}

fn launchctl_service_not_found(output: &CommandOutput) -> bool {
    output.code == Some(LAUNCHCTL_NOT_FOUND_CODE)
        || output.code == Some(LAUNCHCTL_NO_SUCH_PROCESS_CODE)
        || output.stderr.contains(LAUNCHCTL_NOT_FOUND_TEXT)
        || output.stderr.contains(LAUNCHCTL_SERVICE_NOT_FOUND_TEXT)
        || output.stderr.contains(LAUNCHCTL_NO_SUCH_PROCESS_TEXT)
}

fn remove_path(path: &Path) -> Result<(), UpdateError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => {
            fs::remove_dir_all(path).map_err(|_| UpdateError::ApplyFailed)
        }
        Ok(_) => fs::remove_file(path).map_err(|_| UpdateError::ApplyFailed),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(UpdateError::ApplyFailed),
    }
}

fn ensure_parent(path: &Path) -> Result<(), UpdateError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|_| UpdateError::ApplyFailed)?;
    }
    Ok(())
}

fn checked_output(command: &mut Command) -> Result<String, UpdateError> {
    let output = command.output().map_err(|_| UpdateError::StagingFailed)?;
    if !output.status.success() {
        return Err(UpdateError::StagingFailed);
    }
    String::from_utf8(output.stdout).map_err(|_| UpdateError::StagingFailed)
}

fn detach(mountpoint: &Path) -> Result<(), UpdateError> {
    let mut detach = Command::new("/usr/bin/hdiutil");
    detach.arg("detach").arg(mountpoint);
    checked_output(&mut detach).map(|_| ())
}

fn plist_buddy(info_plist: &Path, key: &str) -> Result<String, UpdateError> {
    let mut command = Command::new("/usr/libexec/PlistBuddy");
    command
        .arg("-c")
        .arg(format!("Print :{key}"))
        .arg(info_plist);
    checked_output(&mut command)
}

fn extract_mounted(
    staging_dir: &Path,
    mountpoint: &Path,
    expected_version: &str,
) -> Result<PathBuf, UpdateError> {
    let source = find_app_in_mount(mountpoint)?;
    let destination = staging_dir.join("AntonCU.app");
    if destination.exists() {
        fs::remove_dir_all(&destination).map_err(|_| UpdateError::StagingFailed)?;
    }
    let mut ditto = Command::new("/usr/bin/ditto");
    ditto.arg(&source).arg(&destination);
    checked_output(&mut ditto)?;
    let mut codesign = Command::new("/usr/bin/codesign");
    codesign
        .args(["--verify", "--deep", "--strict"])
        .arg(&destination);
    checked_output(&mut codesign)?;
    let info_plist = destination.join("Contents/Info.plist");
    let bundle_id = plist_buddy(&info_plist, "CFBundleIdentifier")?;
    if bundle_id.trim() != UPDATE_BUNDLE_ID {
        return Err(UpdateError::StagingFailed);
    }
    let version = plist_buddy(&info_plist, "CFBundleShortVersionString")?;
    if version.trim() != expected_version {
        return Err(UpdateError::StagingFailed);
    }
    Ok(destination)
}

impl UpdatePlatform for MacUpdatePlatform {
    fn current_app_bundle(&self) -> Result<PathBuf, UpdateError> {
        let exe = std::env::current_exe().map_err(|_| UpdateError::ApplyFailed)?;
        app_bundle_from_exe(&exe).ok_or(UpdateError::ApplyFailed)
    }

    fn extract_app_from_dmg(
        &self,
        dmg_path: &Path,
        staging_dir: &Path,
        expected_version: &str,
    ) -> Result<PathBuf, UpdateError> {
        let mountpoint = staging_dir.join("mnt");
        fs::create_dir_all(&mountpoint).map_err(|_| UpdateError::StagingFailed)?;
        let mut attach = Command::new("/usr/bin/hdiutil");
        attach
            .args(["attach", "-nobrowse", "-readonly", "-mountpoint"])
            .arg(&mountpoint)
            .arg(dmg_path);
        let result = match checked_output(&mut attach) {
            Ok(_) => extract_mounted(staging_dir, &mountpoint, expected_version),
            Err(error) => Err(error),
        };
        let _ = detach(&mountpoint);
        result
    }

    fn file_identity(&self, path: &Path) -> Result<FileIdentity, UpdateError> {
        let metadata = fs::metadata(path).map_err(|_| UpdateError::StagingFailed)?;
        let birth_seconds = metadata
            .created()
            .ok()
            .and_then(|created| created.duration_since(UNIX_EPOCH).ok())
            .map_or(Value::Null, |duration| json!(duration.as_secs_f64()));
        Ok(FileIdentity {
            device: json!(metadata.dev()),
            inode: json!(metadata.ino()),
            birth_seconds,
            open_runtime_directory: path.to_string_lossy().into_owned(),
        })
    }

    fn stop_agent(&self) -> Result<(), UpdateError> {
        let uid = self.uid()?;
        let target = launchctl_target(&uid, cu_macos::launchd::LAUNCH_AGENT_LABEL);
        let output = self.runner.run(&CommandRequest {
            program: PathBuf::from(LAUNCHCTL_PATH),
            args: vec!["bootout".to_owned(), target.clone()],
        })?;
        if !output.success {
            if launchctl_service_not_found(&output) {
                return Ok(());
            }
            return Err(UpdateError::ApplyFailed);
        }
        self.wait_for_unload(&target)
    }

    fn backup_bundle(&self, current: &Path, backup: &Path) -> Result<(), UpdateError> {
        remove_path(backup)?;
        ensure_parent(backup)?;
        self.ditto(current, backup)
    }

    fn swap_bundle(&self, staged: &Path, destination: &Path) -> Result<(), UpdateError> {
        remove_path(destination)?;
        ensure_parent(destination)?;
        self.ditto(staged, destination)
    }

    fn restore_backup(&self, backup: &Path, destination: &Path) -> Result<(), UpdateError> {
        remove_path(destination)?;
        ensure_parent(destination)?;
        self.ditto(backup, destination)
    }

    fn start_agent(&self) -> Result<(), UpdateError> {
        let destination = self.destination()?;
        let state_dir = self.state_dir()?;
        let plist = destination
            .join("Contents/Library/LaunchAgents")
            .join(LAUNCH_AGENT_PLIST_FILE);
        if !plist.is_file() {
            return Err(UpdateError::ApplyFailed);
        }
        self.ensure_agent_started()?;
        self.wait_for_socket(&InstallPaths::new(state_dir).runtime_socket())
    }

    fn verify_healthy(&self, expected_version: &str) -> Result<(), UpdateError> {
        let destination = self.destination()?;
        let state_dir = self.state_dir()?;
        let socket = InstallPaths::new(state_dir).runtime_socket();
        let uid = self.uid()?;
        let target = launchctl_target(&uid, cu_macos::launchd::LAUNCH_AGENT_LABEL);
        let binary = destination.join("Contents/MacOS/anton-cu");
        for _ in 0..WAIT_ATTEMPTS {
            if socket.exists()
                && self.version_matches(&binary, expected_version)?
                && self.launchctl_print(&target)?
            {
                return Ok(());
            }
            (self.sleeper)(WAIT_INTERVAL);
        }
        Err(UpdateError::ApplyFailed)
    }

    fn cleanup(&self, backup: &Path, journal_path: &Path) -> Result<(), UpdateError> {
        remove_path(backup)?;
        match fs::remove_file(journal_path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(UpdateError::ApplyFailed),
        }
    }
}

#[cfg(test)]
mod tests;

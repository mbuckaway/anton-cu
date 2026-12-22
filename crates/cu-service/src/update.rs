// SPDX-License-Identifier: LicenseRef-Proprietary

//! Update composition for the service (RE9 RT93).
//!
//! This is the only crate that carries the network client (`ureq`) and the
//! macOS platform implementation. The trust chain lives in `cu-core::update`:
//! the contract checks the minisign signature over `SHA256SUMS` with the
//! embedded public key before it reads or accepts a per-asset digest.

use std::fs;
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use cu_core::clock::Clock;
use cu_core::update::UpdateError;
use cu_core::update::apply::{
    UpdatePlatform, backup_path_for, build_recovery_journal, create_staging_dir,
};
use cu_core::update::check::{
    DOWNLOADS_BASE_URL, FixtureFetcher, FixtureSource, RELEASES_LATEST_URL, ReleaseFetcher,
    ReleaseInfo, ReleaseSource, check_for_update, download_verified_asset, url_file_name,
    version_is_newer,
};
use cu_core::update::env::{UpdateEnv, update_env};
use cu_core::update::state::{self, FileIdentity};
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

/// The macOS update platform implementation.
///
/// `extract_app_from_dmg` mounts the DMG read-only with `hdiutil`, copies the
/// app with `ditto`, verifies it with `codesign` and `PlistBuddy`, and detaches
/// the volume on every path. The apply methods belong to the short-lived
/// update helper and report unavailable in the admin service.
#[derive(Debug, Clone, Copy, Default)]
pub struct MacUpdatePlatform;

impl MacUpdatePlatform {
    /// Build the macOS platform implementation.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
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
        Err(UpdateError::ApplyFailed)
    }

    fn backup_bundle(&self, _current: &Path, _backup: &Path) -> Result<(), UpdateError> {
        Err(UpdateError::ApplyFailed)
    }

    fn swap_bundle(&self, _staged: &Path, _destination: &Path) -> Result<(), UpdateError> {
        Err(UpdateError::ApplyFailed)
    }

    fn restore_backup(&self, _backup: &Path, _destination: &Path) -> Result<(), UpdateError> {
        Err(UpdateError::ApplyFailed)
    }

    fn start_agent(&self) -> Result<(), UpdateError> {
        Err(UpdateError::ApplyFailed)
    }

    fn verify_healthy(&self, _expected_version: &str) -> Result<(), UpdateError> {
        Err(UpdateError::ApplyFailed)
    }

    fn cleanup(&self, _backup: &Path, _journal_path: &Path) -> Result<(), UpdateError> {
        Err(UpdateError::ApplyFailed)
    }
}

#[cfg(test)]
mod tests;

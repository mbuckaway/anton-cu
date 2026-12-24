// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the update composition, the GitHub Releases client helpers
//! and the macOS platform implementation (RT93).

use std::ffi::OsString;
use std::fs::{self, File};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use cu_core::clock::MockClock;
use cu_core::paths::DATA_DIR_ENV;
use cu_core::update::UpdateError;
use cu_core::update::apply::{STAGING_PREFIX, UpdatePlatform, backup_path_for};
use cu_core::update::check::{DOWNLOADS_BASE_URL, RELEASES_LATEST_URL, asset_url, signature_url};
use cu_core::update::env::{UPDATE_STATE_DIR_ENV, UpdateEnv};
use cu_core::update::fake::{FakeLeasePlatform, FakeUpdatePlatform, UpdateEvent};
use cu_core::update::fence::{
    ACTIVITY_LEASE_FILE, INHERITED_MAINTENANCE_ENV, LEASE_DIR, LeaseError, LeasePlatform,
    RecordingActivityLease,
};
use cu_core::update::state::{
    AUTO_UPGRADE_STATUS_FILE, AutoUpgradeStatus, FileIdentity, RecoveryPhase, UPDATE_RECOVERY_FILE,
    UPDATE_STATE_FILE, UpdateRecoveryJournal, UpdateState, ensure_state_dir,
    read_auto_upgrade_status, read_recovery_journal, write_recovery_journal, write_update_state,
};
use cu_macos::launchd::{LaunchAgentError, LaunchAgentState};
use mockall::Sequence;
use serde_json::json;

use super::{
    CheckOutcome, CommandOutput, CommandRequest, EMBEDDED_PUBLIC_KEY, GitHubReleases,
    MacLeasePlatform, MacUpdatePlatform, MockCommandRunner, MockLaunchAgentRunner, PrepareRequest,
    UpdateManager, UpdateOutcome, UpdateService, app_bundle_from_exe, bundle_version,
    ensure_parent, find_app_in_mount, lease_error_to_update, lease_process_alive,
    parse_latest_version, plist_string_value, remove_path, request_headers, run_update_guarded,
    run_update_with, run_update_with_platform, update_result_json, update_state_dir, user_agent,
    validate_inherited_maintenance, validate_inherited_maintenance_lease, write_update_result,
};

const FIXTURE_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/update");
const FIXTURE_KEY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/update/test-minisign.pub"
);
const FIXTURE_DMG: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/update/anton-cu-0.2.0-arm64.dmg"
);

fn fixture_root() -> PathBuf {
    PathBuf::from(FIXTURE_ROOT)
}

fn fixture_key() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    Ok(fs::read(FIXTURE_KEY)?)
}

fn fixture_env() -> UpdateEnv {
    UpdateEnv {
        manifest: Some(fixture_root()),
        state_dir: None,
        no_check: false,
    }
}

fn fixed_clock(seconds: u64) -> MockClock {
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(0..=3)
        .returning(move || Duration::from_secs(seconds));
    clock
}

fn current_app(root: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let destination = root.join("Applications/AntonCU.app");
    fs::create_dir_all(destination.join("Contents"))?;
    fs::write(destination.join("Contents/Info.plist"), b"old")?;
    Ok(destination)
}

fn fixture_request(manager: &UpdateManager) -> Result<PrepareRequest, Box<dyn std::error::Error>> {
    let CheckOutcome::Available(info) = manager.check()? else {
        return Err(std::io::Error::other("the fixture release is available").into());
    };
    Ok(PrepareRequest {
        version: info.version,
        asset_url: info.asset_url,
        sha256: info.sha256,
        signature_url: info.signature_url,
    })
}

fn manager(
    root: &Path,
    env: &UpdateEnv,
    platform: Box<dyn UpdatePlatform + Send + Sync>,
    clock: MockClock,
) -> Result<UpdateManager, Box<dyn std::error::Error>> {
    Ok(UpdateManager::new(
        "0.1.0",
        Some(root.join("state")),
        env,
        root.join("tmp"),
        Arc::new(clock),
        platform,
        fixture_key()?,
    ))
}

fn mode_of(path: &Path) -> Result<u32, Box<dyn std::error::Error>> {
    Ok(fs::metadata(path)?.permissions().mode() & 0o777)
}

fn entries(path: &Path) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    if !path.is_dir() {
        return Ok(Vec::new());
    }
    let mut names: Vec<PathBuf> = fs::read_dir(path)?
        .map(|entry| entry.map(|item| item.path()))
        .collect::<Result<Vec<_>, _>>()?;
    names.sort();
    Ok(names)
}

fn assert_prepared_stage(
    root: &Path,
    state_dir: &Path,
    staging_root: &Path,
    destination: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let journal = read_recovery_journal(state_dir)?
        .ok_or_else(|| std::io::Error::other("the recovery journal is missing"))?;
    assert_eq!(journal.owner_pid, std::process::id() as i32);
    assert_eq!(journal.owner_started_at, 1_700_000_000.0);
    assert_eq!(
        journal.backup,
        backup_path_for(destination)?.to_string_lossy()
    );
    assert_eq!(journal.destination, destination.to_string_lossy());
    assert_eq!(
        journal.previous_app.as_deref(),
        Some(destination.to_string_lossy().as_ref())
    );
    assert_eq!(journal.phase, RecoveryPhase::BeforeSwap);
    assert!(journal.original.is_some());
    assert!(
        journal
            .candidate
            .open_runtime_directory
            .contains(STAGING_PREFIX),
        "candidate path: {}",
        journal.candidate.open_runtime_directory
    );
    assert_eq!(mode_of(&state_dir.join(UPDATE_RECOVERY_FILE))?, 0o600);
    let staged = entries(staging_root)?;
    assert_eq!(staged.len(), 1);
    let staging_dir = staged
        .first()
        .ok_or_else(|| std::io::Error::other("no staging directory"))?;
    assert!(
        staging_dir
            .file_name()
            .map(|name| name.to_string_lossy().starts_with(STAGING_PREFIX))
            .unwrap_or(false)
    );
    assert_eq!(mode_of(staging_dir)?, 0o700);
    assert_eq!(
        fs::read(staging_dir.join("anton-cu-0.2.0-arm64.dmg"))?,
        fs::read(FIXTURE_DMG)?
    );
    assert_eq!(
        mode_of(&staging_dir.join("anton-cu-0.2.0-arm64.dmg"))?,
        0o600
    );
    assert_eq!(
        fs::read(staging_dir.join("AntonCU.app/Contents/Info.plist"))?,
        b"fixture"
    );
    assert_eq!(entries(&root.join("tmp"))?.len(), 1);
    Ok(())
}

fn tampered_fixture(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    fs::create_dir_all(root)?;
    for name in [
        "release.json",
        "SHA256SUMS",
        "SHA256SUMS.minisig",
        "anton-cu-0.2.0-arm64.dmg",
        "test-minisign.pub",
    ] {
        fs::copy(fixture_root().join(name), root.join(name))?;
    }
    fs::write(root.join("SHA256SUMS.minisig"), "tampered")?;
    Ok(())
}

#[test]
fn test_update_request_headers_only_user_agent() {
    assert_eq!(user_agent("0.1.0"), "anton-cu/0.1.0");
    assert_eq!(
        request_headers("0.1.0"),
        vec![("User-Agent", "anton-cu/0.1.0".to_owned())]
    );
    assert!(EMBEDDED_PUBLIC_KEY.starts_with(b"untrusted comment: minisign public key"));
}

#[test]
fn test_update_parse_latest_version_boundaries() {
    assert_eq!(
        parse_latest_version("{\"tag_name\":\"v0.2.0\"}", "0.1.0"),
        Ok(Some("0.2.0".to_owned()))
    );
    assert_eq!(
        parse_latest_version("{\"tag_name\":\"0.2.0\"}", "0.1.0"),
        Ok(Some("0.2.0".to_owned()))
    );
    assert_eq!(
        parse_latest_version("{\"tag_name\":\"v0.1.0\"}", "0.1.0"),
        Ok(None)
    );
    assert_eq!(
        parse_latest_version("{}", "0.1.0"),
        Err(UpdateError::DownloadFailed)
    );
    assert_eq!(
        parse_latest_version("not json", "0.1.0"),
        Err(UpdateError::DownloadFailed)
    );
    assert_eq!(
        parse_latest_version("{\"tag_name\":\"vbad\"}", "0.1.0"),
        Err(UpdateError::DownloadFailed)
    );
}

#[test]
fn test_update_github_releases_rejects_non_github_urls() {
    let client = GitHubReleases::new("0.1.0");
    assert_eq!(
        cu_core::update::check::ReleaseFetcher::fetch(&client, "https://evil.example/asset"),
        Err(UpdateError::DownloadFailed)
    );
    assert_eq!(
        cu_core::update::check::ReleaseFetcher::fetch(&client, "http://github.com/x"),
        Err(UpdateError::DownloadFailed)
    );
    assert!(DOWNLOADS_BASE_URL.starts_with("https://github.com/mbuckaway/anton-cu/"));
    assert_eq!(
        RELEASES_LATEST_URL,
        "https://api.github.com/repos/mbuckaway/anton-cu/releases/latest"
    );
}

#[test]
fn test_update_manager_no_check_returns_up_to_date_without_reading_fixture()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let env = UpdateEnv {
        manifest: Some(root.path().join("missing-fixture")),
        state_dir: None,
        no_check: true,
    };
    let platform = FakeUpdatePlatform::new(root.path().join("AntonCU.app"));
    let manager = manager(root.path(), &env, Box::new(platform), fixed_clock(1))?;
    assert_eq!(manager.check(), Ok(CheckOutcome::UpToDate));
    Ok(())
}

fn available_info(
    manager: &UpdateManager,
) -> Result<cu_core::update::check::ReleaseInfo, Box<dyn std::error::Error>> {
    match manager.check()? {
        CheckOutcome::Available(info) => Ok(info),
        CheckOutcome::UpToDate => Err(std::io::Error::other("expected available").into()),
    }
}

#[test]
fn test_update_manager_check_fixture_returns_available_release()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let env = fixture_env();
    let platform = FakeUpdatePlatform::new(root.path().join("AntonCU.app"));
    let manager = manager(root.path(), &env, Box::new(platform), fixed_clock(1))?;
    let info = available_info(&manager)?;
    assert_eq!(info.version, "0.2.0");
    assert_eq!(info.asset_url, asset_url("0.2.0"));
    assert_eq!(info.signature_url, signature_url("0.2.0"));
    Ok(())
}

#[test]
fn test_update_manager_prepare_stages_and_writes_journal() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    let destination = current_app(root.path())?;
    let staging_root = root.path().join("tmp");
    fs::create_dir_all(&staging_root)?;
    let env = fixture_env();
    let platform = FakeUpdatePlatform::new(destination.clone());
    let manager = manager(
        root.path(),
        &env,
        Box::new(platform),
        fixed_clock(1_700_000_000),
    )?;
    let request = fixture_request(&manager)?;
    let result = manager.prepare(&request);
    assert_eq!(result, Ok(()));
    assert_prepared_stage(
        root.path(),
        &root.path().join("state"),
        &staging_root,
        &destination,
    )
}

#[test]
fn test_update_manager_prepare_checksum_mismatch_writes_nothing()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let destination = current_app(root.path())?;
    let staging_root = root.path().join("tmp");
    fs::create_dir_all(&staging_root)?;
    let env = fixture_env();
    let platform = FakeUpdatePlatform::new(destination);
    let manager = manager(root.path(), &env, Box::new(platform), fixed_clock(1))?;
    let mut request = fixture_request(&manager)?;
    request.sha256 = "0".repeat(64);
    assert_eq!(
        manager.prepare(&request),
        Err(UpdateError::ChecksumMismatch)
    );
    assert_eq!(entries(&staging_root)?.len(), 0);
    let state_entries = entries(&root.path().join("state"))?;
    assert_eq!(state_entries.len(), 1);
    assert!(state_entries[0].ends_with("update-state.json"));
    Ok(())
}

#[test]
fn test_update_manager_prepare_signature_mismatch_writes_nothing()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let destination = current_app(root.path())?;
    let staging_root = root.path().join("tmp");
    fs::create_dir_all(&staging_root)?;
    let bad_fixture = tempfile::TempDir::new()?;
    tampered_fixture(bad_fixture.path())?;
    let env = UpdateEnv {
        manifest: Some(bad_fixture.path().to_path_buf()),
        state_dir: None,
        no_check: false,
    };
    let platform = FakeUpdatePlatform::new(destination);
    let manager = manager(root.path(), &env, Box::new(platform), fixed_clock(1))?;
    let request = PrepareRequest {
        version: "0.2.0".to_owned(),
        asset_url: asset_url("0.2.0"),
        sha256: "11936dd3bf9047b65c9d0409cf94767b0fd2ada149b065fe0e41bb2976f1558b".to_owned(),
        signature_url: signature_url("0.2.0"),
    };
    assert_eq!(
        manager.prepare(&request),
        Err(UpdateError::SignatureMismatch)
    );
    assert_eq!(entries(&staging_root)?.len(), 0);
    assert_eq!(entries(&root.path().join("state"))?.len(), 0);
    Ok(())
}

#[test]
fn test_update_manager_prepare_without_state_dir_returns_staging_failed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let destination = current_app(root.path())?;
    let staging_root = root.path().join("tmp");
    fs::create_dir_all(&staging_root)?;
    let env = fixture_env();
    let platform = FakeUpdatePlatform::new(destination);
    let manager = UpdateManager::new(
        "0.1.0",
        None,
        &env,
        staging_root.clone(),
        Arc::new(fixed_clock(1)),
        Box::new(platform),
        fixture_key()?,
    );
    let request = fixture_request(&manager)?;
    assert_eq!(manager.prepare(&request), Err(UpdateError::StagingFailed));
    assert_eq!(entries(&staging_root)?.len(), 0);
    Ok(())
}

#[test]
fn test_update_manager_prepare_extract_failure_cleans_staging()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let destination = current_app(root.path())?;
    let staging_root = root.path().join("tmp");
    fs::create_dir_all(&staging_root)?;
    let env = fixture_env();
    let platform = FakeUpdatePlatform::new(destination).with_extract_failure();
    let manager = manager(root.path(), &env, Box::new(platform), fixed_clock(1))?;
    let request = fixture_request(&manager)?;
    assert_eq!(manager.prepare(&request), Err(UpdateError::StagingFailed));
    assert_eq!(entries(&staging_root)?.len(), 0);
    let state_entries = entries(&root.path().join("state"))?;
    assert_eq!(state_entries.len(), 1);
    assert!(state_entries[0].ends_with("update-state.json"));
    Ok(())
}

#[test]
fn test_update_manager_prepare_staging_root_file_returns_staging_failed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let destination = current_app(root.path())?;
    let blocker = root.path().join("not-a-dir");
    fs::write(&blocker, b"file")?;
    let env = fixture_env();
    let platform = FakeUpdatePlatform::new(destination);
    let manager = UpdateManager::new(
        "0.1.0",
        Some(root.path().join("state")),
        &env,
        blocker,
        Arc::new(fixed_clock(1)),
        Box::new(platform),
        fixture_key()?,
    );
    let request = fixture_request(&manager)?;
    assert_eq!(manager.prepare(&request), Err(UpdateError::StagingFailed));
    Ok(())
}

#[test]
fn test_update_manager_production_uses_fixture_override_and_no_check()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let manifest = fixture_root();
    let lookup = move |key: &str| match key {
        "ANTON_CU_UPDATE_MANIFEST" => Some(manifest.to_string_lossy().into_owned()),
        "ANTON_CU_NO_UPDATE_CHECK" => Some("1".to_owned()),
        _ => None,
    };
    let manager = UpdateManager::production(
        "0.1.0",
        Some(root.path().join("state")),
        lookup,
        root.path().join("tmp"),
        None,
    );
    assert_eq!(manager.check(), Ok(CheckOutcome::UpToDate));
    Ok(())
}

#[test]
fn test_update_mac_platform_helpers() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        app_bundle_from_exe(Path::new(
            "/Applications/AntonCU.app/Contents/MacOS/anton-cu"
        )),
        Some(PathBuf::from("/Applications/AntonCU.app"))
    );
    assert_eq!(
        app_bundle_from_exe(Path::new("/usr/local/bin/anton-cu")),
        None
    );

    let root = tempfile::TempDir::new()?;
    let mount = root.path().join("mount");
    fs::create_dir_all(mount.join("AntonCU.app/Contents"))?;
    fs::write(mount.join("AntonCU.app/Contents/Info.plist"), b"plist")?;
    assert_eq!(find_app_in_mount(&mount), Ok(mount.join("AntonCU.app")));
    let empty = root.path().join("empty");
    fs::create_dir_all(&empty)?;
    assert_eq!(find_app_in_mount(&empty), Err(UpdateError::StagingFailed));

    let platform = MacUpdatePlatform::new();
    let file = root.path().join("file");
    fs::write(&file, b"data")?;
    let identity = platform.file_identity(&file)?;
    assert_eq!(
        identity.open_runtime_directory,
        file.to_string_lossy().into_owned()
    );
    assert!(identity.device.as_u64().is_some());
    assert!(identity.inode.as_u64().is_some());
    assert_eq!(
        platform.file_identity(&root.path().join("missing")),
        Err(UpdateError::StagingFailed)
    );
    assert_eq!(platform.current_app_bundle(), Err(UpdateError::ApplyFailed));
    Ok(())
}

struct Prepared {
    platform: FakeUpdatePlatform,
    state_dir: PathBuf,
    destination: PathBuf,
    backup: PathBuf,
    staging: PathBuf,
    staging_dir: PathBuf,
    journal_path: PathBuf,
}

fn app_plist(version: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n<key>CFBundleIdentifier</key>\n<string>io.github.mbuckaway.anton-cu</string>\n<key>CFBundleShortVersionString</key>\n<string>{version}</string>\n</dict>\n</plist>\n"
    )
}

fn update_journal(staged_app: &Path, destination: &Path, backup: &Path) -> UpdateRecoveryJournal {
    UpdateRecoveryJournal {
        owner_pid: 4242,
        owner_started_at: 1_700_000_000.0,
        backup: backup.to_string_lossy().into_owned(),
        destination: destination.to_string_lossy().into_owned(),
        previous_app: Some(destination.to_string_lossy().into_owned()),
        original: None,
        candidate: FileIdentity {
            device: json!(1),
            inode: json!(2),
            birth_seconds: json!(1_700_000_000.0),
            open_runtime_directory: staged_app.to_string_lossy().into_owned(),
        },
        phase: RecoveryPhase::BeforeSwap,
    }
}

fn prepared_state(root: &Path) -> Result<Prepared, Box<dyn std::error::Error>> {
    let state_dir = root.join("state");
    let destination = root.join("Applications/AntonCU.app");
    let staging_dir = root.join(format!("{STAGING_PREFIX}test"));
    let staging = staging_dir.join("AntonCU.app");
    let backup = backup_path_for(&destination)?;
    fs::create_dir_all(destination.join("Contents"))?;
    fs::write(destination.join("Contents/Info.plist"), app_plist("0.1.0"))?;
    fs::create_dir_all(staging.join("Contents"))?;
    fs::write(staging.join("Contents/Info.plist"), app_plist("0.2.0"))?;
    ensure_state_dir(&state_dir)?;
    let journal = update_journal(&staging, &destination, &backup);
    write_recovery_journal(&state_dir, &journal)?;
    let journal_path = state_dir.join(UPDATE_RECOVERY_FILE);
    let parent = destination
        .parent()
        .map_or_else(|| destination.clone(), Path::to_path_buf);
    let platform = FakeUpdatePlatform::new(parent).with_journal_path(&journal_path);
    Ok(Prepared {
        platform,
        state_dir,
        destination,
        backup,
        staging,
        staging_dir,
        journal_path,
    })
}

fn command(program: &str, args: &[&str]) -> CommandRequest {
    CommandRequest {
        program: PathBuf::from(program),
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
    }
}

fn command_owned(program: &str, args: Vec<String>) -> CommandRequest {
    CommandRequest {
        program: PathBuf::from(program),
        args,
    }
}

fn command_output(success: bool, code: Option<i32>, stdout: &str, stderr: &str) -> CommandOutput {
    CommandOutput {
        success,
        code,
        stdout: stdout.to_owned(),
        stderr: stderr.to_owned(),
    }
}

fn success_output(stdout: &str) -> CommandOutput {
    command_output(true, Some(0), stdout, "")
}

fn failure_output(code: i32, stderr: &str) -> CommandOutput {
    command_output(false, Some(code), "", stderr)
}

fn test_platform(
    root: &Path,
    runner: MockCommandRunner,
    sleeper: impl Fn(Duration) + Send + Sync + 'static,
) -> MacUpdatePlatform {
    MacUpdatePlatform::with_seams(
        root.join("Applications/AntonCU.app"),
        root.join("state"),
        Box::new(runner),
        Box::new(sleeper),
    )
}

fn test_platform_with_agent(
    root: &Path,
    runner: MockCommandRunner,
    agent: MockLaunchAgentRunner,
    sleeper: impl Fn(Duration) + Send + Sync + 'static,
) -> MacUpdatePlatform {
    test_platform(root, runner, sleeper).with_launch_agent(Box::new(agent))
}

fn invalid_path() -> PathBuf {
    PathBuf::from(OsString::from_vec(b"bad\0path".to_vec()))
}

const TEST_UID: &str = "501";
const TEST_TARGET: &str = "gui/501/io.github.mbuckaway.anton-cu.service";

fn id_request() -> CommandRequest {
    command("/usr/bin/id", &["-u"])
}

fn launchctl_request(args: &[&str]) -> CommandRequest {
    command("/bin/launchctl", args)
}

fn launchctl_owned_request(args: Vec<String>) -> CommandRequest {
    command_owned("/bin/launchctl", args)
}

fn target_args(verb: &str) -> Vec<String> {
    vec![verb.to_owned(), TEST_TARGET.to_owned()]
}

fn create_agent_plist(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let directory = root
        .join("Applications/AntonCU.app")
        .join("Contents/Library/LaunchAgents");
    fs::create_dir_all(&directory)?;
    fs::write(
        directory.join("io.github.mbuckaway.anton-cu.service.plist"),
        b"plist",
    )?;
    Ok(())
}

fn version_request(root: &Path) -> CommandRequest {
    let binary = root
        .join("Applications/AntonCU.app")
        .join("Contents/MacOS/anton-cu");
    command_owned(&binary.to_string_lossy(), vec!["--version".to_owned()])
}

fn create_socket(root: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let state_dir = root.join("state");
    fs::create_dir_all(&state_dir)?;
    let socket = state_dir.join("runtime.sock");
    fs::write(&socket, b"")?;
    Ok(socket)
}

#[test]
fn test_update_helper_success_applies_and_records_succeeded_status()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a prepared journal, a staged app and a valid check state.
    let root = tempfile::TempDir::new()?;
    let prepared = prepared_state(root.path())?;
    write_update_state(
        &prepared.state_dir,
        &UpdateState::new("0.2.0", 1_700_000_000.0, Some("github-releases".to_owned())),
    )?;

    // Act
    let result = run_update_with_platform(&prepared.platform, &prepared.state_dir);

    // Assert
    assert_eq!(
        result,
        Ok(UpdateOutcome {
            version: "0.2.0".to_owned()
        })
    );
    assert_eq!(
        prepared.platform.events(),
        vec![
            UpdateEvent::Stop,
            UpdateEvent::Backup,
            UpdateEvent::Journal,
            UpdateEvent::Swap,
            UpdateEvent::Restart,
            UpdateEvent::Healthy,
            UpdateEvent::Cleanup,
        ]
    );
    assert_eq!(
        fs::read_to_string(prepared.destination.join("Contents/Info.plist"))?,
        app_plist("0.2.0")
    );
    assert!(!prepared.backup.exists());
    assert!(!prepared.journal_path.exists());
    assert!(!prepared.staging_dir.exists());
    assert_eq!(
        read_auto_upgrade_status(&prepared.state_dir)?,
        Some(AutoUpgradeStatus::succeeded("0.2.0"))
    );
    Ok(())
}

#[test]
fn test_update_helper_forced_failure_rolls_back_and_records_failed_status()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the health check fails after the swap.
    let root = tempfile::TempDir::new()?;
    let prepared = prepared_state(root.path())?;
    let platform = prepared.platform.clone().with_failure(UpdateEvent::Healthy);

    // Act
    let result = run_update_with_platform(&platform, &prepared.state_dir);

    // Assert
    assert_eq!(result, Err(UpdateError::ApplyFailed));
    assert_eq!(
        platform.events(),
        vec![
            UpdateEvent::Stop,
            UpdateEvent::Backup,
            UpdateEvent::Journal,
            UpdateEvent::Swap,
            UpdateEvent::Restart,
            UpdateEvent::Healthy,
            UpdateEvent::Restore,
            UpdateEvent::Restart,
        ]
    );
    assert_eq!(
        fs::read_to_string(prepared.destination.join("Contents/Info.plist"))?,
        app_plist("0.1.0")
    );
    assert!(prepared.backup.is_dir());
    assert!(prepared.journal_path.is_file());
    assert!(prepared.staging_dir.is_dir());
    let journal = read_recovery_journal(&prepared.state_dir)?
        .ok_or_else(|| std::io::Error::other("the journal was removed on failure"))?;
    assert_eq!(journal.phase, RecoveryPhase::RollbackPending);
    assert_eq!(
        read_auto_upgrade_status(&prepared.state_dir)?,
        Some(AutoUpgradeStatus::failed("update_apply_failed"))
    );
    assert_eq!(
        platform
            .events()
            .iter()
            .filter(|event| **event == UpdateEvent::Stop)
            .count(),
        1
    );
    Ok(())
}

#[test]
fn test_update_helper_missing_state_dir_returns_not_prepared_without_writes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: no state directory or journal exists.
    let root = tempfile::TempDir::new()?;
    let state_dir = root.path().join("state");
    let platform = FakeUpdatePlatform::new(root.path().join("Applications/AntonCU.app"));

    // Act
    let result = run_update_with_platform(&platform, &state_dir);

    // Assert
    assert_eq!(result, Err(UpdateError::NotPrepared));
    assert_eq!(platform.events(), Vec::<UpdateEvent>::new());
    assert!(!state_dir.exists());
    Ok(())
}

#[test]
fn test_update_helper_missing_journal_keeps_existing_state()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: an existing state directory with a sentinel and no journal.
    let root = tempfile::TempDir::new()?;
    let state_dir = root.path().join("state");
    fs::create_dir_all(&state_dir)?;
    fs::write(state_dir.join("sentinel.txt"), b"keep")?;
    let platform = FakeUpdatePlatform::new(root.path().join("Applications/AntonCU.app"));

    // Act
    let result = run_update_with_platform(&platform, &state_dir);

    // Assert
    assert_eq!(result, Err(UpdateError::NotPrepared));
    assert_eq!(platform.events(), Vec::<UpdateEvent>::new());
    assert_eq!(fs::read(state_dir.join("sentinel.txt"))?, b"keep");
    assert!(!state_dir.join(AUTO_UPGRADE_STATUS_FILE).exists());
    Ok(())
}

#[test]
fn test_update_helper_corrupt_update_state_refuses_before_apply()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a prepared journal with a corrupt stored update state and an
    // existing backup that the refusal must preserve.
    let root = tempfile::TempDir::new()?;
    let prepared = prepared_state(root.path())?;
    fs::write(prepared.state_dir.join(UPDATE_STATE_FILE), b"{bad")?;
    fs::create_dir_all(&prepared.backup)?;
    fs::write(prepared.backup.join("marker.txt"), b"old-backup")?;
    let journal_before = fs::read(&prepared.journal_path)?;

    // Act
    let result = run_update_with_platform(&prepared.platform, &prepared.state_dir);

    // Assert
    assert_eq!(result, Err(UpdateError::SchemaUnreadable));
    assert_eq!(prepared.platform.events(), Vec::<UpdateEvent>::new());
    assert_eq!(fs::read(&prepared.journal_path)?, journal_before);
    assert_eq!(fs::read(prepared.backup.join("marker.txt"))?, b"old-backup");
    assert_eq!(
        fs::read(prepared.destination.join("Contents/Info.plist"))?,
        app_plist("0.1.0").into_bytes()
    );
    assert_eq!(
        fs::read(prepared.state_dir.join(UPDATE_STATE_FILE))?,
        b"{bad"
    );
    assert_eq!(read_auto_upgrade_status(&prepared.state_dir)?, None);
    Ok(())
}

#[test]
fn test_update_helper_corrupt_journal_returns_schema_unreadable()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let state_dir = root.path().join("state");
    ensure_state_dir(&state_dir)?;
    fs::write(state_dir.join(UPDATE_RECOVERY_FILE), b"{bad")?;
    let platform = FakeUpdatePlatform::new(root.path().join("Applications/AntonCU.app"));

    // Act
    let result = run_update_with_platform(&platform, &state_dir);

    // Assert
    assert_eq!(result, Err(UpdateError::SchemaUnreadable));
    assert_eq!(platform.events(), Vec::<UpdateEvent>::new());
    assert_eq!(fs::read(state_dir.join(UPDATE_RECOVERY_FILE))?, b"{bad");
    assert_eq!(read_auto_upgrade_status(&state_dir)?, None);
    Ok(())
}

#[test]
fn test_update_helper_missing_candidate_plist_returns_apply_failed()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the staged candidate has no Info.plist.
    let root = tempfile::TempDir::new()?;
    let prepared = prepared_state(root.path())?;
    fs::remove_file(prepared.staging.join("Contents/Info.plist"))?;

    // Act
    let result = run_update_with_platform(&prepared.platform, &prepared.state_dir);

    // Assert
    assert_eq!(result, Err(UpdateError::ApplyFailed));
    assert_eq!(prepared.platform.events(), Vec::<UpdateEvent>::new());
    assert!(prepared.journal_path.is_file());
    assert!(!prepared.backup.exists());
    assert_eq!(
        read_auto_upgrade_status(&prepared.state_dir)?,
        Some(AutoUpgradeStatus::failed("update_apply_failed"))
    );
    Ok(())
}

#[test]
fn test_update_helper_status_write_failure_on_success_returns_status_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a directory blocks the status file write.
    let root = tempfile::TempDir::new()?;
    let prepared = prepared_state(root.path())?;
    fs::create_dir_all(prepared.state_dir.join(AUTO_UPGRADE_STATUS_FILE))?;

    // Act
    let result = run_update_with_platform(&prepared.platform, &prepared.state_dir);

    // Assert
    assert_eq!(result, Err(UpdateError::StagingFailed));
    Ok(())
}

#[test]
fn test_update_helper_status_write_failure_on_failure_returns_status_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the apply fails and a directory blocks the status file write.
    let root = tempfile::TempDir::new()?;
    let prepared = prepared_state(root.path())?;
    let platform = prepared.platform.clone().with_failure(UpdateEvent::Healthy);
    fs::create_dir_all(prepared.state_dir.join(AUTO_UPGRADE_STATUS_FILE))?;

    // Act
    let result = run_update_with_platform(&platform, &prepared.state_dir);

    // Assert
    assert_eq!(result, Err(UpdateError::StagingFailed));
    assert!(prepared.journal_path.is_file());
    assert!(prepared.backup.is_dir());
    Ok(())
}

#[test]
fn test_update_helper_entry_uses_state_dir_override() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the prepared state lives at the override directory.
    let root = tempfile::TempDir::new()?;
    let home = tempfile::TempDir::new()?;
    let prepared = prepared_state(root.path())?;
    let override_dir = prepared.state_dir.to_string_lossy().into_owned();
    let lookup = move |key: &str| (key == UPDATE_STATE_DIR_ENV).then(|| override_dir.clone());

    // Act
    let result = run_update_with(&prepared.platform, &lookup, home.path());

    // Assert
    assert_eq!(
        result,
        Ok(UpdateOutcome {
            version: "0.2.0".to_owned()
        })
    );
    assert_eq!(
        prepared.platform.events().last(),
        Some(&UpdateEvent::Cleanup)
    );
    Ok(())
}

fn activity_lease_path(state_dir: &Path) -> PathBuf {
    state_dir.join(LEASE_DIR).join(ACTIVITY_LEASE_FILE)
}

fn assert_lease_error_mappings() {
    let cases = [
        (
            LeaseError::BlockedByRecording,
            UpdateError::BlockedRecording,
        ),
        (LeaseError::RecordingActive, UpdateError::BlockedRecording),
        (
            LeaseError::BlockedByOperation,
            UpdateError::BlockedOperation,
        ),
        (LeaseError::MaintenanceActive, UpdateError::BlockedOperation),
        (LeaseError::InvalidDescriptor, UpdateError::ApplyFailed),
        (LeaseError::Io, UpdateError::ApplyFailed),
    ];
    for (lease_error, expected) in cases {
        assert_eq!(lease_error_to_update(lease_error), expected);
    }
}

#[test]
fn test_update_lease_error_maps_to_update_error() {
    assert_lease_error_mappings();
}

#[test]
fn test_update_mac_lease_platform_reports_process_identity()
-> Result<(), Box<dyn std::error::Error>> {
    let platform = MacLeasePlatform::new();
    let current_pid = std::process::id();
    let current_uid = cu_macos::lease::current_uid();
    let started_at = platform
        .process_started_at(current_pid)
        .ok_or_else(|| std::io::Error::other("the process start time is unreadable"))?;
    assert_eq!(platform.current_pid(), current_pid);
    assert_eq!(platform.current_uid(), current_uid);
    assert!(platform.process_alive(current_pid, started_at));
    assert!(!platform.process_alive(current_pid, started_at - 10.0));
    assert!(!platform.process_alive(current_pid, 1.0));
    assert!(!platform.process_alive(u32::MAX, started_at));
    assert_eq!(platform.process_started_at(u32::MAX), None);
    Ok(())
}

#[test]
fn test_update_mac_lease_process_alive_start_time_matrix() {
    assert!(!lease_process_alive(false, Some(5.0), 10.0));
    assert!(!lease_process_alive(false, None, 10.0));
    assert!(lease_process_alive(true, Some(5.0), 10.0));
    assert!(lease_process_alive(true, Some(10.0), 10.0));
    assert!(!lease_process_alive(true, Some(10.5), 10.0));
    assert!(lease_process_alive(true, None, 10.0));
}

fn write_stale_lease(path: &Path, pid: u32) -> Result<(), Box<dyn std::error::Error>> {
    fs::create_dir_all(
        path.parent()
            .ok_or_else(|| std::io::Error::other("the lease path has no parent"))?,
    )?;
    fs::write(
        path,
        serde_json::to_vec(&json!({
            "kind": "maintenance",
            "pid": pid,
            "startedAt": 1.0,
            "uid": cu_macos::lease::current_uid(),
        }))?,
    )?;
    Ok(())
}

#[test]
fn test_update_mac_lease_platform_reclaims_pid_with_mismatched_start_time()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let pid = std::process::id();
    let path = activity_lease_path(root.path());
    write_stale_lease(&path, pid)?;
    let platform = MacLeasePlatform::new();
    let expected_start = platform
        .process_started_at(pid)
        .ok_or_else(|| std::io::Error::other("the process start time is unreadable"))?;

    let lease = RecordingActivityLease::acquire_maintenance(root.path(), &platform)?;

    let owner: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
    assert_eq!(owner["pid"], json!(pid));
    assert_eq!(owner["startedAt"].as_f64(), Some(expected_start));
    lease.release();
    assert!(!path.exists());
    Ok(())
}

fn run_stale_reclaim_race(threads: usize, rounds: usize) -> Result<(), Box<dyn std::error::Error>> {
    for _ in 0..rounds {
        let root = tempfile::TempDir::new()?;
        let path = activity_lease_path(root.path());
        write_stale_lease(&path, 999_999)?;
        let barrier = std::sync::Barrier::new(threads);
        let results = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    let barrier = &barrier;
                    let state_dir = root.path();
                    scope.spawn(move || {
                        barrier.wait();
                        RecordingActivityLease::acquire_maintenance(
                            state_dir,
                            &MacLeasePlatform::new(),
                        )
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().unwrap_or(Err(LeaseError::Io)))
                .collect::<Vec<_>>()
        });
        let winners = results.iter().filter(|result| result.is_ok()).count();
        assert_eq!(winners, 1, "results: {results:?}");
        for result in &results {
            assert!(
                matches!(result, Ok(_) | Err(LeaseError::BlockedByOperation)),
                "results: {results:?}"
            );
        }
        drop(results);
        assert!(!path.exists());
    }
    Ok(())
}

#[test]
fn test_update_mac_lease_platform_concurrent_stale_reclaim_has_one_winner()
-> Result<(), Box<dyn std::error::Error>> {
    run_stale_reclaim_race(8, 5)
}

#[test]
fn test_update_validate_inherited_maintenance_accepts_matching_lease_fd()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let uid = cu_macos::lease::current_uid();
    let platform = FakeLeasePlatform::new(std::process::id(), uid);
    let lease = RecordingActivityLease::acquire_maintenance(root.path(), &platform)?;
    let path = activity_lease_path(root.path());
    let file = File::open(&path)?;
    let result = validate_inherited_maintenance(file.as_raw_fd(), root.path(), uid);
    assert_eq!(result, Ok(()));
    lease.release();
    Ok(())
}

#[test]
fn test_update_validate_inherited_maintenance_rejects_other_file()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let uid = cu_macos::lease::current_uid();
    let platform = FakeLeasePlatform::new(std::process::id(), uid);
    let lease = RecordingActivityLease::acquire_maintenance(root.path(), &platform)?;
    let other = root.path().join("other.lease");
    fs::write(&other, b"other")?;
    let file = File::open(&other)?;
    let result = validate_inherited_maintenance(file.as_raw_fd(), root.path(), uid);
    assert_eq!(result, Err(UpdateError::ApplyFailed));
    lease.release();
    Ok(())
}

#[test]
fn test_update_validate_inherited_maintenance_rejects_wrong_uid()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let uid = cu_macos::lease::current_uid();
    let platform = FakeLeasePlatform::new(std::process::id(), uid);
    let lease = RecordingActivityLease::acquire_maintenance(root.path(), &platform)?;
    let file = File::open(activity_lease_path(root.path()))?;
    let result = validate_inherited_maintenance(file.as_raw_fd(), root.path(), uid.wrapping_add(1));
    assert_eq!(result, Err(UpdateError::ApplyFailed));
    lease.release();
    Ok(())
}

#[test]
fn test_update_validate_inherited_maintenance_rejects_missing_lease()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let other = root.path().join("other.lease");
    fs::write(&other, b"other")?;
    let file = File::open(&other)?;
    let result = validate_inherited_maintenance(
        file.as_raw_fd(),
        root.path(),
        cu_macos::lease::current_uid(),
    );
    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_validate_inherited_maintenance_rejects_negative_fd()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let result = validate_inherited_maintenance(-1, root.path(), cu_macos::lease::current_uid());
    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_validate_inherited_maintenance_lease_returns_invalid_descriptor()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let uid = cu_macos::lease::current_uid();
    let platform = FakeLeasePlatform::new(std::process::id(), uid);
    let lease = RecordingActivityLease::acquire_maintenance(root.path(), &platform)?;
    let path = activity_lease_path(root.path());
    let file = File::open(&path)?;

    assert_eq!(
        validate_inherited_maintenance_lease(file.as_raw_fd(), root.path(), uid),
        Ok(())
    );
    assert_eq!(
        validate_inherited_maintenance_lease(file.as_raw_fd(), root.path(), uid.wrapping_add(1)),
        Err(LeaseError::InvalidDescriptor)
    );
    assert_eq!(
        validate_inherited_maintenance_lease(-1, root.path(), uid),
        Err(LeaseError::InvalidDescriptor)
    );
    let missing = root.path().join("missing-state");
    assert_eq!(
        validate_inherited_maintenance_lease(file.as_raw_fd(), &missing, uid),
        Err(LeaseError::Io)
    );
    drop(file);
    lease.release();
    Ok(())
}

#[test]
fn test_update_helper_inherited_fd_valid_skips_second_lease_and_applies()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let prepared = prepared_state(root.path())?;
    let uid = cu_macos::lease::current_uid();
    let pid = std::process::id();
    let lease_platform = FakeLeasePlatform::new(pid, uid).with_alive(pid);
    let maintenance =
        RecordingActivityLease::acquire_maintenance(&prepared.state_dir, &lease_platform)?;
    let lease_path = activity_lease_path(&prepared.state_dir);
    let file = File::open(&lease_path)?;
    let state_override = prepared.state_dir.to_string_lossy().into_owned();
    let fd_text = file.as_raw_fd().to_string();
    let lookup = move |key: &str| match key {
        UPDATE_STATE_DIR_ENV => Some(state_override.clone()),
        INHERITED_MAINTENANCE_ENV => Some(fd_text.clone()),
        _ => None,
    };
    let result = run_update_with(&prepared.platform, &lookup, root.path());
    assert_eq!(
        result,
        Ok(UpdateOutcome {
            version: "0.2.0".to_owned()
        })
    );
    assert_eq!(
        prepared.platform.events(),
        vec![
            UpdateEvent::Stop,
            UpdateEvent::Backup,
            UpdateEvent::Journal,
            UpdateEvent::Swap,
            UpdateEvent::Restart,
            UpdateEvent::Healthy,
            UpdateEvent::Cleanup,
        ]
    );
    assert!(lease_path.is_file());
    drop(file);
    maintenance.release();
    assert!(!lease_path.exists());
    Ok(())
}

#[test]
fn test_update_helper_inherited_fd_invalid_text_refuses_without_apply()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let prepared = prepared_state(root.path())?;
    let state_override = prepared.state_dir.to_string_lossy().into_owned();
    let lookup = move |key: &str| match key {
        UPDATE_STATE_DIR_ENV => Some(state_override.clone()),
        INHERITED_MAINTENANCE_ENV => Some("not-a-number".to_owned()),
        _ => None,
    };
    let result = run_update_with(&prepared.platform, &lookup, root.path());
    assert_eq!(result, Err(UpdateError::ApplyFailed));
    assert_eq!(prepared.platform.events(), Vec::<UpdateEvent>::new());
    assert!(prepared.journal_path.is_file());
    assert_eq!(read_auto_upgrade_status(&prepared.state_dir)?, None);
    assert!(!activity_lease_path(&prepared.state_dir).exists());
    Ok(())
}

#[test]
fn test_update_helper_inherited_fd_overflow_refuses_without_apply()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let prepared = prepared_state(root.path())?;
    let state_override = prepared.state_dir.to_string_lossy().into_owned();
    let lookup = move |key: &str| match key {
        UPDATE_STATE_DIR_ENV => Some(state_override.clone()),
        INHERITED_MAINTENANCE_ENV => Some(u32::MAX.to_string()),
        _ => None,
    };
    let result = run_update_with(&prepared.platform, &lookup, root.path());
    assert_eq!(result, Err(UpdateError::ApplyFailed));
    assert_eq!(prepared.platform.events(), Vec::<UpdateEvent>::new());
    assert!(prepared.journal_path.is_file());
    assert_eq!(read_auto_upgrade_status(&prepared.state_dir)?, None);
    Ok(())
}

#[test]
fn test_update_helper_inherited_fd_mismatch_refuses_without_apply()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let prepared = prepared_state(root.path())?;
    let uid = cu_macos::lease::current_uid();
    let lease_platform = FakeLeasePlatform::new(std::process::id(), uid);
    let maintenance =
        RecordingActivityLease::acquire_maintenance(&prepared.state_dir, &lease_platform)?;
    let other = root.path().join("other.lease");
    fs::write(&other, b"other")?;
    let file = File::open(&other)?;
    let state_override = prepared.state_dir.to_string_lossy().into_owned();
    let fd_text = file.as_raw_fd().to_string();
    let lookup = move |key: &str| match key {
        UPDATE_STATE_DIR_ENV => Some(state_override.clone()),
        INHERITED_MAINTENANCE_ENV => Some(fd_text.clone()),
        _ => None,
    };
    let result = run_update_with(&prepared.platform, &lookup, root.path());
    assert_eq!(result, Err(UpdateError::ApplyFailed));
    assert_eq!(prepared.platform.events(), Vec::<UpdateEvent>::new());
    assert!(prepared.journal_path.is_file());
    assert_eq!(read_auto_upgrade_status(&prepared.state_dir)?, None);
    assert!(activity_lease_path(&prepared.state_dir).is_file());
    drop(file);
    maintenance.release();
    Ok(())
}

#[test]
fn test_update_helper_blocked_by_recording_returns_blocked_recording_without_changes()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let prepared = prepared_state(root.path())?;
    let owner = FakeLeasePlatform::new(100, 501).with_alive(100);
    let recording = RecordingActivityLease::acquire_recording(&prepared.state_dir, &owner)?;
    let observer = FakeLeasePlatform::new(200, 501).with_alive(100);
    let result = run_update_guarded(&prepared.platform, &prepared.state_dir, &observer, None);
    assert_eq!(result, Err(UpdateError::BlockedRecording));
    assert_eq!(
        update_result_json(&result),
        "{\"ok\":false,\"error_code\":\"update_blocked_recording\"}"
    );
    assert_eq!(prepared.platform.events(), Vec::<UpdateEvent>::new());
    assert!(prepared.journal_path.is_file());
    assert_eq!(read_auto_upgrade_status(&prepared.state_dir)?, None);
    recording.release();
    Ok(())
}

#[test]
fn test_update_helper_blocked_by_operation_returns_blocked_operation_without_changes()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let prepared = prepared_state(root.path())?;
    let owner = FakeLeasePlatform::new(100, 501).with_alive(100);
    let maintenance = RecordingActivityLease::acquire_maintenance(&prepared.state_dir, &owner)?;
    let observer = FakeLeasePlatform::new(200, 501).with_alive(100);
    let result = run_update_guarded(&prepared.platform, &prepared.state_dir, &observer, None);
    assert_eq!(result, Err(UpdateError::BlockedOperation));
    assert_eq!(
        update_result_json(&result),
        "{\"ok\":false,\"error_code\":\"update_blocked_operation\"}"
    );
    assert_eq!(prepared.platform.events(), Vec::<UpdateEvent>::new());
    assert!(prepared.journal_path.is_file());
    assert_eq!(read_auto_upgrade_status(&prepared.state_dir)?, None);
    assert!(activity_lease_path(&prepared.state_dir).is_file());
    maintenance.release();
    Ok(())
}

#[test]
fn test_update_result_json_success_returns_ok_line() {
    let result = Ok(UpdateOutcome {
        version: "0.2.0".to_owned(),
    });
    assert_eq!(update_result_json(&result), "{\"ok\":true}");
}

#[test]
fn test_update_result_json_failure_returns_error_code_line() {
    let result: Result<UpdateOutcome, UpdateError> = Err(UpdateError::NotPrepared);
    assert_eq!(
        update_result_json(&result),
        "{\"ok\":false,\"error_code\":\"update_not_prepared\"}"
    );
}

#[test]
fn test_update_write_result_writes_one_line_with_newline() -> Result<(), Box<dyn std::error::Error>>
{
    let result = Ok(UpdateOutcome {
        version: "0.2.0".to_owned(),
    });
    let mut out = Vec::new();
    write_update_result(&mut out, &result)?;
    assert_eq!(out, b"{\"ok\":true}\n".to_vec());
    Ok(())
}

#[test]
fn test_update_write_result_propagates_writer_error() {
    let result = Ok(UpdateOutcome {
        version: "0.2.0".to_owned(),
    });
    let mut out: &mut [u8] = &mut [];
    assert_eq!(
        write_update_result(&mut out, &result).map_err(|error| error.kind()),
        Err(io::ErrorKind::WriteZero)
    );
}

#[test]
fn test_update_state_dir_override_returns_override_path() {
    let home = Path::new("/Users/ada");
    let lookup = |key: &str| (key == UPDATE_STATE_DIR_ENV).then(|| "/tmp/override".to_owned());
    assert_eq!(
        update_state_dir(&lookup, home),
        PathBuf::from("/tmp/override")
    );
}

#[test]
fn test_update_state_dir_empty_override_uses_home_default() {
    let home = Path::new("/Users/ada");
    let lookup = |key: &str| (key == UPDATE_STATE_DIR_ENV).then(String::new);
    assert_eq!(
        update_state_dir(&lookup, home),
        home.join("Library/Application Support/AntonCU")
    );
}

#[test]
fn test_update_state_dir_absent_override_uses_data_dir() {
    let home = Path::new("/Users/ada");
    let lookup = |key: &str| (key == DATA_DIR_ENV).then(|| "/tmp/data".to_owned());
    assert_eq!(update_state_dir(&lookup, home), PathBuf::from("/tmp/data"));
}

#[test]
fn test_update_plist_string_value_extracts_trimmed_value() {
    let xml = "<key>CFBundleShortVersionString</key><string> 0.2.0 </string>";
    assert_eq!(
        plist_string_value(xml, "CFBundleShortVersionString"),
        Some("0.2.0".to_owned())
    );
}

#[test]
fn test_update_plist_string_value_missing_key_returns_none() {
    assert_eq!(
        plist_string_value(
            "<dict><key>Other</key><string>1</string></dict>",
            "CFBundleShortVersionString"
        ),
        None
    );
}

#[test]
fn test_update_plist_string_value_missing_string_returns_none() {
    assert_eq!(
        plist_string_value(
            "<key>CFBundleShortVersionString</key>",
            "CFBundleShortVersionString"
        ),
        None
    );
}

#[test]
fn test_update_plist_string_value_unclosed_string_returns_none() {
    assert_eq!(
        plist_string_value(
            "<key>CFBundleShortVersionString</key><string>0.2.0",
            "CFBundleShortVersionString"
        ),
        None
    );
}

#[test]
fn test_update_plist_string_value_empty_string_returns_none() {
    assert_eq!(
        plist_string_value(
            "<key>CFBundleShortVersionString</key><string>  </string>",
            "CFBundleShortVersionString"
        ),
        None
    );
}

#[test]
fn test_update_bundle_version_non_utf8_plist_returns_apply_failed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let app = root.path().join("AntonCU.app");
    fs::create_dir_all(app.join("Contents"))?;
    fs::write(app.join("Contents/Info.plist"), [0xFF_u8])?;
    assert_eq!(bundle_version(&app), Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_bundle_version_missing_key_returns_apply_failed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let app = root.path().join("AntonCU.app");
    fs::create_dir_all(app.join("Contents"))?;
    fs::write(
        app.join("Contents/Info.plist"),
        "<key>CFBundleVersion</key><string>1</string>",
    )?;
    assert_eq!(bundle_version(&app), Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_platform_default_constructs_platform() {
    let platform = MacUpdatePlatform::default();
    assert_eq!(platform.current_app_bundle(), Err(UpdateError::ApplyFailed));
}

#[test]
fn test_update_mac_destination_without_seam_reports_missing_bundle() {
    let platform = MacUpdatePlatform::new();
    assert_eq!(platform.destination(), Err(UpdateError::ApplyFailed));
}

#[test]
fn test_update_mac_stop_agent_boots_out_and_waits_for_unload()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let mut runner = MockCommandRunner::new();
    let mut sequence = Sequence::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_owned_request(
            target_args("bootout"),
        )))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output("")));
    let print = launchctl_owned_request(target_args("print"));
    runner
        .expect_run()
        .with(mockall::predicate::eq(print.clone()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output("")));
    runner
        .expect_run()
        .with(mockall::predicate::eq(print))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(failure_output(113, "Could not find specified service")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.stop_agent();

    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_update_mac_stop_agent_not_loaded_exit_code_is_ok() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_owned_request(
            target_args("bootout"),
        )))
        .times(1)
        .returning(|_| Ok(failure_output(113, "")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.stop_agent();

    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_update_mac_stop_agent_not_loaded_text_is_ok() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_owned_request(
            target_args("bootout"),
        )))
        .times(1)
        .returning(|_| Ok(failure_output(1, "Could not find specified service")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.stop_agent();

    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_update_mac_stop_agent_no_such_process_code_is_ok() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_owned_request(
            target_args("bootout"),
        )))
        .times(1)
        .returning(|_| Ok(failure_output(3, "")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.stop_agent();

    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_update_mac_stop_agent_no_such_process_text_is_ok() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_owned_request(
            target_args("bootout"),
        )))
        .times(1)
        .returning(|_| Ok(failure_output(1, "Boot-out failed: 3: No such process")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.stop_agent();

    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_update_mac_stop_agent_other_bootout_failure_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_owned_request(
            target_args("bootout"),
        )))
        .times(1)
        .returning(|_| Ok(failure_output(1, "permission denied")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.stop_agent();

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_stop_agent_id_failure_is_typed() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .returning(|_| Ok(failure_output(1, "id failed")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.stop_agent();

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_stop_agent_empty_uid_is_typed() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .returning(|_| Ok(success_output(" \n")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.stop_agent();

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_stop_agent_id_runner_error_is_typed() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .returning(|_| Err(UpdateError::ApplyFailed));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.stop_agent();

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_stop_agent_bootout_runner_error_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_owned_request(
            target_args("bootout"),
        )))
        .times(1)
        .returning(|_| Err(UpdateError::ApplyFailed));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.stop_agent();

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_stop_agent_print_runner_error_is_typed() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    let mut runner = MockCommandRunner::new();
    let mut sequence = Sequence::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_owned_request(
            target_args("bootout"),
        )))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output("")));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_owned_request(
            target_args("print"),
        )))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Err(UpdateError::ApplyFailed));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.stop_agent();

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_stop_agent_wait_timeout_is_typed() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let mut runner = MockCommandRunner::new();
    let mut sequence = Sequence::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_owned_request(
            target_args("bootout"),
        )))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output("")));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_owned_request(
            target_args("print"),
        )))
        .times(super::STOP_WAIT_ATTEMPTS)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output("")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.stop_agent();

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_start_agent_not_registered_registers_and_waits_for_socket()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_agent_plist(root.path())?;
    create_socket(root.path())?;
    let runner = MockCommandRunner::new();
    let mut agent = MockLaunchAgentRunner::new();
    agent
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::NotRegistered));
    agent.expect_register().with().times(1).returning(|| Ok(()));
    let platform = test_platform_with_agent(root.path(), runner, agent, |_| {});

    let result = platform.start_agent();

    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_update_mac_start_agent_not_registered_socket_appears_after_sleep()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_agent_plist(root.path())?;
    let state_dir = root.path().join("state");
    fs::create_dir_all(&state_dir)?;
    let socket = state_dir.join("runtime.sock");
    let socket_for_sleep = socket.clone();
    let runner = MockCommandRunner::new();
    let mut agent = MockLaunchAgentRunner::new();
    agent
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::NotRegistered));
    agent.expect_register().with().times(1).returning(|| Ok(()));
    let platform = test_platform_with_agent(root.path(), runner, agent, move |_| {
        let _ = fs::write(&socket_for_sleep, b"");
    });

    let result = platform.start_agent();

    assert_eq!(result, Ok(()));
    assert!(socket.is_file());
    Ok(())
}

#[test]
fn test_update_mac_start_agent_not_registered_socket_wait_timeout_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_agent_plist(root.path())?;
    let runner = MockCommandRunner::new();
    let mut agent = MockLaunchAgentRunner::new();
    agent
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::NotRegistered));
    agent.expect_register().with().times(1).returning(|| Ok(()));
    let platform = test_platform_with_agent(root.path(), runner, agent, |_| {});

    let result = platform.start_agent();

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_start_agent_status_failure_is_typed() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_agent_plist(root.path())?;
    create_socket(root.path())?;
    let runner = MockCommandRunner::new();
    let mut agent = MockLaunchAgentRunner::new();
    agent
        .expect_status()
        .with()
        .times(1)
        .returning(|| Err(LaunchAgentError::LaunchdFailure));
    agent.expect_register().with().times(0).returning(|| Ok(()));
    let platform = test_platform_with_agent(root.path(), runner, agent, |_| {});

    let result = platform.start_agent();

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_start_agent_register_refused_is_typed() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    create_agent_plist(root.path())?;
    create_socket(root.path())?;
    let runner = MockCommandRunner::new();
    let mut agent = MockLaunchAgentRunner::new();
    agent
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::NotRegistered));
    agent
        .expect_register()
        .with()
        .times(1)
        .returning(|| Err(LaunchAgentError::NotAllowed));
    let platform = test_platform_with_agent(root.path(), runner, agent, |_| {});

    let result = platform.start_agent();

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_start_agent_register_launchd_failure_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_agent_plist(root.path())?;
    create_socket(root.path())?;
    let runner = MockCommandRunner::new();
    let mut agent = MockLaunchAgentRunner::new();
    agent
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::NotRegistered));
    agent
        .expect_register()
        .with()
        .times(1)
        .returning(|| Err(LaunchAgentError::LaunchdFailure));
    let platform = test_platform_with_agent(root.path(), runner, agent, |_| {});

    let result = platform.start_agent();

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_start_agent_missing_bundle_plist_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_socket(root.path())?;
    let runner = MockCommandRunner::new();
    let mut agent = MockLaunchAgentRunner::new();
    agent
        .expect_status()
        .with()
        .times(0)
        .returning(|| Ok(LaunchAgentState::Registered));
    agent.expect_register().with().times(0).returning(|| Ok(()));
    let platform = test_platform_with_agent(root.path(), runner, agent, |_| {});

    let result = platform.start_agent();

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_start_agent_registered_kickstarts_and_waits_for_socket()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_agent_plist(root.path())?;
    create_socket(root.path())?;
    let mut runner = MockCommandRunner::new();
    let mut sequence = Sequence::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_request(&[
            "kickstart",
            "-k",
            TEST_TARGET,
        ])))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output("")));
    let mut agent = MockLaunchAgentRunner::new();
    agent
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::Registered));
    agent.expect_register().with().times(0).returning(|| Ok(()));
    let platform = test_platform_with_agent(root.path(), runner, agent, |_| {});

    let result = platform.start_agent();

    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_update_mac_start_agent_registered_kickstart_failure_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_agent_plist(root.path())?;
    create_socket(root.path())?;
    let mut runner = MockCommandRunner::new();
    let mut sequence = Sequence::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_request(&[
            "kickstart",
            "-k",
            TEST_TARGET,
        ])))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(failure_output(1, "kickstart failed")));
    let mut agent = MockLaunchAgentRunner::new();
    agent
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::Registered));
    agent.expect_register().with().times(0).returning(|| Ok(()));
    let platform = test_platform_with_agent(root.path(), runner, agent, |_| {});

    let result = platform.start_agent();

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_start_agent_registered_kickstart_not_loaded_resubmits_and_waits()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_agent_plist(root.path())?;
    let state_dir = root.path().join("state");
    fs::create_dir_all(&state_dir)?;
    let socket = state_dir.join("runtime.sock");
    let socket_for_sleep = socket.clone();
    let mut runner = MockCommandRunner::new();
    let mut sequence = Sequence::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_request(&[
            "kickstart",
            "-k",
            TEST_TARGET,
        ])))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(failure_output(113, "")));
    let mut agent = MockLaunchAgentRunner::new();
    agent
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::Registered));
    agent.expect_register().with().times(1).returning(|| Ok(()));
    let platform = test_platform_with_agent(root.path(), runner, agent, move |_| {
        let _ = fs::write(&socket_for_sleep, b"");
    });

    let result = platform.start_agent();

    assert_eq!(result, Ok(()));
    assert!(socket.is_file());
    Ok(())
}

#[test]
fn test_update_mac_start_agent_registered_kickstart_not_loaded_text_resubmits()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_agent_plist(root.path())?;
    create_socket(root.path())?;
    let mut runner = MockCommandRunner::new();
    let mut sequence = Sequence::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_request(&[
            "kickstart",
            "-k",
            TEST_TARGET,
        ])))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| {
            Ok(failure_output(
                1,
                "Could not find service \"io.github.mbuckaway.anton-cu.service\" in domain for user gui: 501",
            ))
        });
    let mut agent = MockLaunchAgentRunner::new();
    agent
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::Registered));
    agent.expect_register().with().times(1).returning(|| Ok(()));
    let platform = test_platform_with_agent(root.path(), runner, agent, |_| {});

    let result = platform.start_agent();

    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_update_mac_start_agent_registered_resubmit_refused_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_agent_plist(root.path())?;
    create_socket(root.path())?;
    let mut runner = MockCommandRunner::new();
    let mut sequence = Sequence::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_request(&[
            "kickstart",
            "-k",
            TEST_TARGET,
        ])))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(failure_output(113, "")));
    let mut agent = MockLaunchAgentRunner::new();
    agent
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::Registered));
    agent
        .expect_register()
        .with()
        .times(1)
        .returning(|| Err(LaunchAgentError::NotAllowed));
    let platform = test_platform_with_agent(root.path(), runner, agent, |_| {});

    let result = platform.start_agent();

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_start_agent_registered_kickstart_runner_error_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_agent_plist(root.path())?;
    create_socket(root.path())?;
    let mut runner = MockCommandRunner::new();
    let mut sequence = Sequence::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_request(&[
            "kickstart",
            "-k",
            TEST_TARGET,
        ])))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Err(UpdateError::ApplyFailed));
    let mut agent = MockLaunchAgentRunner::new();
    agent
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::Registered));
    let platform = test_platform_with_agent(root.path(), runner, agent, |_| {});

    let result = platform.start_agent();

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_start_agent_registered_id_failure_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_agent_plist(root.path())?;
    create_socket(root.path())?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .returning(|_| Ok(failure_output(1, "id failed")));
    let mut agent = MockLaunchAgentRunner::new();
    agent
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::Registered));
    let platform = test_platform_with_agent(root.path(), runner, agent, |_| {});

    let result = platform.start_agent();

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_start_agent_registered_socket_wait_timeout_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_agent_plist(root.path())?;
    let mut runner = MockCommandRunner::new();
    let mut sequence = Sequence::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_request(&[
            "kickstart",
            "-k",
            TEST_TARGET,
        ])))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output("")));
    let mut agent = MockLaunchAgentRunner::new();
    agent
        .expect_status()
        .with()
        .times(1)
        .returning(|| Ok(LaunchAgentState::Registered));
    let platform = test_platform_with_agent(root.path(), runner, agent, |_| {});

    let result = platform.start_agent();

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_backup_bundle_removes_old_backup_and_runs_ditto()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let current = root.path().join("current/AntonCU.app");
    let backup = root.path().join("backup/AntonCU.app.update-backup");
    fs::create_dir_all(&current)?;
    fs::create_dir_all(&backup)?;
    fs::write(backup.join("old.txt"), b"old")?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(command_owned(
            "/usr/bin/ditto",
            vec![
                current.to_string_lossy().into_owned(),
                backup.to_string_lossy().into_owned(),
            ],
        )))
        .times(1)
        .returning(|_| Ok(success_output("")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.backup_bundle(&current, &backup);

    assert_eq!(result, Ok(()));
    assert!(!backup.exists());
    Ok(())
}

#[test]
fn test_update_mac_backup_bundle_creates_parent_directories()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let current = root.path().join("current/AntonCU.app");
    let backup = root.path().join("nested/parent/AntonCU.app.update-backup");
    fs::create_dir_all(&current)?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(command_owned(
            "/usr/bin/ditto",
            vec![
                current.to_string_lossy().into_owned(),
                backup.to_string_lossy().into_owned(),
            ],
        )))
        .times(1)
        .returning(|_| Ok(success_output("")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.backup_bundle(&current, &backup);

    assert_eq!(result, Ok(()));
    assert!(backup.parent().is_some_and(Path::is_dir));
    Ok(())
}

#[test]
fn test_update_mac_backup_bundle_removes_old_backup_file() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    let current = root.path().join("current/AntonCU.app");
    let backup = root.path().join("backup-file");
    fs::create_dir_all(&current)?;
    fs::write(&backup, b"old")?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(command_owned(
            "/usr/bin/ditto",
            vec![
                current.to_string_lossy().into_owned(),
                backup.to_string_lossy().into_owned(),
            ],
        )))
        .times(1)
        .returning(|_| Ok(success_output("")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.backup_bundle(&current, &backup);

    assert_eq!(result, Ok(()));
    assert!(!backup.exists());
    Ok(())
}

#[test]
fn test_update_mac_backup_bundle_ditto_failure_is_typed() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    let current = root.path().join("current/AntonCU.app");
    let backup = root.path().join("backup/AntonCU.app.update-backup");
    fs::create_dir_all(&current)?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .times(1)
        .returning(|_| Ok(failure_output(1, "ditto failed")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.backup_bundle(&current, &backup);

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_backup_bundle_ditto_runner_error_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let current = root.path().join("current/AntonCU.app");
    let backup = root.path().join("backup/AntonCU.app.update-backup");
    fs::create_dir_all(&current)?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .times(1)
        .returning(|_| Err(UpdateError::ApplyFailed));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.backup_bundle(&current, &backup);

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_swap_bundle_removes_destination_and_keeps_staged()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let staged = root.path().join("staging/AntonCU.app");
    let destination = root.path().join("Applications/AntonCU.app");
    fs::create_dir_all(&staged)?;
    fs::write(staged.join("marker.txt"), b"new")?;
    fs::create_dir_all(&destination)?;
    fs::write(destination.join("old.txt"), b"old")?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(command_owned(
            "/usr/bin/ditto",
            vec![
                staged.to_string_lossy().into_owned(),
                destination.to_string_lossy().into_owned(),
            ],
        )))
        .times(1)
        .returning(|_| Ok(success_output("")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.swap_bundle(&staged, &destination);

    assert_eq!(result, Ok(()));
    assert!(!destination.exists());
    assert!(staged.is_dir());
    Ok(())
}

#[test]
fn test_update_mac_swap_bundle_ditto_failure_is_typed() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let staged = root.path().join("staging/AntonCU.app");
    let destination = root.path().join("Applications/AntonCU.app");
    fs::create_dir_all(&staged)?;
    fs::create_dir_all(&destination)?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .times(1)
        .returning(|_| Ok(failure_output(1, "ditto failed")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.swap_bundle(&staged, &destination);

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_swap_bundle_invalid_destination_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let staged = root.path().join("staging/AntonCU.app");
    fs::create_dir_all(&staged)?;
    let runner = MockCommandRunner::new();
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.swap_bundle(&staged, &invalid_path());

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_restore_backup_removes_destination_and_runs_ditto()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let backup = root.path().join("backup/AntonCU.app.update-backup");
    let destination = root.path().join("Applications/AntonCU.app");
    fs::create_dir_all(&backup)?;
    fs::create_dir_all(&destination)?;
    fs::write(destination.join("new.txt"), b"new")?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(command_owned(
            "/usr/bin/ditto",
            vec![
                backup.to_string_lossy().into_owned(),
                destination.to_string_lossy().into_owned(),
            ],
        )))
        .times(1)
        .returning(|_| Ok(success_output("")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.restore_backup(&backup, &destination);

    assert_eq!(result, Ok(()));
    assert!(!destination.exists());
    Ok(())
}

#[test]
fn test_update_mac_restore_backup_ditto_failure_is_typed() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    let backup = root.path().join("backup/AntonCU.app.update-backup");
    let destination = root.path().join("Applications/AntonCU.app");
    fs::create_dir_all(&backup)?;
    fs::create_dir_all(&destination)?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .times(1)
        .returning(|_| Ok(failure_output(1, "ditto failed")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.restore_backup(&backup, &destination);

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_cleanup_removes_backup_and_journal() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let backup = root.path().join("backup");
    let journal = root.path().join("update-recovery.json");
    fs::create_dir_all(&backup)?;
    fs::write(backup.join("old.txt"), b"old")?;
    fs::write(&journal, b"{}")?;
    let runner = MockCommandRunner::new();
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.cleanup(&backup, &journal);

    assert_eq!(result, Ok(()));
    assert!(!backup.exists());
    assert!(!journal.exists());
    Ok(())
}

#[test]
fn test_update_mac_cleanup_missing_paths_is_ok() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let backup = root.path().join("missing-backup");
    let journal = root.path().join("missing-journal");
    let runner = MockCommandRunner::new();
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.cleanup(&backup, &journal);

    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_update_mac_cleanup_journal_removal_failure_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let backup = root.path().join("missing-backup");
    let journal = root.path().join("journal-dir");
    fs::create_dir_all(&journal)?;
    let runner = MockCommandRunner::new();
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.cleanup(&backup, &journal);

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_cleanup_backup_removal_failure_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let journal = root.path().join("missing-journal");
    let runner = MockCommandRunner::new();
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.cleanup(&invalid_path(), &journal);

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_remove_path_removes_directory() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let dir = root.path().join("dir");
    fs::create_dir_all(dir.join("child"))?;
    assert_eq!(remove_path(&dir), Ok(()));
    assert!(!dir.exists());
    Ok(())
}

#[test]
fn test_update_mac_remove_path_removes_file() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let file = root.path().join("file");
    fs::write(&file, b"data")?;
    assert_eq!(remove_path(&file), Ok(()));
    assert!(!file.exists());
    Ok(())
}

#[test]
fn test_update_mac_remove_path_missing_is_ok() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    assert_eq!(remove_path(&root.path().join("missing")), Ok(()));
    Ok(())
}

#[test]
fn test_update_mac_remove_path_invalid_path_is_typed() {
    assert_eq!(remove_path(&invalid_path()), Err(UpdateError::ApplyFailed));
}

#[test]
fn test_update_mac_ensure_parent_with_file_parent_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let blocker = root.path().join("blocker");
    fs::write(&blocker, b"file")?;
    assert_eq!(
        ensure_parent(&blocker.join("child")),
        Err(UpdateError::ApplyFailed)
    );
    Ok(())
}

#[test]
fn test_update_mac_ensure_parent_without_parent_is_ok() {
    assert_eq!(ensure_parent(Path::new("/")), Ok(()));
}

#[test]
fn test_update_mac_verify_healthy_success() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_socket(root.path())?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(version_request(root.path())))
        .times(1)
        .returning(|_| Ok(success_output("0.2.0\n")));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_owned_request(
            target_args("print"),
        )))
        .times(1)
        .returning(|_| Ok(success_output("")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.verify_healthy("0.2.0");

    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_update_mac_verify_healthy_waits_for_socket_then_succeeds()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let state_dir = root.path().join("state");
    fs::create_dir_all(&state_dir)?;
    let socket = state_dir.join("runtime.sock");
    let socket_for_sleep = socket.clone();
    let mut runner = MockCommandRunner::new();
    let mut sequence = Sequence::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(version_request(root.path())))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output("0.2.0\n")));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_owned_request(
            target_args("print"),
        )))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output("")));
    let platform = test_platform(root.path(), runner, move |_| {
        let _ = fs::write(&socket_for_sleep, b"");
    });

    let result = platform.verify_healthy("0.2.0");

    assert_eq!(result, Ok(()));
    assert!(socket.is_file());
    Ok(())
}

#[test]
fn test_update_mac_verify_healthy_retries_wrong_version_then_succeeds()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_socket(root.path())?;
    let mut runner = MockCommandRunner::new();
    let mut sequence = Sequence::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    let version = version_request(root.path());
    runner
        .expect_run()
        .with(mockall::predicate::eq(version.clone()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output("0.1.0\n")));
    runner
        .expect_run()
        .with(mockall::predicate::eq(version))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output("0.2.0\n")));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_owned_request(
            target_args("print"),
        )))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output("")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.verify_healthy("0.2.0");

    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_update_mac_verify_healthy_retries_binary_failure_then_succeeds()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_socket(root.path())?;
    let mut runner = MockCommandRunner::new();
    let mut sequence = Sequence::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    let version = version_request(root.path());
    runner
        .expect_run()
        .with(mockall::predicate::eq(version.clone()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(failure_output(1, "not yet")));
    runner
        .expect_run()
        .with(mockall::predicate::eq(version))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output("0.2.0\n")));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_owned_request(
            target_args("print"),
        )))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output("")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.verify_healthy("0.2.0");

    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_update_mac_verify_healthy_retries_launchctl_then_succeeds()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_socket(root.path())?;
    let mut runner = MockCommandRunner::new();
    let mut sequence = Sequence::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    let version = version_request(root.path());
    let print = launchctl_owned_request(target_args("print"));
    runner
        .expect_run()
        .with(mockall::predicate::eq(version.clone()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output("0.2.0\n")));
    runner
        .expect_run()
        .with(mockall::predicate::eq(print.clone()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(failure_output(1, "not loaded")));
    runner
        .expect_run()
        .with(mockall::predicate::eq(version))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output("0.2.0\n")));
    runner
        .expect_run()
        .with(mockall::predicate::eq(print))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(success_output("")));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.verify_healthy("0.2.0");

    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_update_mac_verify_healthy_socket_timeout_is_typed() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.verify_healthy("0.2.0");

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_verify_healthy_version_runner_error_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_socket(root.path())?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(version_request(root.path())))
        .times(1)
        .returning(|_| Err(UpdateError::ApplyFailed));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.verify_healthy("0.2.0");

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_update_mac_verify_healthy_launchctl_runner_error_is_typed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    create_socket(root.path())?;
    let mut runner = MockCommandRunner::new();
    runner
        .expect_run()
        .with(mockall::predicate::eq(id_request()))
        .times(1)
        .returning(|_| Ok(success_output(&format!("{TEST_UID}\n"))));
    runner
        .expect_run()
        .with(mockall::predicate::eq(version_request(root.path())))
        .times(1)
        .returning(|_| Ok(success_output("0.2.0\n")));
    runner
        .expect_run()
        .with(mockall::predicate::eq(launchctl_owned_request(
            target_args("print"),
        )))
        .times(1)
        .returning(|_| Err(UpdateError::ApplyFailed));
    let platform = test_platform(root.path(), runner, |_| {});

    let result = platform.verify_healthy("0.2.0");

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the update composition, the GitHub Releases client helpers
//! and the macOS platform implementation (RT93).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use cu_core::clock::MockClock;
use cu_core::update::UpdateError;
use cu_core::update::apply::{STAGING_PREFIX, UpdatePlatform, backup_path_for};
use cu_core::update::check::{DOWNLOADS_BASE_URL, RELEASES_LATEST_URL, asset_url, signature_url};
use cu_core::update::env::UpdateEnv;
use cu_core::update::fake::FakeUpdatePlatform;
use cu_core::update::state::{RecoveryPhase, UPDATE_RECOVERY_FILE, read_recovery_journal};

use super::{
    CheckOutcome, EMBEDDED_PUBLIC_KEY, GitHubReleases, MacUpdatePlatform, PrepareRequest,
    UpdateManager, UpdateService, app_bundle_from_exe, find_app_in_mount, parse_latest_version,
    request_headers, user_agent,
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

#[test]
fn test_update_mac_platform_apply_methods_are_unavailable_in_admin()
-> Result<(), Box<dyn std::error::Error>> {
    let platform = MacUpdatePlatform::new();
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("path");
    assert_eq!(platform.stop_agent(), Err(UpdateError::ApplyFailed));
    assert_eq!(
        platform.backup_bundle(&path, &path),
        Err(UpdateError::ApplyFailed)
    );
    assert_eq!(
        platform.swap_bundle(&path, &path),
        Err(UpdateError::ApplyFailed)
    );
    assert_eq!(
        platform.restore_backup(&path, &path),
        Err(UpdateError::ApplyFailed)
    );
    assert_eq!(platform.start_agent(), Err(UpdateError::ApplyFailed));
    assert_eq!(
        platform.verify_healthy("0.2.0"),
        Err(UpdateError::ApplyFailed)
    );
    assert_eq!(
        platform.cleanup(&path, &path),
        Err(UpdateError::ApplyFailed)
    );
    Ok(())
}

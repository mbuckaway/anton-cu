// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the pure update engine (RT93).
//!
//! The `up` module carries the parity-named tests; the remaining tests cover
//! every branch, match arm and `?` of `env`, `verify`, `check`, `state` and
//! `apply`.

use std::cell::RefCell;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::paths::FILE_MODE;

use super::UpdateError;
use super::apply::{
    STAGING_PREFIX, apply_prepared_update, backup_path_for, build_recovery_journal,
    create_staging_dir, remove_staging_dir,
};
use super::check::{
    FixtureFetcher, FixtureSource, ReleaseFetcher, ReleaseInfo, ReleaseSource, asset_name,
    asset_url, check_for_update, checksum_url, checksum_url_from_signature,
    download_verified_asset, parse_checksum_line, signature_url, verified_checksums,
    version_is_newer,
};
use super::env::{
    NO_UPDATE_CHECK_ENV, UPDATE_MANIFEST_ENV, UPDATE_STATE_DIR_ENV, UpdateEnv, update_env,
};
use super::fake::{FakeLeasePlatform, FakeUpdatePlatform, UpdateEvent};
use super::fence::{
    ACTIVITY_LEASE_FILE, LEASE_DIR, LEASE_FILE_MODE, LeaseError, RecordingActivityLease,
};
use super::state::{
    AUTO_UPGRADE_STATUS_FILE, AutoUpgradeStatus, FileIdentity, HelperIdentity, LegacyState,
    RecoveryPhase, UPDATE_RECOVERY_FILE, UPDATE_STATE_FILE, UpdateRecoveryJournal, UpdateState,
    ensure_state_dir, read_auto_upgrade_status, read_recovery_journal, read_update_state,
    remove_recovery_journal, write_auto_upgrade_status, write_private_file, write_recovery_journal,
    write_update_state,
};
use super::verify::{sha256_hex, verify_minisign, verify_sha256_bytes, verify_sha256_file};

const FIXTURE_ROOT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../cu-service/tests/fixtures/update"
);
const FIXTURE_PUBLIC_KEY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../cu-service/tests/fixtures/update/test-minisign.pub"
);
const FIXTURE_SUMS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../cu-service/tests/fixtures/update/SHA256SUMS"
);
const FIXTURE_SIGNATURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../cu-service/tests/fixtures/update/SHA256SUMS.minisig"
);
const FIXTURE_DMG_DIGEST: &str = "11936dd3bf9047b65c9d0409cf94767b0fd2ada149b065fe0e41bb2976f1558b";

fn fixture_root() -> PathBuf {
    PathBuf::from(FIXTURE_ROOT)
}

fn fixture_public_key() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    Ok(fs::read(FIXTURE_PUBLIC_KEY)?)
}

fn fixture_sums() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    Ok(fs::read(FIXTURE_SUMS)?)
}

fn fixture_signature() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    Ok(fs::read(FIXTURE_SIGNATURE)?)
}

fn fixture_info() -> Result<ReleaseInfo, Box<dyn std::error::Error>> {
    let source = FixtureSource::new(fixture_root());
    let fetcher = FixtureFetcher::new(fixture_root());
    let public_key = fixture_public_key()?;
    let info = check_for_update(&source, &fetcher, "0.1.0", &public_key)?
        .ok_or_else(|| std::io::Error::other("the fixture release must be newer than 0.1.0"))?;
    Ok(info)
}

fn copy_fixture_tree(target: &Path) -> Result<(), Box<dyn std::error::Error>> {
    fs::create_dir_all(target)?;
    for name in [
        "release.json",
        "SHA256SUMS",
        "SHA256SUMS.minisig",
        "anton-cu-0.2.0-arm64.dmg",
        "test-minisign.pub",
    ] {
        fs::copy(fixture_root().join(name), target.join(name))?;
    }
    Ok(())
}

fn mode_of(path: &Path) -> Result<u32, Box<dyn std::error::Error>> {
    Ok(fs::metadata(path)?.permissions().mode() & 0o777)
}

fn keys_of(value: &Value) -> Vec<String> {
    let mut keys: Vec<String> = value
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default();
    keys.sort();
    keys
}

fn journal_for(staging_app: &Path, destination: &Path, backup: &Path) -> UpdateRecoveryJournal {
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
            open_runtime_directory: staging_app.to_string_lossy().into_owned(),
        },
        phase: RecoveryPhase::BeforeSwap,
    }
}

fn truthy_values() -> [&'static str; 5] {
    ["1", "true", "TRUE", "Yes", "on"]
}

fn falsy_values() -> [&'static str; 6] {
    ["0", "false", "no", "off", "", "2"]
}

fn assert_truthy_values() {
    for value in truthy_values() {
        let env = update_env(|key| (key == NO_UPDATE_CHECK_ENV).then(|| value.to_owned()));
        assert!(env.no_check, "expected {value:?} to be truthy");
    }
}

fn assert_falsy_values() {
    for value in falsy_values() {
        let env = update_env(|key| (key == NO_UPDATE_CHECK_ENV).then(|| value.to_owned()));
        assert!(!env.no_check, "expected {value:?} to be falsy");
    }
}

fn assert_version_boundaries() {
    assert_eq!(version_is_newer("0.2.0", "0.1.0"), Ok(true));
    assert_eq!(version_is_newer("0.1.1", "0.1.0"), Ok(true));
    assert_eq!(version_is_newer("1.0.0", "0.99.99"), Ok(true));
    assert_eq!(version_is_newer("v0.2.0", "0.1.0"), Ok(true));
    assert_eq!(version_is_newer("0.1.0", "0.1.0"), Ok(false));
    assert_eq!(version_is_newer("0.1.0", "0.2.0"), Ok(false));
    assert_eq!(
        version_is_newer("1.0", "0.1.0"),
        Err(UpdateError::DownloadFailed)
    );
    assert_eq!(
        version_is_newer("0.2.x", "0.1.0"),
        Err(UpdateError::DownloadFailed)
    );
    assert_eq!(
        version_is_newer("0.2.0", "not-a-version"),
        Err(UpdateError::DownloadFailed)
    );
}

fn assert_checksum_parsing() {
    let sums = concat!(
        "0000000000000000000000000000000000000000000000000000000000000000  other.dmg\n",
        "11936dd3bf9047b65c9d0409cf94767b0fd2ada149b065fe0e41bb2976f1558b  anton-cu-0.2.0-arm64.dmg\n",
        "nothex  anton-cu-0.3.0-arm64.dmg\n",
        "1234  anton-cu-0.4.0-arm64.dmg\n",
    );
    assert_eq!(
        parse_checksum_line(sums, "anton-cu-0.2.0-arm64.dmg"),
        Some(FIXTURE_DMG_DIGEST.to_owned())
    );
    assert_eq!(parse_checksum_line(sums, "missing.dmg"), None);
    assert_eq!(parse_checksum_line(sums, "anton-cu-0.3.0-arm64.dmg"), None);
    assert_eq!(parse_checksum_line(sums, "anton-cu-0.4.0-arm64.dmg"), None);
}

fn banned_updater_tokens() -> [&'static str; 7] {
    [
        "sparkle",
        "tauri-plugin-updater",
        "self_update",
        "self-update",
        "autoupdater",
        "auto-updater",
        "update-informer",
    ]
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn candidate_manifests(root: &Path) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let mut manifests = vec![root.join("Cargo.toml"), root.join("Cargo.lock")];
    let mut entries: Vec<PathBuf> = fs::read_dir(root.join("crates"))?
        .map(|entry| entry.map(|item| item.path().join("Cargo.toml")))
        .collect::<Result<Vec<_>, _>>()?;
    entries.sort();
    manifests.extend(entries.into_iter().filter(|path| path.is_file()));
    Ok(manifests)
}

fn banned_manifest_matches(root: &Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut matches = Vec::new();
    for path in candidate_manifests(root)? {
        let lowered = fs::read_to_string(&path)?.to_ascii_lowercase();
        for token in banned_updater_tokens() {
            if lowered.contains(token) {
                matches.push(format!("{}: {token}", path.display()));
            }
        }
    }
    Ok(matches)
}

fn env_source() -> Result<String, Box<dyn std::error::Error>> {
    Ok(fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/update/env.rs"
    ))?)
}

fn assert_journal_keys() -> Result<(), Box<dyn std::error::Error>> {
    let journal = UpdateRecoveryJournal {
        owner_pid: 7,
        owner_started_at: 123.5,
        backup: "/tmp/backup".to_owned(),
        destination: "/Applications/AntonCU.app".to_owned(),
        previous_app: Some("/Applications/AntonCU.app".to_owned()),
        original: Some(FileIdentity {
            device: json!(1),
            inode: json!(2),
            birth_seconds: json!(3.0),
            open_runtime_directory: "/Applications/AntonCU.app".to_owned(),
        }),
        candidate: FileIdentity {
            device: json!(4),
            inode: json!(5),
            birth_seconds: json!(6.0),
            open_runtime_directory: "/tmp/staged/AntonCU.app".to_owned(),
        },
        phase: RecoveryPhase::BeforeSwap,
    };
    let value = serde_json::to_value(&journal)?;
    assert_eq!(
        keys_of(&value),
        vec![
            "backup",
            "candidate",
            "destination",
            "original",
            "ownerPID",
            "ownerStartedAt",
            "phase",
            "previousApp",
        ]
    );
    let identity = serde_json::to_value(&journal.candidate)?;
    assert_eq!(
        keys_of(&identity),
        vec!["birthSeconds", "device", "inode", "open-runtime-directory",]
    );
    assert_eq!(value["ownerPID"], json!(7));
    assert_eq!(value["ownerStartedAt"], json!(123.5));
    assert_eq!(value["phase"], json!("beforeSwap"));
    let minimal = UpdateRecoveryJournal {
        previous_app: None,
        original: None,
        ..journal
    };
    let minimal_value = serde_json::to_value(&minimal)?;
    assert_eq!(
        keys_of(&minimal_value),
        vec![
            "backup",
            "candidate",
            "destination",
            "ownerPID",
            "ownerStartedAt",
            "phase"
        ]
    );
    Ok(())
}

fn assert_phase_names() -> Result<(), Box<dyn std::error::Error>> {
    let phases = [
        (RecoveryPhase::BeforeSwap, "beforeSwap"),
        (RecoveryPhase::NewServicePending, "newServicePending"),
        (RecoveryPhase::RollbackPending, "rollbackPending"),
        (RecoveryPhase::Committed, "committed"),
    ];
    for (phase, raw) in phases {
        assert_eq!(serde_json::to_value(phase)?, json!(raw));
        let parsed: RecoveryPhase = serde_json::from_value(json!(raw))?;
        assert_eq!(parsed, phase);
    }
    assert!(serde_json::from_value::<RecoveryPhase>(json!("unknown")).is_err());
    Ok(())
}

fn assert_auto_status_shapes() -> Result<(), Box<dyn std::error::Error>> {
    let succeeded = AutoUpgradeStatus::succeeded("ok");
    let failed = AutoUpgradeStatus::failed("bad");
    assert_eq!(
        serde_json::to_value(&succeeded)?,
        json!({"succeeded": {"_0": "ok"}})
    );
    assert_eq!(
        serde_json::to_value(&failed)?,
        json!({"failed": {"_0": "bad"}})
    );
    assert_eq!(
        serde_json::from_value::<AutoUpgradeStatus>(json!({"succeeded": {"_0": "ok"}}))?,
        succeeded
    );
    assert_eq!(
        serde_json::from_value::<AutoUpgradeStatus>(json!({"failed": {"_0": "bad"}}))?,
        failed
    );
    Ok(())
}

type StagedApply = (FakeUpdatePlatform, PathBuf, PathBuf, PathBuf, PathBuf);

fn setup_staged_apply(root: &Path) -> Result<StagedApply, Box<dyn std::error::Error>> {
    let state_dir = root.join("state");
    let destination = root.join("Applications/AntonCU.app");
    let staging_dir = create_staging_dir(root)?;
    let staging = staging_dir.join("AntonCU.app");
    fs::create_dir_all(destination.join("Contents"))?;
    fs::write(destination.join("Contents/marker.txt"), "old")?;
    fs::create_dir_all(staging.join("Contents"))?;
    fs::write(staging.join("Contents/marker.txt"), "new")?;
    ensure_state_dir(&state_dir)?;
    let backup = backup_path_for(&destination)?;
    let journal = journal_for(&staging, &destination, &backup);
    write_recovery_journal(&state_dir, &journal)?;
    let journal_path = state_dir.join(UPDATE_RECOVERY_FILE);
    let platform =
        FakeUpdatePlatform::new(parent_app(&destination)).with_journal_path(&journal_path);
    Ok((platform, state_dir, destination, backup, staging_dir))
}

fn parent_app(destination: &Path) -> PathBuf {
    destination
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| destination.to_path_buf())
}

fn assert_apply_rolls_back(failure: UpdateEvent) -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let (platform, state_dir, destination, backup, staging_dir) = setup_staged_apply(root.path())?;
    let platform = platform.with_failure(failure);
    let result = apply_prepared_update(&platform, &state_dir, "0.2.0");
    let events = platform.events();
    assert_eq!(result, Err(UpdateError::ApplyFailed));
    assert!(events.contains(&UpdateEvent::Restore), "events: {events:?}");
    assert!(
        !events.contains(&UpdateEvent::Cleanup),
        "events: {events:?}"
    );
    assert!(destination.is_dir());
    assert!(state_dir.join(UPDATE_RECOVERY_FILE).is_file());
    assert!(backup.is_dir());
    assert!(staging_dir.is_dir());
    Ok(())
}

fn assert_bad_release_trees() -> Result<(), Box<dyn std::error::Error>> {
    let public_key = fixture_public_key()?;

    let missing_release = tempfile::TempDir::new()?;
    let source = FixtureSource::new(missing_release.path());
    let fetcher = FixtureFetcher::new(missing_release.path());
    assert_eq!(
        check_for_update(&source, &fetcher, "0.1.0", &public_key),
        Err(UpdateError::DownloadFailed)
    );

    let invalid_release = tempfile::TempDir::new()?;
    fs::write(invalid_release.path().join("release.json"), "{not json")?;
    let source = FixtureSource::new(invalid_release.path());
    assert_eq!(
        source.latest_version("0.1.0"),
        Err(UpdateError::DownloadFailed)
    );

    let missing_tag = tempfile::TempDir::new()?;
    fs::write(missing_tag.path().join("release.json"), "{}")?;
    let source = FixtureSource::new(missing_tag.path());
    assert_eq!(
        source.latest_version("0.1.0"),
        Err(UpdateError::DownloadFailed)
    );

    let bad_sig = tempfile::TempDir::new()?;
    copy_fixture_tree(bad_sig.path())?;
    fs::write(bad_sig.path().join("SHA256SUMS.minisig"), "not a signature")?;
    let source = FixtureSource::new(bad_sig.path());
    let fetcher = FixtureFetcher::new(bad_sig.path());
    assert_eq!(
        check_for_update(&source, &fetcher, "0.1.0", &public_key),
        Err(UpdateError::SignatureMismatch)
    );

    let missing_asset_line = tempfile::TempDir::new()?;
    copy_fixture_tree(missing_asset_line.path())?;
    fs::write(
        missing_asset_line.path().join("release.json"),
        "{\"tag_name\":\"v0.3.0\"}",
    )?;
    let source = FixtureSource::new(missing_asset_line.path());
    let fetcher = FixtureFetcher::new(missing_asset_line.path());
    assert_eq!(
        check_for_update(&source, &fetcher, "0.1.0", &public_key),
        Err(UpdateError::ChecksumMismatch)
    );
    Ok(())
}

fn assert_verified_asset_paths() -> Result<(), Box<dyn std::error::Error>> {
    let public_key = fixture_public_key()?;
    let fetcher = FixtureFetcher::new(fixture_root());
    let sig_url = signature_url("0.2.0");
    let asset = asset_url("0.2.0");

    let bytes =
        download_verified_asset(&fetcher, &sig_url, &asset, FIXTURE_DMG_DIGEST, &public_key)?;
    assert_eq!(
        bytes,
        fs::read(fixture_root().join("anton-cu-0.2.0-arm64.dmg"))?
    );

    assert_eq!(
        download_verified_asset(
            &fetcher,
            &sig_url,
            &asset,
            "0000000000000000000000000000000000000000000000000000000000000000",
            &public_key,
        ),
        Err(UpdateError::ChecksumMismatch)
    );
    assert_eq!(
        download_verified_asset(
            &fetcher,
            &sig_url,
            "https://github.com/mbuckaway/anton-cu/releases/download/v0.2.0/..",
            FIXTURE_DMG_DIGEST,
            &public_key,
        ),
        Err(UpdateError::DownloadFailed)
    );
    assert_eq!(
        download_verified_asset(
            &fetcher,
            "https://example.invalid/SHA256SUMS",
            &asset,
            FIXTURE_DMG_DIGEST,
            &public_key,
        ),
        Err(UpdateError::SignatureMismatch)
    );
    assert_eq!(
        verified_checksums(&fetcher, &sig_url, &public_key),
        Ok(fs::read_to_string(FIXTURE_SUMS)?)
    );
    Ok(())
}

fn assert_staging_dir_and_backup_helpers() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let staging = create_staging_dir(root.path())?;
    let name = staging
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    assert!(name.starts_with(STAGING_PREFIX), "staging name: {name}");
    assert_eq!(mode_of(&staging)?, 0o700);

    let blocker = root.path().join("blocker");
    fs::write(&blocker, "file")?;
    assert_eq!(
        create_staging_dir(&blocker),
        Err(UpdateError::StagingFailed)
    );

    assert_eq!(
        backup_path_for(Path::new("/Applications/AntonCU.app")),
        Ok(PathBuf::from("/Applications/AntonCU.app.update-backup"))
    );
    assert_eq!(
        backup_path_for(Path::new("/")),
        Err(UpdateError::StagingFailed)
    );
    Ok(())
}

fn assert_private_file_and_state_errors() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("private.bin");
    write_private_file(&path, b"data")?;
    assert_eq!(fs::read(&path)?, b"data");
    assert_eq!(mode_of(&path)?, FILE_MODE);

    let blocker = root.path().join("blocker");
    fs::write(&blocker, "file")?;
    assert_eq!(
        write_private_file(&blocker.join("child"), b"data"),
        Err(UpdateError::StagingFailed)
    );
    assert_eq!(
        write_update_state(&blocker, &UpdateState::new("0.2.0", 1.0, None)),
        Err(UpdateError::StagingFailed)
    );

    let dir = root.path().join("state");
    ensure_state_dir(&dir)?;
    assert_eq!(mode_of(&dir)?, 0o700);
    ensure_state_dir(&dir)?;
    assert_eq!(read_update_state(&dir)?, None);
    assert_eq!(read_recovery_journal(&dir)?, None);
    assert_eq!(read_auto_upgrade_status(&dir)?, None);
    remove_recovery_journal(&dir)?;

    fs::write(dir.join(UPDATE_STATE_FILE), "{bad")?;
    assert_eq!(read_update_state(&dir), Err(UpdateError::SchemaUnreadable));
    fs::write(dir.join(UPDATE_RECOVERY_FILE), "{bad")?;
    assert_eq!(
        read_recovery_journal(&dir),
        Err(UpdateError::SchemaUnreadable)
    );
    fs::write(dir.join(AUTO_UPGRADE_STATUS_FILE), "{bad")?;
    assert_eq!(
        read_auto_upgrade_status(&dir),
        Err(UpdateError::SchemaUnreadable)
    );
    Ok(())
}

fn assert_state_round_trips() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let state = UpdateState::new("0.2.0", 1_700_000_000.5, Some("github".to_owned()));
    write_update_state(root.path(), &state)?;
    assert_eq!(read_update_state(root.path())?, Some(state.clone()));
    assert_eq!(mode_of(&root.path().join(UPDATE_STATE_FILE))?, 0o600);
    let value: Value = serde_json::from_slice(&fs::read(root.path().join(UPDATE_STATE_FILE))?)?;
    assert_eq!(
        keys_of(&value),
        vec!["checkedAt", "latestVersion", "sourceID"]
    );
    assert_eq!(value["latestVersion"], json!("0.2.0"));
    assert_eq!(value["checkedAt"], json!(1_700_000_000.5));
    assert_eq!(value["sourceID"], json!("github"));

    let minimal = UpdateState::new("0.2.0", 1.0, None);
    let value = serde_json::to_value(&minimal)?;
    assert_eq!(keys_of(&value), vec!["checkedAt", "latestVersion"]);

    let status = AutoUpgradeStatus::failed("disk full");
    write_auto_upgrade_status(root.path(), &status)?;
    assert_eq!(read_auto_upgrade_status(root.path())?, Some(status));
    assert_eq!(mode_of(&root.path().join(AUTO_UPGRADE_STATUS_FILE))?, 0o600);
    Ok(())
}

fn assert_apply_error_paths() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let platform = FakeUpdatePlatform::new(root.path());

    let missing = root.path().join("missing-state");
    ensure_state_dir(&missing)?;
    assert_eq!(
        apply_prepared_update(&platform, &missing, "0.2.0"),
        Err(UpdateError::NotPrepared)
    );

    let corrupt = root.path().join("corrupt-state");
    ensure_state_dir(&corrupt)?;
    fs::write(corrupt.join(UPDATE_RECOVERY_FILE), "{bad")?;
    assert_eq!(
        apply_prepared_update(&platform, &corrupt, "0.2.0"),
        Err(UpdateError::SchemaUnreadable)
    );

    assert_apply_rolls_back(UpdateEvent::Swap)?;
    assert_apply_rolls_back(UpdateEvent::Healthy)?;
    assert_apply_rolls_back(UpdateEvent::Restart)?;
    Ok(())
}

fn assert_apply_backup_and_stop_failures() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let (platform, state_dir, _destination, _backup, _staging) = setup_staged_apply(root.path())?;
    let platform = platform.with_failure(UpdateEvent::Stop);
    assert_eq!(
        apply_prepared_update(&platform, &state_dir, "0.2.0"),
        Err(UpdateError::ApplyFailed)
    );
    assert_eq!(platform.events(), vec![UpdateEvent::Stop]);

    let root = tempfile::TempDir::new()?;
    let (platform, state_dir, _destination, _backup, _staging) = setup_staged_apply(root.path())?;
    let platform = platform.with_failure(UpdateEvent::Backup);
    assert_eq!(
        apply_prepared_update(&platform, &state_dir, "0.2.0"),
        Err(UpdateError::ApplyFailed)
    );
    assert_eq!(
        platform.events(),
        vec![UpdateEvent::Stop, UpdateEvent::Backup, UpdateEvent::Restart]
    );
    Ok(())
}

fn assert_apply_cleanup_failure() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let (platform, state_dir, _destination, _backup, staging_dir) =
        setup_staged_apply(root.path())?;
    let platform = platform.with_failure(UpdateEvent::Cleanup);
    assert_eq!(
        apply_prepared_update(&platform, &state_dir, "0.2.0"),
        Err(UpdateError::ApplyFailed)
    );
    assert_eq!(
        platform.events(),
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
    assert!(staging_dir.is_dir());
    Ok(())
}

fn assert_error_cases() {
    let cases = [
        (
            UpdateError::SignatureMismatch,
            "update_signature_mismatch",
            "the update signature did not verify",
        ),
        (
            UpdateError::ChecksumMismatch,
            "update_checksum_mismatch",
            "the update checksum did not match",
        ),
        (
            UpdateError::DownloadFailed,
            "update_download_failed",
            "the update download failed",
        ),
        (
            UpdateError::StagingFailed,
            "update_staging_failed",
            "the update could not be staged",
        ),
        (
            UpdateError::ApplyFailed,
            "update_apply_failed",
            "the update could not be applied",
        ),
        (
            UpdateError::SchemaUnreadable,
            "update_schema_unreadable",
            "the update state schema could not be read",
        ),
        (
            UpdateError::BlockedRecording,
            "update_blocked_recording",
            "a recording is live; the update is blocked",
        ),
        (
            UpdateError::BlockedOperation,
            "update_blocked_operation",
            "an operation is in flight; the update is blocked",
        ),
        (
            UpdateError::NotPrepared,
            "update_not_prepared",
            "no prepared update exists",
        ),
    ];
    for (error, code, message) in cases {
        assert_eq!(error.error_code(), code);
        assert_eq!(error.message(), message);
        assert_eq!(error.to_string(), message);
    }
}

#[test]
fn test_update_error_codes_cover_every_variant() {
    assert_error_cases();
    let boxed: Box<dyn std::error::Error> = Box::new(UpdateError::NotPrepared);
    assert_eq!(boxed.to_string(), "no prepared update exists");
}

#[test]
fn test_env_missing_keys_returns_defaults() {
    let env = update_env(|_| None);
    assert_eq!(env, UpdateEnv::default());
}

#[test]
fn test_env_truthy_no_check_values() {
    assert_truthy_values();
}

#[test]
fn test_env_falsy_no_check_values() {
    assert_falsy_values();
}

#[test]
fn test_env_empty_manifest_and_state_dir_are_ignored() {
    let env = update_env(|key| match key {
        UPDATE_MANIFEST_ENV | UPDATE_STATE_DIR_ENV => Some(String::new()),
        _ => None,
    });
    assert_eq!(env.manifest, None);
    assert_eq!(env.state_dir, None);
    assert!(!env.no_check);
}

#[test]
fn test_env_kimi_cu_and_unsigned_keys_are_ignored() {
    let keys = [
        "KIMI_CU_UPDATE_MANIFEST",
        "KIMI_CU_UPDATE_STATE_DIR",
        "KIMI_CU_NO_UPDATE_CHECK",
        "KIMICU_SETUP_ALLOW_UNSIGNED",
        "ANTON_CU_ALLOW_UNSIGNED_PEERS",
    ];
    let env = update_env(|key| keys.contains(&key).then(|| "/tmp/ignored".to_owned()));
    assert_eq!(env, UpdateEnv::default());
}

#[test]
fn test_verify_sha256_hex_of_abc() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn test_verify_sha256_bytes_accepts_upper_case_hex() {
    assert_eq!(
        verify_sha256_bytes(
            b"abc",
            "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
        ),
        Ok(())
    );
}

#[test]
fn test_verify_sha256_bytes_rejects_mismatch() {
    assert_eq!(
        verify_sha256_bytes(b"abc", "00"),
        Err(UpdateError::ChecksumMismatch)
    );
}

#[test]
fn test_verify_sha256_file_reads_and_hashes() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let path = root.path().join("data");
    fs::write(&path, b"abc")?;
    assert_eq!(
        verify_sha256_file(
            &path,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        ),
        Ok(())
    );
    assert_eq!(
        verify_sha256_file(&path, "00"),
        Err(UpdateError::ChecksumMismatch)
    );
    assert_eq!(
        verify_sha256_file(&root.path().join("missing"), "00"),
        Err(UpdateError::DownloadFailed)
    );
    Ok(())
}

#[test]
fn test_verify_minisign_accepts_fixture_signature() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        verify_minisign(
            &fixture_sums()?,
            &fixture_signature()?,
            &fixture_public_key()?
        ),
        Ok(())
    );
    Ok(())
}

#[test]
fn test_verify_minisign_rejects_tampered_data() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        verify_minisign(b"tampered", &fixture_signature()?, &fixture_public_key()?),
        Err(UpdateError::SignatureMismatch)
    );
    Ok(())
}

#[test]
fn test_verify_minisign_rejects_invalid_signature_text() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        verify_minisign(&fixture_sums()?, b"not a signature", &fixture_public_key()?),
        Err(UpdateError::SignatureMismatch)
    );
    Ok(())
}

#[test]
fn test_verify_minisign_rejects_invalid_public_key() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        verify_minisign(&fixture_sums()?, &fixture_signature()?, b"not a key"),
        Err(UpdateError::SignatureMismatch)
    );
    Ok(())
}

#[test]
fn test_verify_minisign_rejects_non_utf8_bytes() {
    assert_eq!(
        verify_minisign(&[0xFF], &[0xFF], &[0xFF]),
        Err(UpdateError::SignatureMismatch)
    );
}

#[test]
fn test_check_urls_are_deterministic() {
    assert_eq!(asset_name("0.2.0"), "anton-cu-0.2.0-arm64.dmg");
    assert_eq!(
        asset_url("0.2.0"),
        "https://github.com/mbuckaway/anton-cu/releases/download/v0.2.0/anton-cu-0.2.0-arm64.dmg"
    );
    assert_eq!(
        signature_url("0.2.0"),
        "https://github.com/mbuckaway/anton-cu/releases/download/v0.2.0/SHA256SUMS.minisig"
    );
    assert_eq!(
        checksum_url("0.2.0"),
        "https://github.com/mbuckaway/anton-cu/releases/download/v0.2.0/SHA256SUMS"
    );
    assert_eq!(
        checksum_url_from_signature(
            "https://github.com/mbuckaway/anton-cu/releases/download/v0.2.0/SHA256SUMS.minisig"
        ),
        Ok("https://github.com/mbuckaway/anton-cu/releases/download/v0.2.0/SHA256SUMS")
    );
    assert_eq!(
        checksum_url_from_signature("https://example.invalid/SHA256SUMS"),
        Err(UpdateError::SignatureMismatch)
    );
}

#[test]
fn test_check_version_comparison_boundaries() {
    assert_version_boundaries();
}

#[test]
fn test_check_checksum_line_parser_handles_other_and_malformed_lines() {
    assert_checksum_parsing();
}

#[test]
fn test_check_fixture_source_and_fetcher_resolve_release() -> Result<(), Box<dyn std::error::Error>>
{
    let source = FixtureSource::new(fixture_root());
    let fetcher = FixtureFetcher::new(fixture_root());
    assert_eq!(source.latest_version("0.1.0"), Ok(Some("0.2.0".to_owned())));
    assert_eq!(source.latest_version("0.2.0"), Ok(None));
    assert_eq!(source.latest_version("0.3.0"), Ok(None));
    assert_eq!(
        fetcher.fetch(&asset_url("0.2.0"))?,
        fs::read(fixture_root().join("anton-cu-0.2.0-arm64.dmg"))?
    );
    assert_eq!(
        fetcher.fetch("https://github.com/mbuckaway/anton-cu/releases/download/v0.2.0/missing"),
        Err(UpdateError::DownloadFailed)
    );
    assert_eq!(
        fetcher.fetch("https://github.com/mbuckaway/anton-cu/releases/download/v0.2.0/.."),
        Err(UpdateError::DownloadFailed)
    );
    assert_eq!(
        fetcher.fetch("https://example.invalid/"),
        Err(UpdateError::DownloadFailed)
    );
    Ok(())
}

#[test]
fn test_check_for_update_returns_verified_release_info() -> Result<(), Box<dyn std::error::Error>> {
    let info = fixture_info()?;
    assert_eq!(info.version, "0.2.0");
    assert_eq!(info.asset_url, asset_url("0.2.0"));
    assert_eq!(info.sha256, FIXTURE_DMG_DIGEST);
    assert_eq!(info.signature_url, signature_url("0.2.0"));
    Ok(())
}

#[test]
fn test_check_for_update_returns_none_when_up_to_date() -> Result<(), Box<dyn std::error::Error>> {
    let source = FixtureSource::new(fixture_root());
    let fetcher = FixtureFetcher::new(fixture_root());
    let public_key = fixture_public_key()?;
    assert_eq!(
        check_for_update(&source, &fetcher, "0.2.0", &public_key),
        Ok(None)
    );
    Ok(())
}

#[test]
fn test_check_for_update_rejects_bad_release_trees() -> Result<(), Box<dyn std::error::Error>> {
    assert_bad_release_trees()
}

#[test]
fn test_check_download_verified_asset_covers_mismatches() -> Result<(), Box<dyn std::error::Error>>
{
    assert_verified_asset_paths()
}

#[test]
fn test_state_schema_round_trips_and_modes() -> Result<(), Box<dyn std::error::Error>> {
    assert_state_round_trips()
}

#[test]
fn test_state_recovery_journal_keys_and_phase_values() -> Result<(), Box<dyn std::error::Error>> {
    assert_journal_keys()?;
    assert_phase_names()
}

#[test]
fn test_state_auto_upgrade_status_shapes() -> Result<(), Box<dyn std::error::Error>> {
    assert_auto_status_shapes()
}

#[test]
fn test_state_helper_identity_round_trips() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let identity = HelperIdentity {
        pid: 42,
        owner_started_at: 1_700_000_000.25,
    };

    // Act
    let value = serde_json::to_value(&identity)?;
    let parsed: HelperIdentity = serde_json::from_value(value.clone())?;

    // Assert
    assert_eq!(
        keys_of(&value),
        vec!["ownerStartedAt", "pid"],
        "helper identity keys match HelperIdentity.CodingKeys"
    );
    assert_eq!(
        value,
        json!({"pid": 42, "ownerStartedAt": 1_700_000_000.25})
    );
    assert_eq!(parsed, identity);
    Ok(())
}

#[test]
fn test_state_legacy_state_round_trips() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let legacy = LegacyState {
        owner_pid: 42,
        owner_started_at: 1_700_000_000.25,
        backup: "/tmp/AntonCU.app.update-backup".to_owned(),
        destination: "/Applications/AntonCU.app".to_owned(),
        phase: RecoveryPhase::BeforeSwap,
        target_version: "0.2.0".to_owned(),
    };

    // Act
    let value = serde_json::to_value(&legacy)?;
    let parsed: LegacyState = serde_json::from_value(value.clone())?;

    // Assert
    assert_eq!(
        keys_of(&value),
        vec![
            "backup",
            "destination",
            "ownerPID",
            "ownerStartedAt",
            "phase",
            "targetVersion",
        ],
        "legacy state keys match LegacyState.CodingKeys"
    );
    assert_eq!(value["ownerPID"], json!(42));
    assert_eq!(value["phase"], json!("beforeSwap"));
    assert_eq!(value["targetVersion"], json!("0.2.0"));
    assert_eq!(parsed, legacy);
    Ok(())
}

#[test]
fn test_state_write_helpers_and_error_paths() -> Result<(), Box<dyn std::error::Error>> {
    assert_private_file_and_state_errors()
}

#[test]
fn test_apply_staging_dir_and_backup_path_helpers() -> Result<(), Box<dyn std::error::Error>> {
    assert_staging_dir_and_backup_helpers()
}

#[test]
fn test_apply_build_recovery_journal_fields() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let destination = root.path().join("AntonCU.app");
    let staged = root.path().join("staged/AntonCU.app");
    let backup = backup_path_for(&destination)?;
    fs::create_dir_all(&destination)?;
    fs::create_dir_all(&staged)?;
    let platform = FakeUpdatePlatform::new(root.path());
    let journal = build_recovery_journal(
        &platform,
        &destination,
        &backup,
        &staged,
        99,
        1_700_000_000.0,
    )?;
    assert_eq!(journal.owner_pid, 99);
    assert_eq!(journal.owner_started_at, 1_700_000_000.0);
    assert_eq!(journal.backup, backup.to_string_lossy());
    assert_eq!(journal.destination, destination.to_string_lossy());
    assert_eq!(
        journal.previous_app.as_deref(),
        Some(destination.to_string_lossy().as_ref())
    );
    assert_eq!(
        journal.candidate.open_runtime_directory,
        staged.to_string_lossy()
    );
    assert_eq!(
        journal
            .original
            .as_ref()
            .map(|id| id.open_runtime_directory.clone()),
        Some(destination.to_string_lossy().into_owned())
    );
    assert_eq!(journal.phase, RecoveryPhase::BeforeSwap);

    let missing_staged = root.path().join("missing-app");
    assert_eq!(
        build_recovery_journal(&platform, &destination, &backup, &missing_staged, 99, 1.0,),
        Err(UpdateError::StagingFailed)
    );
    assert_eq!(
        build_recovery_journal(&platform, Path::new("/"), &backup, &staged, 99, 1.0,),
        Err(UpdateError::StagingFailed)
    );
    Ok(())
}

#[test]
fn test_apply_success_records_ordered_events_and_cleans_up()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let (platform, state_dir, destination, backup, staging_dir) = setup_staged_apply(root.path())?;
    let result = apply_prepared_update(&platform, &state_dir, "0.2.0");
    assert_eq!(result, Ok(()));
    assert_eq!(
        platform.events(),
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
        fs::read_to_string(destination.join("Contents/marker.txt"))?,
        "new"
    );
    assert!(!backup.exists());
    assert!(!state_dir.join(UPDATE_RECOVERY_FILE).exists());
    assert!(!staging_dir.exists());
    Ok(())
}

#[test]
fn test_apply_staging_cleanup_removes_prefixed_directory() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    let staging_dir = create_staging_dir(root.path())?;
    let staged = staging_dir.join("AntonCU.app");
    fs::create_dir_all(&staged)?;
    fs::write(staged.join("marker.txt"), "new")?;

    let result = remove_staging_dir(&staged);

    assert_eq!(result, Ok(()));
    assert!(!staging_dir.exists());
    Ok(())
}

#[test]
fn test_apply_staging_cleanup_keeps_unprefixed_directory() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    let staging_dir = root.path().join("staging");
    let staged = staging_dir.join("AntonCU.app");
    fs::create_dir_all(&staged)?;

    let result = remove_staging_dir(&staged);

    assert_eq!(result, Ok(()));
    assert!(staging_dir.is_dir());
    Ok(())
}

#[test]
fn test_apply_staging_cleanup_missing_directory_is_ok() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let staged = root.path().join("kimi-cu-upgrade-missing/AntonCU.app");

    let result = remove_staging_dir(&staged);

    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_apply_staging_cleanup_root_path_is_ok() {
    let result = remove_staging_dir(Path::new("/"));

    assert_eq!(result, Ok(()));
}

#[test]
fn test_apply_staging_cleanup_removal_failure_is_typed() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let blocker = root.path().join("kimi-cu-upgrade-file");
    fs::write(&blocker, b"file")?;
    let staged = blocker.join("AntonCU.app");

    let result = remove_staging_dir(&staged);

    assert_eq!(result, Err(UpdateError::ApplyFailed));
    Ok(())
}

#[test]
fn test_apply_missing_and_corrupt_journal_errors() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let platform = FakeUpdatePlatform::new(root.path());
    let missing = root.path().join("missing-state");
    ensure_state_dir(&missing)?;
    assert_eq!(
        apply_prepared_update(&platform, &missing, "0.2.0"),
        Err(UpdateError::NotPrepared)
    );
    let corrupt = root.path().join("corrupt-state");
    ensure_state_dir(&corrupt)?;
    fs::write(corrupt.join(UPDATE_RECOVERY_FILE), "{bad")?;
    assert_eq!(
        apply_prepared_update(&platform, &corrupt, "0.2.0"),
        Err(UpdateError::SchemaUnreadable)
    );
    Ok(())
}

#[test]
fn test_apply_forced_failures_roll_back_and_restart() -> Result<(), Box<dyn std::error::Error>> {
    assert_apply_error_paths()
}

#[test]
fn test_apply_stop_and_backup_failures_are_typed() -> Result<(), Box<dyn std::error::Error>> {
    assert_apply_backup_and_stop_failures()
}

#[test]
fn test_apply_cleanup_failure_is_typed_without_rollback() -> Result<(), Box<dyn std::error::Error>>
{
    assert_apply_cleanup_failure()
}

#[test]
fn test_apply_forced_failure_restores_previous_bundle_content()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let (platform, state_dir, destination, _backup, _staging) = setup_staged_apply(root.path())?;
    let platform = platform.with_failure(UpdateEvent::Healthy);
    assert_eq!(
        apply_prepared_update(&platform, &state_dir, "0.2.0"),
        Err(UpdateError::ApplyFailed)
    );
    assert_eq!(
        fs::read_to_string(destination.join("Contents/marker.txt"))?,
        "old"
    );
    Ok(())
}

#[test]
fn test_apply_healthy_failure_rolls_back_and_restarts_restored_agent()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let (platform, state_dir, destination, _backup, _staging) = setup_staged_apply(root.path())?;
    let platform = platform.with_failure(UpdateEvent::Healthy);
    let result = apply_prepared_update(&platform, &state_dir, "0.2.0");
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
        fs::read_to_string(destination.join("Contents/marker.txt"))?,
        "old"
    );
    Ok(())
}

#[test]
fn test_apply_restart_failure_rolls_back_and_restarts_restored_agent()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let (platform, state_dir, _destination, _backup, _staging) = setup_staged_apply(root.path())?;
    let platform = platform.with_failure(UpdateEvent::Restart);
    let result = apply_prepared_update(&platform, &state_dir, "0.2.0");
    assert_eq!(result, Err(UpdateError::ApplyFailed));
    assert_eq!(
        platform.events(),
        vec![
            UpdateEvent::Stop,
            UpdateEvent::Backup,
            UpdateEvent::Journal,
            UpdateEvent::Swap,
            UpdateEvent::Restart,
            UpdateEvent::Restore,
            UpdateEvent::Restart,
        ]
    );
    Ok(())
}

#[test]
fn test_apply_journal_reports_updated_phases_on_failure() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    let (platform, state_dir, _destination, _backup, _staging) = setup_staged_apply(root.path())?;
    let platform = platform.with_failure(UpdateEvent::Healthy);
    assert_eq!(
        apply_prepared_update(&platform, &state_dir, "0.2.0"),
        Err(UpdateError::ApplyFailed)
    );
    let journal = read_recovery_journal(&state_dir)?
        .ok_or_else(|| std::io::Error::other("journal was removed"))?;
    assert_eq!(journal.phase, RecoveryPhase::RollbackPending);
    assert!(journal.original.is_some());
    Ok(())
}

fn lease_dir_path(state_dir: &Path) -> PathBuf {
    state_dir.join(LEASE_DIR)
}

fn lease_file_path(state_dir: &Path) -> PathBuf {
    lease_dir_path(state_dir).join(ACTIVITY_LEASE_FILE)
}

fn read_lease_value(path: &Path) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

fn write_lease_value(path: &Path, value: &Value) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, serde_json::to_vec(value)?)?;
    Ok(())
}

fn assert_lease_error_matrix() {
    let cases = [
        (
            LeaseError::RecordingActive,
            "update_apply_failed",
            "a recording lease is already active",
        ),
        (
            LeaseError::MaintenanceActive,
            "update_apply_failed",
            "a maintenance lease is already active",
        ),
        (
            LeaseError::BlockedByRecording,
            "update_blocked_recording",
            "a recording is live; the update is blocked",
        ),
        (
            LeaseError::BlockedByOperation,
            "update_blocked_operation",
            "another maintenance operation is active",
        ),
        (
            LeaseError::InvalidDescriptor,
            "update_apply_failed",
            "the inherited maintenance descriptor is invalid",
        ),
        (
            LeaseError::Io,
            "update_apply_failed",
            "the activity lease operation failed",
        ),
    ];
    for (error, code, message) in cases {
        assert_eq!(error.error_code(), code);
        assert_eq!(error.message(), message);
        assert_eq!(error.to_string(), message);
    }
}

#[test]
fn test_fence_acquire_recording_writes_private_owner_file() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    let platform = FakeLeasePlatform::new(100, 501);
    let lease = RecordingActivityLease::acquire_recording(root.path(), &platform)?;
    let directory = lease_dir_path(root.path());
    let path = lease_file_path(root.path());
    assert_eq!(mode_of(&directory)?, 0o700);
    assert_eq!(mode_of(&path)?, LEASE_FILE_MODE);
    let owner = read_lease_value(&path)?;
    assert_eq!(keys_of(&owner), vec!["kind", "pid", "startedAt", "uid"]);
    assert_eq!(owner["kind"], json!("recording"));
    assert_eq!(owner["pid"], json!(100));
    assert_eq!(owner["uid"], json!(501));
    let started_at = owner["startedAt"]
        .as_f64()
        .ok_or_else(|| std::io::Error::other("startedAt is not a number"))?;
    assert!(started_at > 0.0);
    let entries: Vec<String> = fs::read_dir(&directory)?
        .map(|entry| entry.map(|item| item.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(entries, vec![ACTIVITY_LEASE_FILE.to_owned()]);
    lease.release();
    assert!(!path.exists());
    assert!(directory.is_dir());
    Ok(())
}

#[test]
fn test_fence_acquire_recording_live_owner_returns_recording_active()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let platform = FakeLeasePlatform::new(100, 501).with_alive(100);
    let lease = RecordingActivityLease::acquire_recording(root.path(), &platform)?;
    let second = RecordingActivityLease::acquire_recording(root.path(), &platform);
    assert_eq!(second.map(|_| ()), Err(LeaseError::RecordingActive));
    assert!(lease_file_path(root.path()).is_file());
    lease.release();
    assert!(!lease_file_path(root.path()).exists());
    Ok(())
}

#[test]
fn test_fence_acquire_recording_reclaims_stale_owner() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let path = lease_file_path(root.path());
    write_lease_value(&path, &json!({"pid": 100, "startedAt": 1.0}))?;
    let platform = FakeLeasePlatform::new(200, 501);
    let lease = RecordingActivityLease::acquire_recording(root.path(), &platform)?;
    let owner = read_lease_value(&path)?;
    assert_eq!(owner["kind"], json!("recording"));
    assert_eq!(owner["pid"], json!(200));
    assert_eq!(owner["uid"], json!(501));
    lease.release();
    assert!(!path.exists());
    Ok(())
}

#[test]
fn test_fence_acquire_recording_while_maintenance_live_returns_maintenance_active()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let maintenance_platform = FakeLeasePlatform::new(100, 501).with_alive(100);
    let maintenance =
        RecordingActivityLease::acquire_maintenance(root.path(), &maintenance_platform)?;
    let platform = FakeLeasePlatform::new(200, 501).with_alive(100);
    let result = RecordingActivityLease::acquire_recording(root.path(), &platform);
    assert_eq!(result.map(|_| ()), Err(LeaseError::MaintenanceActive));
    let owner = read_lease_value(&lease_file_path(root.path()))?;
    assert_eq!(owner["kind"], json!("maintenance"));
    assert_eq!(owner["pid"], json!(100));
    maintenance.release();
    assert!(!lease_file_path(root.path()).exists());
    Ok(())
}

#[test]
fn test_fence_acquire_recording_reclaims_stale_maintenance()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let path = lease_file_path(root.path());
    write_lease_value(
        &path,
        &json!({"pid": 100, "startedAt": 1.0, "kind": "maintenance"}),
    )?;
    let platform = FakeLeasePlatform::new(200, 501);
    let lease = RecordingActivityLease::acquire_recording(root.path(), &platform)?;
    let owner = read_lease_value(&path)?;
    assert_eq!(owner["kind"], json!("recording"));
    assert_eq!(owner["pid"], json!(200));
    lease.release();
    assert!(!path.exists());
    Ok(())
}

#[test]
fn test_fence_acquire_maintenance_live_recording_returns_blocked_by_recording()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let recording_platform = FakeLeasePlatform::new(100, 501).with_alive(100);
    let recording = RecordingActivityLease::acquire_recording(root.path(), &recording_platform)?;
    let platform = FakeLeasePlatform::new(200, 501).with_alive(100);
    let result = RecordingActivityLease::acquire_maintenance(root.path(), &platform);
    assert_eq!(result.map(|_| ()), Err(LeaseError::BlockedByRecording));
    let owner = read_lease_value(&lease_file_path(root.path()))?;
    assert_eq!(owner["kind"], json!("recording"));
    assert_eq!(owner["pid"], json!(100));
    recording.release();
    Ok(())
}

#[test]
fn test_fence_acquire_maintenance_second_live_returns_blocked_by_operation()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let first_platform = FakeLeasePlatform::new(100, 501).with_alive(100);
    let first = RecordingActivityLease::acquire_maintenance(root.path(), &first_platform)?;
    let second_platform = FakeLeasePlatform::new(200, 501).with_alive(100);
    let second = RecordingActivityLease::acquire_maintenance(root.path(), &second_platform);
    assert_eq!(second.map(|_| ()), Err(LeaseError::BlockedByOperation));
    let owner = read_lease_value(&lease_file_path(root.path()))?;
    assert_eq!(owner["kind"], json!("maintenance"));
    assert_eq!(owner["pid"], json!(100));
    first.release();
    assert!(!lease_file_path(root.path()).exists());
    Ok(())
}

#[test]
fn test_fence_acquire_maintenance_reclaims_stale_recording()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let path = lease_file_path(root.path());
    write_lease_value(
        &path,
        &json!({"pid": 100, "startedAt": 1.0, "kind": "recording"}),
    )?;
    let platform = FakeLeasePlatform::new(200, 501);
    let lease = RecordingActivityLease::acquire_maintenance(root.path(), &platform)?;
    let owner = read_lease_value(&path)?;
    assert_eq!(owner["kind"], json!("maintenance"));
    assert_eq!(owner["pid"], json!(200));
    lease.release();
    assert!(!path.exists());
    Ok(())
}

#[test]
fn test_fence_acquire_maintenance_reclaims_stale_maintenance()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let path = lease_file_path(root.path());
    write_lease_value(
        &path,
        &json!({"pid": 100, "startedAt": 1.0, "kind": "maintenance"}),
    )?;
    let platform = FakeLeasePlatform::new(200, 501);
    let lease = RecordingActivityLease::acquire_maintenance(root.path(), &platform)?;
    let owner = read_lease_value(&path)?;
    assert_eq!(owner["kind"], json!("maintenance"));
    assert_eq!(owner["pid"], json!(200));
    lease.release();
    assert!(!path.exists());
    Ok(())
}

#[test]
fn test_fence_acquire_recording_lease_dir_file_returns_io() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    fs::write(lease_dir_path(root.path()), b"not a directory")?;
    let platform = FakeLeasePlatform::new(100, 501);
    let result = RecordingActivityLease::acquire_recording(root.path(), &platform);
    assert_eq!(result.map(|_| ()), Err(LeaseError::Io));
    Ok(())
}

#[test]
fn test_fence_acquire_maintenance_lease_dir_file_returns_io()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    fs::write(lease_dir_path(root.path()), b"not a directory")?;
    let platform = FakeLeasePlatform::new(100, 501);
    let result = RecordingActivityLease::acquire_maintenance(root.path(), &platform);
    assert_eq!(result.map(|_| ()), Err(LeaseError::Io));
    Ok(())
}

#[test]
fn test_fence_lease_file_directory_returns_io() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let path = lease_file_path(root.path());
    fs::create_dir_all(&path)?;
    let platform = FakeLeasePlatform::new(200, 501);
    let result = RecordingActivityLease::acquire_recording(root.path(), &platform);
    assert_eq!(result.map(|_| ()), Err(LeaseError::Io));
    Ok(())
}

#[test]
fn test_fence_corrupt_lease_file_returns_io() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let path = lease_file_path(root.path());
    write_lease_value(&path, &json!({"pid": 100}))?;
    fs::write(&path, b"{bad")?;
    let platform = FakeLeasePlatform::new(200, 501);
    let result = RecordingActivityLease::acquire_recording(root.path(), &platform);
    assert_eq!(result.map(|_| ()), Err(LeaseError::Io));
    Ok(())
}

#[test]
fn test_fence_require_maintenance_clear_returns_ok() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let platform = FakeLeasePlatform::new(100, 501);
    let result = RecordingActivityLease::require_maintenance(root.path(), &platform);
    assert_eq!(result, Ok(()));
    assert!(!lease_dir_path(root.path()).exists());
    Ok(())
}

#[test]
fn test_fence_require_maintenance_empty_lease_dir_returns_ok()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    fs::create_dir_all(lease_dir_path(root.path()))?;
    let platform = FakeLeasePlatform::new(100, 501);

    let result = RecordingActivityLease::require_maintenance(root.path(), &platform);

    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_fence_require_maintenance_corrupt_lease_returns_io()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let path = lease_file_path(root.path());
    write_lease_value(&path, &json!({"pid": 100, "startedAt": 1.0}))?;
    fs::write(&path, b"{bad")?;
    let platform = FakeLeasePlatform::new(200, 501);

    let result = RecordingActivityLease::require_maintenance(root.path(), &platform);

    assert_eq!(result, Err(LeaseError::Io));
    Ok(())
}

#[test]
fn test_fence_require_maintenance_live_recording_returns_blocked_by_recording()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let platform = FakeLeasePlatform::new(100, 501).with_alive(100);
    let recording = RecordingActivityLease::acquire_recording(root.path(), &platform)?;
    let result = RecordingActivityLease::require_maintenance(root.path(), &platform);
    assert_eq!(result, Err(LeaseError::BlockedByRecording));
    recording.release();
    Ok(())
}

#[test]
fn test_fence_require_maintenance_other_maintenance_returns_blocked_by_operation()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let owner_platform = FakeLeasePlatform::new(100, 501).with_alive(100);
    let maintenance = RecordingActivityLease::acquire_maintenance(root.path(), &owner_platform)?;
    let observer = FakeLeasePlatform::new(200, 501).with_alive(100);
    let result = RecordingActivityLease::require_maintenance(root.path(), &observer);
    assert_eq!(result, Err(LeaseError::BlockedByOperation));
    maintenance.release();
    Ok(())
}

#[test]
fn test_fence_require_maintenance_own_maintenance_returns_ok()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let platform = FakeLeasePlatform::new(100, 501).with_alive(100);
    let maintenance = RecordingActivityLease::acquire_maintenance(root.path(), &platform)?;
    let result = RecordingActivityLease::require_maintenance(root.path(), &platform);
    assert_eq!(result, Ok(()));
    maintenance.release();
    Ok(())
}

fn assert_require_maintenance_reclaims_stale(kind: &str) -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let path = lease_file_path(root.path());
    write_lease_value(&path, &json!({"pid": 100, "startedAt": 1.0, "kind": kind}))?;
    let platform = FakeLeasePlatform::new(200, 501);

    let result = RecordingActivityLease::require_maintenance(root.path(), &platform);

    assert_eq!(result, Ok(()));
    assert!(!path.exists());
    Ok(())
}

#[test]
fn test_fence_require_maintenance_reclaims_stale_leases_returns_ok()
-> Result<(), Box<dyn std::error::Error>> {
    assert_require_maintenance_reclaims_stale("recording")?;
    assert_require_maintenance_reclaims_stale("maintenance")
}

#[test]
fn test_fence_release_removes_only_owned_lease_file() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let platform = FakeLeasePlatform::new(100, 501);
    let lease = RecordingActivityLease::acquire_recording(root.path(), &platform)?;
    let path = lease_file_path(root.path());
    write_lease_value(
        &path,
        &json!({"kind": "recording", "pid": 300, "startedAt": 9.0, "uid": 501}),
    )?;
    lease.release();
    let owner = read_lease_value(&path)?;
    assert_eq!(owner["pid"], json!(300));
    Ok(())
}

#[test]
fn test_fence_release_missing_file_is_ok() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let platform = FakeLeasePlatform::new(100, 501);
    let lease = RecordingActivityLease::acquire_recording(root.path(), &platform)?;
    let path = lease_file_path(root.path());
    fs::remove_file(&path)?;
    lease.release();
    assert!(!path.exists());
    Ok(())
}

#[test]
fn test_fence_release_keeps_corrupt_replaced_file() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let platform = FakeLeasePlatform::new(100, 501);
    let lease = RecordingActivityLease::acquire_recording(root.path(), &platform)?;
    let path = lease_file_path(root.path());
    fs::write(&path, b"{bad")?;
    lease.release();
    assert_eq!(fs::read(&path)?, b"{bad");
    Ok(())
}

#[test]
fn test_fence_drop_releases_owned_lease_file() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let platform = FakeLeasePlatform::new(100, 501);
    let lease = RecordingActivityLease::acquire_recording(root.path(), &platform)?;
    let path = lease_file_path(root.path());
    assert!(path.is_file());
    drop(lease);
    assert!(!path.exists());
    Ok(())
}

#[test]
fn test_fence_error_codes_and_messages_cover_every_variant() {
    assert_lease_error_matrix();
    let boxed: Box<dyn std::error::Error> = Box::new(LeaseError::Io);
    assert_eq!(boxed.to_string(), "the activity lease operation failed");
}

#[test]
fn test_fence_acquire_recording_uses_platform_process_start_time()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let platform = FakeLeasePlatform::new(100, 501).with_process_started_at(123.5);
    let lease = RecordingActivityLease::acquire_recording(root.path(), &platform)?;
    let owner = read_lease_value(&lease_file_path(root.path()))?;
    assert_eq!(owner["startedAt"], json!(123.5));
    lease.release();
    Ok(())
}

#[test]
fn test_fence_acquire_recording_busy_lock_live_owner_returns_recording_active()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let owner_platform = FakeLeasePlatform::new(100, 501).with_alive(100);
    let lease = RecordingActivityLease::acquire_recording(root.path(), &owner_platform)?;
    let busy = FakeLeasePlatform::new(200, 501)
        .with_alive(100)
        .with_lock_busy();
    let result = RecordingActivityLease::acquire_recording(root.path(), &busy);
    assert_eq!(result.map(|_| ()), Err(LeaseError::RecordingActive));
    lease.release();
    Ok(())
}

#[test]
fn test_fence_acquire_recording_busy_lock_dead_owner_returns_io()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let path = lease_file_path(root.path());
    write_lease_value(&path, &json!({"pid": 100, "startedAt": 1.0}))?;
    let busy = FakeLeasePlatform::new(200, 501).with_lock_busy();
    let result = RecordingActivityLease::acquire_recording(root.path(), &busy);
    assert_eq!(result.map(|_| ()), Err(LeaseError::Io));
    assert!(path.is_file());
    Ok(())
}

#[test]
fn test_fence_acquire_recording_lock_error_returns_io() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let platform = FakeLeasePlatform::new(100, 501).with_lock_error();
    let result = RecordingActivityLease::acquire_recording(root.path(), &platform);
    assert_eq!(result.map(|_| ()), Err(LeaseError::Io));
    assert!(!lease_file_path(root.path()).exists());
    Ok(())
}

#[test]
fn test_fence_acquire_recording_publish_lock_busy_returns_io()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let platform = FakeLeasePlatform::new(100, 501).with_lock_busy();
    let result = RecordingActivityLease::acquire_recording(root.path(), &platform);
    assert_eq!(result.map(|_| ()), Err(LeaseError::Io));
    assert!(!lease_file_path(root.path()).exists());
    Ok(())
}

#[test]
fn test_fence_require_maintenance_busy_lock_other_maintenance_returns_blocked_operation()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let owner_platform = FakeLeasePlatform::new(100, 501).with_alive(100);
    let maintenance = RecordingActivityLease::acquire_maintenance(root.path(), &owner_platform)?;
    let observer = FakeLeasePlatform::new(200, 501)
        .with_alive(100)
        .with_lock_busy();
    let result = RecordingActivityLease::require_maintenance(root.path(), &observer);
    assert_eq!(result, Err(LeaseError::BlockedByOperation));
    maintenance.release();
    Ok(())
}

#[test]
fn test_fence_release_keeps_identical_owner_file_with_new_inode()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let platform = FakeLeasePlatform::new(100, 501);
    let lease = RecordingActivityLease::acquire_recording(root.path(), &platform)?;
    let path = lease_file_path(root.path());
    let replacement = lease_dir_path(root.path()).join("replacement.lease");
    let owner = read_lease_value(&path)?;
    write_lease_value(&replacement, &owner)?;
    fs::remove_file(&path)?;
    fs::rename(&replacement, &path)?;
    lease.release();
    assert_eq!(read_lease_value(&path)?, owner);
    Ok(())
}

fn assert_cross_kind_acquire_has_one_winner(
    rounds: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    for _ in 0..rounds {
        let root = tempfile::TempDir::new()?;
        let start = std::sync::Barrier::new(2);
        let lock = std::sync::Arc::new(std::sync::Barrier::new(2));
        let platform = FakeLeasePlatform::new(200, 501)
            .with_alive(200)
            .with_lock_barrier(std::sync::Arc::clone(&lock), 2);
        let results = std::thread::scope(|scope| {
            let recording = scope.spawn(|| {
                start.wait();
                RecordingActivityLease::acquire_recording(root.path(), &platform)
            });
            let maintenance = scope.spawn(|| {
                start.wait();
                RecordingActivityLease::acquire_maintenance(root.path(), &platform)
            });
            vec![
                recording.join().unwrap_or(Err(LeaseError::Io)),
                maintenance.join().unwrap_or(Err(LeaseError::Io)),
            ]
        });
        let winners = results.iter().filter(|result| result.is_ok()).count();
        assert_eq!(winners, 1, "results: {results:?}");
        assert!(
            matches!(
                results.as_slice(),
                [Ok(_), Err(LeaseError::BlockedByRecording)]
                    | [Err(LeaseError::MaintenanceActive), Ok(_)]
            ),
            "results: {results:?}"
        );
        assert!(lease_file_path(root.path()).is_file());
        drop(results);
        assert!(!lease_file_path(root.path()).exists());
    }
    Ok(())
}

#[test]
fn test_fence_cross_kind_concurrent_acquire_has_one_winner()
-> Result<(), Box<dyn std::error::Error>> {
    assert_cross_kind_acquire_has_one_winner(8)
}

mod up {
    use super::*;

    #[test]
    fn up05_update_env_prefix() -> Result<(), Box<dyn std::error::Error>> {
        let requested = RefCell::new(Vec::new());
        let env = update_env(|key| {
            requested.borrow_mut().push(key.to_owned());
            match key {
                UPDATE_MANIFEST_ENV => Some("/tmp/manifest".to_owned()),
                UPDATE_STATE_DIR_ENV => Some("/tmp/state".to_owned()),
                NO_UPDATE_CHECK_ENV => Some("true".to_owned()),
                "KIMI_CU_UPDATE_MANIFEST" => Some("/tmp/kimi-manifest".to_owned()),
                "KIMI_CU_UPDATE_STATE_DIR" => Some("/tmp/kimi-state".to_owned()),
                "KIMI_CU_NO_UPDATE_CHECK" => Some("0".to_owned()),
                "KIMICU_SETUP_ALLOW_UNSIGNED" => Some("1".to_owned()),
                _ => None,
            }
        });
        assert_eq!(
            env,
            UpdateEnv {
                manifest: Some(PathBuf::from("/tmp/manifest")),
                state_dir: Some(PathBuf::from("/tmp/state")),
                no_check: true,
            }
        );
        assert_eq!(
            requested.into_inner(),
            vec![
                UPDATE_MANIFEST_ENV.to_owned(),
                UPDATE_STATE_DIR_ENV.to_owned(),
                NO_UPDATE_CHECK_ENV.to_owned(),
            ]
        );
        let source = env_source()?;
        assert!(!source.contains("KIMI_CU_"));
        assert!(!source.contains("ALLOW_UNSIGNED"));
        assert!(!source.contains("KIMICU_SETUP"));
        Ok(())
    }

    #[test]
    fn up06_no_sparkle() -> Result<(), Box<dyn std::error::Error>> {
        let root = workspace_root();
        let matches = banned_manifest_matches(&root)?;
        assert_eq!(matches, Vec::<String>::new());
        let service = fs::read_to_string(root.join("crates/cu-service/Cargo.toml"))?;
        let core_manifest =
            fs::read_to_string(root.join("crates/cu-core/Cargo.toml"))?.to_ascii_lowercase();
        assert!(service.contains("ureq"));
        assert!(!core_manifest.contains("ureq"));
        let deny = fs::read_to_string(root.join("deny.toml"))?;
        assert!(deny.contains("{ name = \"sparkle\" }"));
        Ok(())
    }
}

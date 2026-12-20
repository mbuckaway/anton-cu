// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the Safari automation plist write, Full Disk Access probe,
//! backup, read-back, rollback and Safari restart state (RT115).

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use cu_core::agentconfig::decode_journal;

use super::{
    ERROR_WEBDRIVER_PLIST_DENIED, WEBDRIVER_PLIST_KEY, WebdriverContext, WebdriverPaths,
    WriteState, write_and_restart_state,
};
use crate::agentconfig::journal;

fn paths(home: &std::path::Path, state_root: &std::path::Path) -> WebdriverPaths {
    WebdriverPaths {
        dir: home.join("Library/WebDriver"),
        plist: home.join("Library/WebDriver/com.apple.Safari.plist"),
        state_root: state_root.to_path_buf(),
    }
}

fn context(
    paths: WebdriverPaths,
    safari_running: bool,
    probe: impl Fn(&std::path::Path) -> super::AccessProbe + Send + Sync + 'static,
    read_back: impl Fn(&std::path::Path) -> std::io::Result<Vec<u8>> + Send + Sync + 'static,
) -> WebdriverContext {
    WebdriverContext::with_io(
        paths,
        900,
        safari_running,
        crate::ffi::current_uid(),
        probe,
        read_back,
    )
}

fn opened(_path: &std::path::Path) -> super::AccessProbe {
    super::AccessProbe::Opened
}

fn real_read(path: &std::path::Path) -> std::io::Result<Vec<u8>> {
    std::fs::read(path)
}

#[test]
fn write_refuses_without_full_disk_access() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let state_root = temp.path().join("AntonCU");
    let ctx = context(
        paths(&home, &state_root),
        false,
        |_| super::AccessProbe::Denied,
        real_read,
    );

    // Act
    let outcome = write_and_restart_state(&ctx, true);

    // Assert
    assert_eq!(outcome.state, WriteState::Denied);
    assert_eq!(
        outcome.recovery.as_deref(),
        Some(ERROR_WEBDRIVER_PLIST_DENIED)
    );
    assert!(!ctx.plist_path().exists());
    let journal_path = journal::journal_path(&state_root);
    let text = std::fs::read_to_string(&journal_path)?;
    let decoded = decode_journal(text.as_bytes())?;
    assert_eq!(decoded.entries.len(), 1);
    assert_eq!(decoded.entries[0].outcome, "denied");
    assert_eq!(
        decoded.entries[0].recovery.as_deref(),
        Some(ERROR_WEBDRIVER_PLIST_DENIED)
    );
    Ok(())
}

#[test]
fn write_backs_up_atomic_reads_back_and_rolls_back_on_mismatch()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join("Library/WebDriver");
    std::fs::create_dir_all(&dir)?;
    let original =
        crate::ffi::plist_set_bool(None, WEBDRIVER_PLIST_KEY, false).ok_or("initial plist")?;
    let plist = dir.join("com.apple.Safari.plist");
    std::fs::write(&plist, &original)?;
    let state_root = temp.path().join("AntonCU");
    let ctx = context(paths(&home, &state_root), false, opened, real_read);

    // Act: a successful write backs up, writes, reads back true and journals.
    let written = write_and_restart_state(&ctx, true);

    // Assert
    assert_eq!(written.state, WriteState::Written);
    assert!(!written.restart_required);
    let bytes = std::fs::read(&plist)?;
    assert_eq!(
        crate::ffi::plist_bool(&bytes, WEBDRIVER_PLIST_KEY),
        Some(true)
    );
    let backups = journal::backup_dir(&state_root);
    let backup_names: Vec<String> = std::fs::read_dir(&backups)?
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(backup_names.len(), 1);
    assert!(backup_names[0].starts_with("com.apple.Safari.plist."));
    let backup_path = backups.join(&backup_names[0]);
    assert_eq!(std::fs::read(&backup_path)?, original);
    let journal_path = journal::journal_path(&state_root);
    assert_eq!(
        std::fs::metadata(&journal_path)?.permissions().mode() & 0o777,
        0o600
    );
    let decoded = decode_journal(&std::fs::read(&journal_path)?)?;
    assert!(
        decoded
            .entries
            .iter()
            .any(|entry| entry.outcome == "written")
    );

    // Act: a forced read-back mismatch restores the pre-write plist byte-for-byte.
    std::fs::write(&plist, &original)?;
    let corrupted = context(paths(&home, &state_root), false, opened, |_| {
        Ok(b"corrupt".to_vec())
    });
    let rolled_back = write_and_restart_state(&corrupted, true);

    // Assert
    assert_eq!(rolled_back.state, WriteState::RolledBack);
    assert_eq!(std::fs::read(&plist)?, original);
    Ok(())
}

#[test]
fn write_rolls_back_to_the_original_bytes_on_mismatch() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join("Library/WebDriver");
    std::fs::create_dir_all(&dir)?;
    let original =
        crate::ffi::plist_set_bool(None, WEBDRIVER_PLIST_KEY, false).ok_or("initial plist")?;
    let plist = dir.join("com.apple.Safari.plist");
    std::fs::write(&plist, &original)?;
    let state_root = temp.path().join("AntonCU");
    let ctx = context(paths(&home, &state_root), false, opened, |_| {
        Ok(b"corrupt".to_vec())
    });

    // Act
    let outcome = write_and_restart_state(&ctx, true);

    // Assert
    assert_eq!(outcome.state, WriteState::RolledBack);
    assert_eq!(std::fs::read(&plist)?, original);
    Ok(())
}

#[test]
fn write_running_safari_requires_restart() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let state_root = temp.path().join("AntonCU");
    let ctx = context(paths(&home, &state_root), true, opened, real_read);

    // Act
    let outcome = write_and_restart_state(&ctx, true);

    // Assert
    assert_eq!(outcome.state, WriteState::Written);
    assert!(outcome.restart_required);
    Ok(())
}

#[test]
fn write_already_true_is_already_equivalent() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join("Library/WebDriver");
    std::fs::create_dir_all(&dir)?;
    let existing =
        crate::ffi::plist_set_bool(None, WEBDRIVER_PLIST_KEY, true).ok_or("initial plist")?;
    let plist = dir.join("com.apple.Safari.plist");
    std::fs::write(&plist, &existing)?;
    let state_root = temp.path().join("AntonCU");
    let ctx = context(paths(&home, &state_root), true, opened, real_read);

    // Act
    let outcome = write_and_restart_state(&ctx, true);

    // Assert
    assert_eq!(outcome.state, WriteState::AlreadyEquivalent);
    assert!(!outcome.restart_required);
    assert_eq!(std::fs::read(&plist)?, existing);
    Ok(())
}

#[test]
fn write_absent_or_failed_probe_is_not_denied() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let state_root = temp.path().join("AntonCU");
    let absent = context(
        paths(&home, &state_root),
        false,
        |_| super::AccessProbe::Absent,
        real_read,
    );

    // Act
    let absent_outcome = write_and_restart_state(&absent, true);
    let failed = context(
        paths(&home, &state_root),
        false,
        |_| super::AccessProbe::Failed,
        real_read,
    );
    let failed_outcome = write_and_restart_state(&failed, true);

    // Assert
    assert_eq!(absent_outcome.state, WriteState::Absent);
    assert_eq!(absent_outcome.recovery, None);
    assert_eq!(failed_outcome.state, WriteState::Refused);
    Ok(())
}

#[test]
fn write_invalid_existing_plist_is_refused_without_rewrite()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join("Library/WebDriver");
    std::fs::create_dir_all(&dir)?;
    let plist = dir.join("com.apple.Safari.plist");
    std::fs::write(&plist, b"not a plist")?;
    let state_root = temp.path().join("AntonCU");
    let ctx = context(paths(&home, &state_root), false, opened, real_read);

    // Act
    let outcome = write_and_restart_state(&ctx, true);

    // Assert
    assert_eq!(outcome.state, WriteState::Refused);
    assert_eq!(std::fs::read(&plist)?, b"not a plist");
    Ok(())
}

#[test]
fn write_disable_restores_backup_or_removes_key() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join("Library/WebDriver");
    std::fs::create_dir_all(&dir)?;
    let plist = dir.join("com.apple.Safari.plist");
    let original =
        crate::ffi::plist_set_bool(None, WEBDRIVER_PLIST_KEY, false).ok_or("initial plist")?;
    std::fs::write(&plist, &original)?;
    let state_root = temp.path().join("AntonCU");
    let ctx = context(paths(&home, &state_root), false, opened, real_read);

    // Act: first write, then disable restores the newest backup.
    let written = write_and_restart_state(&ctx, true);
    let disabled = write_and_restart_state(&ctx, false);

    // Assert
    assert_eq!(written.state, WriteState::Written);
    assert_eq!(disabled.state, WriteState::Removed);
    let restored = std::fs::read(&plist)?;
    assert_eq!(
        crate::ffi::plist_bool(&restored, WEBDRIVER_PLIST_KEY),
        Some(false)
    );
    Ok(())
}

#[test]
fn write_disable_without_backup_removes_key() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join("Library/WebDriver");
    std::fs::create_dir_all(&dir)?;
    let plist = dir.join("com.apple.Safari.plist");
    let existing =
        crate::ffi::plist_set_bool(None, WEBDRIVER_PLIST_KEY, true).ok_or("initial plist")?;
    std::fs::write(&plist, &existing)?;
    let state_root = temp.path().join("AntonCU");
    let ctx = context(paths(&home, &state_root), false, opened, real_read);

    // Act
    let outcome = write_and_restart_state(&ctx, false);

    // Assert
    assert_eq!(outcome.state, WriteState::Removed);
    let bytes = std::fs::read(&plist)?;
    assert_eq!(crate::ffi::plist_bool(&bytes, WEBDRIVER_PLIST_KEY), None);
    Ok(())
}

#[test]
fn write_disable_missing_plist_is_absent() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let state_root = temp.path().join("AntonCU");
    let ctx = context(paths(&home, &state_root), false, opened, real_read);

    // Act
    let outcome = write_and_restart_state(&ctx, false);

    // Assert
    assert_eq!(outcome.state, WriteState::Absent);
    Ok(())
}

#[test]
fn write_state_names_cover_every_variant() {
    assert_eq!(WriteState::Written.as_str(), "written");
    assert_eq!(WriteState::AlreadyEquivalent.as_str(), "already_equivalent");
    assert_eq!(WriteState::Denied.as_str(), "denied");
    assert_eq!(WriteState::Absent.as_str(), "absent");
    assert_eq!(WriteState::Removed.as_str(), "removed");
    assert_eq!(WriteState::RolledBack.as_str(), "rolled_back");
    assert_eq!(WriteState::Refused.as_str(), "refused");
}

#[test]
fn webdriver_paths_system_joins_home_and_state_root() {
    let home = PathBuf::from("/Users/ada");
    let state_root = PathBuf::from("/tmp/AntonCU");
    let built = WebdriverPaths::system(&home, &state_root);
    assert_eq!(built.dir, PathBuf::from("/Users/ada/Library/WebDriver"));
    assert_eq!(
        built.plist,
        PathBuf::from("/Users/ada/Library/WebDriver/com.apple.Safari.plist")
    );
    assert_eq!(built.state_root, state_root);
}

#[test]
fn write_system_context_probes_directory_states() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let state_root = temp.path().join("AntonCU");
    std::fs::create_dir_all(&home)?;
    let ctx = WebdriverContext::system(&home, &state_root, 901, false);
    let absent = write_and_restart_state(&ctx, true);
    std::fs::create_dir_all(home.join("Library/WebDriver"))?;
    let opened = write_and_restart_state(&ctx, true);
    std::fs::remove_dir_all(home.join("Library/WebDriver"))?;
    std::fs::write(home.join("Library/WebDriver"), b"not a directory")?;
    let failed = write_and_restart_state(&ctx, true);
    assert_eq!(absent.state, WriteState::Absent);
    assert_eq!(opened.state, WriteState::Written);
    assert_eq!(failed.state, WriteState::Refused);
    Ok(())
}

#[test]
fn probe_directory_maps_opened_absent_denied_and_failed() -> Result<(), Box<dyn std::error::Error>>
{
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("dir");
    std::fs::create_dir_all(&dir)?;
    let file = temp.path().join("file");
    std::fs::write(&file, b"x")?;
    let locked = temp.path().join("locked");
    std::fs::create_dir_all(&locked)?;
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000))?;
    let denied = crate::ffi::probe_directory(&locked);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755))?;
    assert_eq!(
        crate::ffi::probe_directory(&dir),
        crate::ffi::DirectoryProbe::Opened
    );
    assert_eq!(
        crate::ffi::probe_directory(&temp.path().join("absent")),
        crate::ffi::DirectoryProbe::Absent
    );
    assert_eq!(
        crate::ffi::probe_directory(&file),
        crate::ffi::DirectoryProbe::Failed
    );
    assert_eq!(denied, crate::ffi::DirectoryProbe::Denied);
    Ok(())
}

#[test]
fn write_enable_refuses_directory_plist_and_readback_error()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join("Library/WebDriver");
    std::fs::create_dir_all(&dir)?;
    let plist = dir.join("com.apple.Safari.plist");
    std::fs::create_dir_all(&plist)?;
    let state_root = temp.path().join("AntonCU");
    let directory_ctx = context(paths(&home, &state_root), false, opened, real_read);
    let directory_outcome = write_and_restart_state(&directory_ctx, true);
    std::fs::remove_dir_all(&plist)?;
    let read_error_ctx = context(paths(&home, &state_root), false, opened, |_| {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "no",
        ))
    });
    let read_error_outcome = write_and_restart_state(&read_error_ctx, true);
    assert_eq!(directory_outcome.state, WriteState::Refused);
    assert_eq!(read_error_outcome.state, WriteState::Refused);
    Ok(())
}

#[test]
fn write_disable_readback_mismatch_rolls_back() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join("Library/WebDriver");
    std::fs::create_dir_all(&dir)?;
    let plist = dir.join("com.apple.Safari.plist");
    let existing =
        crate::ffi::plist_set_bool(None, WEBDRIVER_PLIST_KEY, true).ok_or("initial plist")?;
    std::fs::write(&plist, &existing)?;
    let state_root = temp.path().join("AntonCU");
    let ctx = context(paths(&home, &state_root), false, opened, |_| {
        Ok(b"corrupt".to_vec())
    });
    let outcome = write_and_restart_state(&ctx, false);
    assert_eq!(outcome.state, WriteState::RolledBack);
    assert_eq!(std::fs::read(&plist)?, existing);
    Ok(())
}

#[test]
fn write_disable_refuses_invalid_plist_directory_plist_and_bad_backup()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join("Library/WebDriver");
    std::fs::create_dir_all(&dir)?;
    let plist = dir.join("com.apple.Safari.plist");
    let state_root = temp.path().join("AntonCU");
    let ctx = context(paths(&home, &state_root), false, opened, real_read);
    std::fs::write(&plist, b"not a plist")?;
    let invalid = write_and_restart_state(&ctx, false);
    let backups = journal::backup_dir(&state_root);
    std::fs::create_dir_all(backups.join("com.apple.Safari.plist.1.bak"))?;
    std::fs::write(
        &plist,
        crate::ffi::plist_set_bool(None, WEBDRIVER_PLIST_KEY, false).ok_or("plist")?,
    )?;
    let bad_backup = write_and_restart_state(&ctx, false);
    std::fs::remove_dir_all(&dir)?;
    std::fs::create_dir_all(&dir)?;
    std::fs::create_dir_all(&plist)?;
    let directory = write_and_restart_state(&ctx, false);
    assert_eq!(invalid.state, WriteState::Refused);
    assert_eq!(bad_backup.state, WriteState::Refused);
    assert_eq!(directory.state, WriteState::Refused);
    Ok(())
}

#[test]
fn write_disable_restores_the_newest_backup() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join("Library/WebDriver");
    std::fs::create_dir_all(&dir)?;
    let plist = dir.join("com.apple.Safari.plist");
    std::fs::write(
        &plist,
        crate::ffi::plist_set_bool(None, WEBDRIVER_PLIST_KEY, true).ok_or("plist")?,
    )?;
    let state_root = temp.path().join("AntonCU");
    let backups = journal::backup_dir(&state_root);
    std::fs::create_dir_all(&backups)?;
    let older = crate::ffi::plist_set_bool(None, WEBDRIVER_PLIST_KEY, true).ok_or("plist")?;
    let newer = crate::ffi::plist_set_bool(None, WEBDRIVER_PLIST_KEY, false).ok_or("plist")?;
    std::fs::write(backups.join("com.apple.Safari.plist.1.bak"), older)?;
    std::fs::write(backups.join("com.apple.Safari.plist.2.bak"), newer)?;
    std::fs::write(backups.join("unrelated.bak"), b"x")?;
    std::fs::write(backups.join("com.apple.Safari.plist.bad.bak"), b"x")?;
    let ctx = context(paths(&home, &state_root), false, opened, real_read);
    let outcome = write_and_restart_state(&ctx, false);
    let restored = std::fs::read(&plist)?;
    assert_eq!(outcome.state, WriteState::Removed);
    assert_eq!(
        crate::ffi::plist_bool(&restored, WEBDRIVER_PLIST_KEY),
        Some(false)
    );
    Ok(())
}

#[test]
fn write_refuses_symlinked_webdriver_directory() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let real = home.join("Library/RealWebDriver");
    std::fs::create_dir_all(&real)?;
    let plist = real.join("com.apple.Safari.plist");
    let original = crate::ffi::plist_set_bool(None, WEBDRIVER_PLIST_KEY, false).ok_or("plist")?;
    std::fs::write(&plist, &original)?;
    std::os::unix::fs::symlink(&real, home.join("Library/WebDriver"))?;
    let state_root = temp.path().join("AntonCU");
    let ctx = context(paths(&home, &state_root), false, opened, real_read);
    let outcome = write_and_restart_state(&ctx, true);
    assert_eq!(outcome.state, WriteState::Refused);
    assert_eq!(std::fs::read(&plist)?, original);
    Ok(())
}

#[test]
fn write_refuses_world_writable_webdriver_directory() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join("Library/WebDriver");
    std::fs::create_dir_all(&dir)?;
    let plist = dir.join("com.apple.Safari.plist");
    let original = crate::ffi::plist_set_bool(None, WEBDRIVER_PLIST_KEY, false).ok_or("plist")?;
    std::fs::write(&plist, &original)?;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777))?;
    let state_root = temp.path().join("AntonCU");
    let ctx = context(paths(&home, &state_root), false, opened, real_read);
    let outcome = write_and_restart_state(&ctx, true);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755))?;
    assert_eq!(outcome.state, WriteState::Refused);
    assert_eq!(std::fs::read(&plist)?, original);
    Ok(())
}

#[test]
fn write_refuses_foreign_owner_webdriver_paths() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join("Library/WebDriver");
    std::fs::create_dir_all(&dir)?;
    let plist = dir.join("com.apple.Safari.plist");
    let original = crate::ffi::plist_set_bool(None, WEBDRIVER_PLIST_KEY, false).ok_or("plist")?;
    std::fs::write(&plist, &original)?;
    let state_root = temp.path().join("AntonCU");
    let ctx = WebdriverContext::with_io(
        paths(&home, &state_root),
        900,
        false,
        crate::ffi::current_uid().wrapping_add(1),
        opened,
        real_read,
    );
    let outcome = write_and_restart_state(&ctx, true);
    assert_eq!(outcome.state, WriteState::Refused);
    assert_eq!(std::fs::read(&plist)?, original);
    Ok(())
}

#[test]
fn write_refuses_symlinked_and_world_writable_plist() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join("Library/WebDriver");
    std::fs::create_dir_all(&dir)?;
    let victim = temp.path().join("victim");
    let original = crate::ffi::plist_set_bool(None, WEBDRIVER_PLIST_KEY, false).ok_or("plist")?;
    std::fs::write(&victim, &original)?;
    let plist = dir.join("com.apple.Safari.plist");
    std::os::unix::fs::symlink(&victim, &plist)?;
    let state_root = temp.path().join("AntonCU");
    let ctx = context(paths(&home, &state_root), false, opened, real_read);
    let symlinked = write_and_restart_state(&ctx, true);
    std::fs::remove_file(&plist)?;
    std::fs::write(&plist, &original)?;
    std::fs::set_permissions(&plist, std::fs::Permissions::from_mode(0o666))?;
    let writable = write_and_restart_state(&ctx, true);
    std::fs::set_permissions(&plist, std::fs::Permissions::from_mode(0o600))?;
    assert_eq!(symlinked.state, WriteState::Refused);
    assert_eq!(writable.state, WriteState::Refused);
    assert_eq!(std::fs::read(&victim)?, original);
    assert_eq!(std::fs::read(&plist)?, original);
    Ok(())
}

#[test]
fn write_disable_refuses_when_user_changed_key_after_enable()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let plist = home.join("Library/WebDriver/com.apple.Safari.plist");
    let state_root = temp.path().join("AntonCU");
    let ctx = context(paths(&home, &state_root), false, opened, real_read);
    let written = write_and_restart_state(&ctx, true);
    let user_bytes = crate::ffi::plist_set_bool(None, WEBDRIVER_PLIST_KEY, false).ok_or("plist")?;
    std::fs::write(&plist, &user_bytes)?;
    let disabled = write_and_restart_state(&ctx, false);
    assert_eq!(written.state, WriteState::Written);
    assert_eq!(disabled.state, WriteState::Refused);
    assert_eq!(std::fs::read(&plist)?, user_bytes);
    Ok(())
}

#[test]
fn write_disable_refuses_when_user_edited_other_key_after_enable()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let plist = home.join("Library/WebDriver/com.apple.Safari.plist");
    let state_root = temp.path().join("AntonCU");
    let ctx = context(paths(&home, &state_root), false, opened, real_read);
    let written = write_and_restart_state(&ctx, true);
    let ours = std::fs::read(&plist)?;
    let edited = crate::ffi::plist_set_bool(Some(&ours), "UserEditedKey", true).ok_or("plist")?;
    std::fs::write(&plist, &edited)?;
    let disabled = write_and_restart_state(&ctx, false);
    assert_eq!(written.state, WriteState::Written);
    assert_eq!(disabled.state, WriteState::Refused);
    assert_eq!(std::fs::read(&plist)?, edited);
    Ok(())
}

#[test]
fn write_disable_refuses_when_journal_is_malformed() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;
    let plist = home.join("Library/WebDriver/com.apple.Safari.plist");
    let state_root = temp.path().join("AntonCU");
    let ctx = context(paths(&home, &state_root), false, opened, real_read);
    let written = write_and_restart_state(&ctx, true);
    let ours = std::fs::read(&plist)?;
    std::fs::write(journal::journal_path(&state_root), b"not json")?;
    let disabled = write_and_restart_state(&ctx, false);
    assert_eq!(written.state, WriteState::Written);
    assert_eq!(disabled.state, WriteState::Refused);
    assert_eq!(std::fs::read(&plist)?, ours);
    Ok(())
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The pure apply state machine and the update platform seam (RT93/RT94).
//!
//! Order: stop agent → backup → journal → swap → restart → health check →
//! cleanup. The backup and journal are retained until one healthy session;
//! after the healthy check and the platform cleanup the staging directory is
//! removed. Any failure restores the backup and restarts the agent, and keeps
//! the staging directory. There is no unattended retry.

use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use super::UpdateError;
use super::state::{self, FileIdentity, RecoveryPhase, UpdateRecoveryJournal};

/// The staging directory prefix under the temporary directory.
pub const STAGING_PREFIX: &str = "kimi-cu-upgrade-";

/// The staging directory mode.
pub const STAGING_DIR_MODE: u32 = 0o700;

/// The platform operations that stage and apply an update.
///
/// The production implementation lives in `cu-service`; tests use the
/// `FakeUpdatePlatform` double in the `test-platform` feature. The apply
/// methods run only in the short-lived update helper.
pub trait UpdatePlatform {
    /// Return the installed app bundle path.
    ///
    /// # Errors
    ///
    /// Return a typed failure when the bundle cannot be located.
    fn current_app_bundle(&self) -> Result<PathBuf, UpdateError>;

    /// Extract the app from the downloaded DMG into `staging_dir` and verify
    /// its signature, bundle id and version.
    ///
    /// # Errors
    ///
    /// Return a typed failure on any extraction or verification error.
    fn extract_app_from_dmg(
        &self,
        dmg_path: &Path,
        staging_dir: &Path,
        expected_version: &str,
    ) -> Result<PathBuf, UpdateError>;

    /// Return the file identity of `path`.
    ///
    /// # Errors
    ///
    /// Return a typed failure when the metadata cannot be read.
    fn file_identity(&self, path: &Path) -> Result<FileIdentity, UpdateError>;

    /// Stop the launch agent and the running app.
    ///
    /// # Errors
    ///
    /// Return a typed failure when the agent cannot be stopped.
    fn stop_agent(&self) -> Result<(), UpdateError>;

    /// Copy the current bundle to `backup`.
    ///
    /// # Errors
    ///
    /// Return a typed failure when the backup cannot be made.
    fn backup_bundle(&self, current: &Path, backup: &Path) -> Result<(), UpdateError>;

    /// Swap the staged bundle into `destination`.
    ///
    /// # Errors
    ///
    /// Return a typed failure when the swap cannot be completed.
    fn swap_bundle(&self, staged: &Path, destination: &Path) -> Result<(), UpdateError>;

    /// Restore `backup` over `destination`.
    ///
    /// # Errors
    ///
    /// Return a typed failure when the restore cannot be completed.
    fn restore_backup(&self, backup: &Path, destination: &Path) -> Result<(), UpdateError>;

    /// Re-register and start the launch agent.
    ///
    /// # Errors
    ///
    /// Return a typed failure when the agent cannot start.
    fn start_agent(&self) -> Result<(), UpdateError>;

    /// Verify that one healthy session runs the expected version.
    ///
    /// # Errors
    ///
    /// Return a typed failure when the service is not healthy.
    fn verify_healthy(&self, expected_version: &str) -> Result<(), UpdateError>;

    /// Remove the backup and the recovery journal after a healthy session.
    ///
    /// The apply state machine removes the staging directory after this call
    /// succeeds.
    ///
    /// # Errors
    ///
    /// Return a typed failure when cleanup fails.
    fn cleanup(&self, backup: &Path, journal_path: &Path) -> Result<(), UpdateError>;
}

/// Create a new private staging directory `kimi-cu-upgrade-<UUID>` under `root`.
///
/// # Errors
///
/// Return [`UpdateError::StagingFailed`] when the directory cannot be created.
pub fn create_staging_dir(root: &Path) -> Result<PathBuf, UpdateError> {
    let path = root.join(format!("{STAGING_PREFIX}{}", uuid::Uuid::new_v4()));
    let mut builder = fs::DirBuilder::new();
    builder.mode(STAGING_DIR_MODE);
    builder
        .create(&path)
        .map_err(|_| UpdateError::StagingFailed)?;
    Ok(path)
}

/// Return the backup path next to `destination`.
///
/// # Errors
///
/// Return [`UpdateError::StagingFailed`] when `destination` has no file name
/// or parent directory.
pub fn backup_path_for(destination: &Path) -> Result<PathBuf, UpdateError> {
    let name = destination
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(UpdateError::StagingFailed)?;
    let parent = destination.parent().ok_or(UpdateError::StagingFailed)?;
    Ok(parent.join(format!("{name}.update-backup")))
}

fn path_text(path: &Path) -> Result<String, UpdateError> {
    path.to_str()
        .map(str::to_owned)
        .ok_or(UpdateError::StagingFailed)
}

/// Build the `beforeSwap` recovery journal for a prepared update.
///
/// `owner_pid` is the preparing process id and `owner_started_at` is the
/// injected monotonic clock reading in seconds at prepare time.
///
/// # Errors
///
/// Return [`UpdateError::StagingFailed`] when the identities or paths cannot
/// be read.
pub fn build_recovery_journal(
    platform: &dyn UpdatePlatform,
    destination: &Path,
    backup: &Path,
    staged_app: &Path,
    owner_pid: i32,
    owner_started_at: f64,
) -> Result<UpdateRecoveryJournal, UpdateError> {
    if destination
        .file_name()
        .and_then(|name| name.to_str())
        .is_none()
    {
        return Err(UpdateError::StagingFailed);
    }
    let candidate = platform
        .file_identity(staged_app)
        .map_err(|_| UpdateError::StagingFailed)?;
    let original = platform.file_identity(destination).ok();
    let destination_text = path_text(destination)?;
    let backup_text = path_text(backup)?;
    Ok(UpdateRecoveryJournal {
        owner_pid,
        owner_started_at,
        backup: backup_text,
        destination: destination_text.clone(),
        previous_app: Some(destination_text),
        original,
        candidate,
        phase: RecoveryPhase::BeforeSwap,
    })
}

/// Remove the staging directory that holds the journal's candidate app.
///
/// The journal's candidate path is `<staging_dir>/AntonCU.app`; the parent
/// directory is removed only when its name starts with [`STAGING_PREFIX`], so
/// a journal that names another directory cannot delete it. A missing staging
/// directory is not an error.
///
/// # Errors
///
/// Return [`UpdateError::ApplyFailed`] when the staging directory exists and
/// cannot be removed.
pub(super) fn remove_staging_dir(staged: &Path) -> Result<(), UpdateError> {
    let Some(staging_dir) = staged.parent() else {
        return Ok(());
    };
    let has_prefix = staging_dir
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(STAGING_PREFIX));
    if !has_prefix {
        return Ok(());
    }
    match fs::remove_dir_all(staging_dir) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(UpdateError::ApplyFailed),
    }
}

/// Apply the prepared update recorded in `update-recovery.json`.
///
/// The state machine stops the agent, backs up the current bundle, records
/// the journal, swaps the staged candidate, restarts the agent and verifies
/// one healthy session before removing the backup and journal. After the
/// platform cleanup succeeds it removes the staging directory derived from
/// the journal candidate path. Any failure after the backup restores the
/// backup and restarts the agent, returning [`UpdateError::ApplyFailed`], and
/// keeps the staging directory. No retry is attempted.
///
/// # Errors
///
/// Return [`UpdateError::NotPrepared`] when no journal exists,
/// [`UpdateError::SchemaUnreadable`] when the journal cannot be decoded and
/// [`UpdateError::ApplyFailed`] on any apply failure.
pub fn apply_prepared_update(
    platform: &dyn UpdatePlatform,
    state_dir: &Path,
    target_version: &str,
) -> Result<(), UpdateError> {
    let Some(mut journal) = state::read_recovery_journal(state_dir)? else {
        return Err(UpdateError::NotPrepared);
    };
    let destination = PathBuf::from(&journal.destination);
    let backup = PathBuf::from(&journal.backup);
    let staged = PathBuf::from(&journal.candidate.open_runtime_directory);
    let journal_path = state::recovery_journal_path(state_dir);

    platform
        .stop_agent()
        .map_err(|_| UpdateError::ApplyFailed)?;
    if platform.backup_bundle(&destination, &backup).is_err() {
        let _ = platform.start_agent();
        return Err(UpdateError::ApplyFailed);
    }
    journal.original = platform.file_identity(&destination).ok();
    journal.phase = RecoveryPhase::BeforeSwap;
    if state::write_recovery_journal(state_dir, &journal).is_err() {
        let _ = platform.restore_backup(&backup, &destination);
        let _ = platform.start_agent();
        return Err(UpdateError::ApplyFailed);
    }
    if platform.swap_bundle(&staged, &destination).is_err() {
        return rollback(platform, &backup, &destination, state_dir, journal);
    }
    journal.phase = RecoveryPhase::NewServicePending;
    if state::write_recovery_journal(state_dir, &journal).is_err() {
        return rollback(platform, &backup, &destination, state_dir, journal);
    }
    if platform.start_agent().is_err() {
        return rollback(platform, &backup, &destination, state_dir, journal);
    }
    if platform.verify_healthy(target_version).is_err() {
        return rollback(platform, &backup, &destination, state_dir, journal);
    }
    journal.phase = RecoveryPhase::Committed;
    if state::write_recovery_journal(state_dir, &journal).is_err() {
        return Err(UpdateError::ApplyFailed);
    }
    platform
        .cleanup(&backup, &journal_path)
        .map_err(|_| UpdateError::ApplyFailed)?;
    remove_staging_dir(&staged)
}

fn rollback(
    platform: &dyn UpdatePlatform,
    backup: &Path,
    destination: &Path,
    state_dir: &Path,
    mut journal: UpdateRecoveryJournal,
) -> Result<(), UpdateError> {
    journal.phase = RecoveryPhase::RollbackPending;
    let _ = state::write_recovery_journal(state_dir, &journal);
    let _ = platform.restore_backup(backup, destination);
    let _ = platform.start_agent();
    Err(UpdateError::ApplyFailed)
}

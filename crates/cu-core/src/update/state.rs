// SPDX-License-Identifier: LicenseRef-Proprietary

//! Update state and recovery-journal schemas (U-48, RT131 fixture).
//!
//! `update-state.json`, `auto-upgrade-status.json` and `update-recovery.json`
//! use the observed wire keys. Every write is atomic and `0600`; the state
//! directory is `0700`.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::UpdateError;
use crate::paths::FILE_MODE;

/// The persisted update-check state file name.
pub const UPDATE_STATE_FILE: &str = "update-state.json";

/// The helper outcome file name.
pub const AUTO_UPGRADE_STATUS_FILE: &str = "auto-upgrade-status.json";

/// The recovery journal file name.
pub const UPDATE_RECOVERY_FILE: &str = "update-recovery.json";

/// The update state directory mode.
pub const STATE_DIR_MODE: u32 = 0o700;

/// The next temporary-file nonce.
static NEXT_TEMP: AtomicU64 = AtomicU64::new(1);

/// The persisted update-check state (`kimi_cu.UpdateCheck.State`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateState {
    /// The newest observed release version.
    #[serde(rename = "latestVersion")]
    pub latest_version: String,
    /// The check time in monotonic seconds from the injected `Clock`.
    ///
    /// `UpdateManager` writes the `Clock::now` reading at `update.check`
    /// (seconds since the service process's monotonic clock origin), not
    /// Unix-epoch seconds.
    #[serde(rename = "checkedAt")]
    pub checked_at: f64,
    /// The optional release source identifier.
    #[serde(rename = "sourceID", default, skip_serializing_if = "Option::is_none")]
    pub source_id: Option<String>,
}

impl UpdateState {
    /// Build an update-check state.
    #[must_use]
    pub fn new(
        latest_version: impl Into<String>,
        checked_at: f64,
        source_id: Option<String>,
    ) -> Self {
        Self {
            latest_version: latest_version.into(),
            checked_at,
            source_id,
        }
    }
}

/// The helper outcome (`kimi_cu.AutoUpdater.Outcome`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutoUpgradeStatus {
    /// The helper applied the update.
    #[serde(rename = "succeeded")]
    Succeeded {
        /// The success message.
        #[serde(rename = "_0")]
        value: String,
    },
    /// The helper failed and rolled back.
    #[serde(rename = "failed")]
    Failed {
        /// The failure message.
        #[serde(rename = "_0")]
        value: String,
    },
}

impl AutoUpgradeStatus {
    /// Build a succeeded outcome.
    #[must_use]
    pub fn succeeded(value: impl Into<String>) -> Self {
        Self::Succeeded {
            value: value.into(),
        }
    }

    /// Build a failed outcome.
    #[must_use]
    pub fn failed(value: impl Into<String>) -> Self {
        Self::Failed {
            value: value.into(),
        }
    }
}

/// A file identity recorded in the recovery journal (`UpdateJournal.Identity`).
///
/// `device`, `inode` and `birthSeconds` are unobserved in the 0.7.10 fixture
/// and are carried as opaque JSON values; `open-runtime-directory` is the
/// observed String path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileIdentity {
    /// The filesystem device value.
    pub device: Value,
    /// The filesystem inode value.
    pub inode: Value,
    /// The file birth time in seconds.
    #[serde(rename = "birthSeconds")]
    pub birth_seconds: Value,
    /// The path string whose identity is recorded. In a recovery journal the
    /// candidate identity is the staged app `<staging_dir>/AntonCU.app`; the
    /// apply state machine removes its parent staging directory after a
    /// healthy apply.
    #[serde(rename = "open-runtime-directory")]
    pub open_runtime_directory: String,
}

/// The helper identity (`kimi_cu.AutoUpdater.HelperIdentity`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HelperIdentity {
    /// The helper process id.
    pub pid: i32,
    /// The helper process's monotonic clock reading in seconds at start.
    #[serde(rename = "ownerStartedAt")]
    pub owner_started_at: f64,
}

/// The legacy recovery journal shape (`kimi_cu.UpdateJournal.LegacyState`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LegacyState {
    /// The preparing process id.
    #[serde(rename = "ownerPID")]
    pub owner_pid: i32,
    /// The preparing process's monotonic clock reading in seconds.
    #[serde(rename = "ownerStartedAt")]
    pub owner_started_at: f64,
    /// The backup bundle path.
    pub backup: String,
    /// The destination bundle path.
    pub destination: String,
    /// The recovery phase.
    pub phase: RecoveryPhase,
    /// The target release version.
    #[serde(rename = "targetVersion")]
    pub target_version: String,
}

/// The recovery journal phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecoveryPhase {
    /// The prepared update has not swapped yet.
    #[serde(rename = "beforeSwap")]
    BeforeSwap,
    /// The swap happened and the new service is pending.
    #[serde(rename = "newServicePending")]
    NewServicePending,
    /// A failure requested rollback.
    #[serde(rename = "rollbackPending")]
    RollbackPending,
    /// The new service served a healthy session. The update is committed.
    #[serde(rename = "committed")]
    Committed,
}

/// The recovery journal (`kimi_cu.UpdateJournal.State`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateRecoveryJournal {
    /// The preparing process id, which is the service process that staged
    /// the update and wrote the journal.
    #[serde(rename = "ownerPID")]
    pub owner_pid: i32,
    /// The preparing process's monotonic clock reading in seconds at
    /// `update.prepare`, from the injected `Clock` (not a Unix timestamp and
    /// not a process start time).
    #[serde(rename = "ownerStartedAt")]
    pub owner_started_at: f64,
    /// The backup bundle path.
    pub backup: String,
    /// The destination bundle path.
    pub destination: String,
    /// The optional previous app path.
    #[serde(
        rename = "previousApp",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub previous_app: Option<String>,
    /// The identity of the original bundle, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<FileIdentity>,
    /// The identity of the staged candidate bundle.
    pub candidate: FileIdentity,
    /// The current recovery phase.
    pub phase: RecoveryPhase,
}

/// Create the state directory with mode `0700` when absent.
///
/// # Errors
///
/// Return [`UpdateError::StagingFailed`] when the directory cannot be created
/// or its mode cannot be set.
pub fn ensure_state_dir(dir: &Path) -> Result<(), UpdateError> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true).mode(STATE_DIR_MODE);
    builder
        .create(dir)
        .map_err(|_| UpdateError::StagingFailed)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(STATE_DIR_MODE))
        .map_err(|_| UpdateError::StagingFailed)
}

/// Write `bytes` into a new `0600` file atomically.
///
/// # Errors
///
/// Return [`UpdateError::StagingFailed`] when the parent cannot be created,
/// the temporary file cannot be written or the rename fails.
pub fn write_private_file(path: &Path, bytes: &[u8]) -> Result<(), UpdateError> {
    if let Some(parent) = path.parent() {
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true).mode(STATE_DIR_MODE);
        builder
            .create(parent)
            .map_err(|_| UpdateError::StagingFailed)?;
    }
    write_atomic(path, bytes)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), UpdateError> {
    let parent = path.parent().ok_or(UpdateError::StagingFailed)?;
    let name = path.file_name().ok_or(UpdateError::StagingFailed)?;
    let nonce = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let temp = parent.join(format!(
        ".{}.{}.{}.tmp",
        name.to_string_lossy(),
        std::process::id(),
        nonce
    ));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true).mode(FILE_MODE);
    let mut file = options
        .open(&temp)
        .map_err(|_| UpdateError::StagingFailed)?;
    let write_result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if write_result.is_err() {
        let _ = fs::remove_file(&temp);
        return Err(UpdateError::StagingFailed);
    }
    if fs::rename(&temp, path).is_err() {
        let _ = fs::remove_file(&temp);
        return Err(UpdateError::StagingFailed);
    }
    Ok(())
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), UpdateError> {
    let bytes = serde_json::to_vec(value).map_err(|_| UpdateError::StagingFailed)?;
    write_private_file(path, &bytes)
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, UpdateError> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| UpdateError::SchemaUnreadable),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(UpdateError::SchemaUnreadable),
    }
}

/// Write `update-state.json` atomically with mode `0600`.
///
/// # Errors
///
/// Return [`UpdateError::StagingFailed`] on an I/O or serialization failure.
pub fn write_update_state(dir: &Path, state: &UpdateState) -> Result<(), UpdateError> {
    ensure_state_dir(dir)?;
    write_json(&dir.join(UPDATE_STATE_FILE), state)
}

/// Read `update-state.json`, or return `None` when it is absent.
///
/// # Errors
///
/// Return [`UpdateError::SchemaUnreadable`] when the file cannot be read or
/// decoded.
pub fn read_update_state(dir: &Path) -> Result<Option<UpdateState>, UpdateError> {
    read_json(&dir.join(UPDATE_STATE_FILE))
}

/// Write `auto-upgrade-status.json` atomically with mode `0600`.
///
/// # Errors
///
/// Return [`UpdateError::StagingFailed`] on an I/O or serialization failure.
pub fn write_auto_upgrade_status(
    dir: &Path,
    status: &AutoUpgradeStatus,
) -> Result<(), UpdateError> {
    ensure_state_dir(dir)?;
    write_json(&dir.join(AUTO_UPGRADE_STATUS_FILE), status)
}

/// Read `auto-upgrade-status.json`, or return `None` when it is absent.
///
/// # Errors
///
/// Return [`UpdateError::SchemaUnreadable`] when the file cannot be read or
/// decoded.
pub fn read_auto_upgrade_status(dir: &Path) -> Result<Option<AutoUpgradeStatus>, UpdateError> {
    read_json(&dir.join(AUTO_UPGRADE_STATUS_FILE))
}

/// Write `update-recovery.json` atomically with mode `0600`.
///
/// # Errors
///
/// Return [`UpdateError::StagingFailed`] on an I/O or serialization failure.
pub fn write_recovery_journal(
    dir: &Path,
    journal: &UpdateRecoveryJournal,
) -> Result<(), UpdateError> {
    ensure_state_dir(dir)?;
    write_json(&dir.join(UPDATE_RECOVERY_FILE), journal)
}

/// Read `update-recovery.json`, or return `None` when it is absent.
///
/// # Errors
///
/// Return [`UpdateError::SchemaUnreadable`] when the file cannot be read or
/// decoded.
pub fn read_recovery_journal(dir: &Path) -> Result<Option<UpdateRecoveryJournal>, UpdateError> {
    read_json(&dir.join(UPDATE_RECOVERY_FILE))
}

/// Remove `update-recovery.json`; an absent file is not an error.
///
/// # Errors
///
/// Return [`UpdateError::StagingFailed`] when the file exists and cannot be
/// removed.
pub fn remove_recovery_journal(dir: &Path) -> Result<(), UpdateError> {
    match fs::remove_file(dir.join(UPDATE_RECOVERY_FILE)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(UpdateError::StagingFailed),
    }
}

/// Return the path of the recovery journal file under `dir`.
#[must_use]
pub fn recovery_journal_path(dir: &Path) -> PathBuf {
    dir.join(UPDATE_RECOVERY_FILE)
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The cross-process update activity lease and fence (RT129, RT95).
//!
//! The lease directory `<state_dir>/upgrade-activity` holds one
//! `recording.lease` and one `maintenance.lease` file. Each file is created
//! with `create_new` at mode 0600 and records the owner pid, start time and
//! uid. A stale owner is reclaimed when the injected platform reports that
//! the owner process is gone. No OS or descriptor type appears in this
//! module: the platform trait carries the process checks and `cu-service`
//! carries the descriptor inheritance check.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// The lease directory name under the state root.
pub const LEASE_DIR: &str = "upgrade-activity";

/// The live recording lease file name.
pub const RECORDING_LEASE_FILE: &str = "recording.lease";

/// The in-flight maintenance lease file name.
pub const MAINTENANCE_LEASE_FILE: &str = "maintenance.lease";

/// The environment variable that carries the inherited maintenance descriptor.
pub const INHERITED_MAINTENANCE_ENV: &str = "ANTON_CU_RECORDING_MAINTENANCE_FD";

/// The lease directory mode: only the user may read, write or enter it.
pub const LEASE_DIR_MODE: u32 = 0o700;

/// The lease file mode: only the user may read or write it.
pub const LEASE_FILE_MODE: u32 = 0o600;

/// The platform process checks used by the lease state machine.
pub trait LeasePlatform {
    /// Return whether the process `pid` that started at `started_at` is alive.
    fn process_alive(&self, pid: u32, started_at: f64) -> bool;

    /// Return the current process id.
    fn current_pid(&self) -> u32;

    /// Return the current user id.
    fn current_uid(&self) -> u32;
}

/// A typed activity-lease failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaseError {
    /// Another live recording lease blocks a recording acquisition.
    RecordingActive,
    /// A live maintenance lease blocks a recording acquisition.
    MaintenanceActive,
    /// A live recording lease blocks maintenance.
    BlockedByRecording,
    /// Another live maintenance lease blocks maintenance.
    BlockedByOperation,
    /// The inherited maintenance descriptor is invalid or does not match.
    InvalidDescriptor,
    /// A lease file operation failed.
    Io,
}

impl LeaseError {
    /// Return the stable wire error code.
    #[must_use]
    pub const fn error_code(self) -> &'static str {
        match self {
            Self::BlockedByRecording => "update_blocked_recording",
            Self::BlockedByOperation => "update_blocked_operation",
            Self::RecordingActive
            | Self::MaintenanceActive
            | Self::InvalidDescriptor
            | Self::Io => "update_apply_failed",
        }
    }

    /// Return the human-readable error text.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::RecordingActive => "a recording lease is already active",
            Self::MaintenanceActive => "a maintenance lease is already active",
            Self::BlockedByRecording => "a recording is live; the update is blocked",
            Self::BlockedByOperation => "another maintenance operation is active",
            Self::InvalidDescriptor => "the inherited maintenance descriptor is invalid",
            Self::Io => "the activity lease operation failed",
        }
    }
}

impl fmt::Display for LeaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())
    }
}

impl std::error::Error for LeaseError {}

/// The persisted owner record in one lease file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LeaseOwner {
    pid: u32,
    #[serde(rename = "startedAt")]
    started_at: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    uid: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LeaseKind {
    Recording,
    Maintenance,
}

impl LeaseKind {
    const fn file_name(self) -> &'static str {
        match self {
            Self::Recording => RECORDING_LEASE_FILE,
            Self::Maintenance => MAINTENANCE_LEASE_FILE,
        }
    }
}

/// A held activity lease that removes its own file on release or drop.
#[derive(Debug)]
pub struct RecordingActivityLease {
    path: PathBuf,
    owner: LeaseOwner,
}

impl RecordingActivityLease {
    /// Acquire the live recording lease under `state_dir`.
    ///
    /// # Errors
    ///
    /// Return [`LeaseError::RecordingActive`] when a live recording lease
    /// exists, [`LeaseError::MaintenanceActive`] when a live maintenance
    /// lease exists, and [`LeaseError::Io`] when the lease file cannot be
    /// read, created or permissioned.
    pub fn acquire_recording(
        state_dir: &Path,
        platform: &dyn LeasePlatform,
    ) -> Result<Self, LeaseError> {
        acquire(state_dir, platform, LeaseKind::Recording)
    }

    /// Acquire the maintenance lease for an in-flight update apply.
    ///
    /// # Errors
    ///
    /// Return [`LeaseError::BlockedByRecording`] when a live recording lease
    /// exists, [`LeaseError::BlockedByOperation`] when another live
    /// maintenance lease exists, and [`LeaseError::Io`] when the lease file
    /// cannot be read, created or permissioned.
    pub fn acquire_maintenance(
        state_dir: &Path,
        platform: &dyn LeasePlatform,
    ) -> Result<Self, LeaseError> {
        acquire(state_dir, platform, LeaseKind::Maintenance)
    }

    /// Refuse when a live recording lease or another live maintenance lease
    /// blocks the update apply.
    ///
    /// # Errors
    ///
    /// Return [`LeaseError::BlockedByRecording`] when a live recording lease
    /// exists, [`LeaseError::BlockedByOperation`] when another live
    /// maintenance lease exists, and [`LeaseError::Io`] when a lease file
    /// cannot be read or a stale lease cannot be removed.
    pub fn require_maintenance(
        state_dir: &Path,
        platform: &dyn LeasePlatform,
    ) -> Result<(), LeaseError> {
        let directory = lease_dir(state_dir);
        if !directory.is_dir() {
            return Ok(());
        }
        if live_owner(&directory, RECORDING_LEASE_FILE, platform)?.is_some() {
            return Err(LeaseError::BlockedByRecording);
        }
        match live_owner(&directory, MAINTENANCE_LEASE_FILE, platform)? {
            Some(owner) if owner.pid == platform.current_pid() => Ok(()),
            Some(_) => Err(LeaseError::BlockedByOperation),
            None => Ok(()),
        }
    }

    /// Release this lease file when this owner still holds it.
    pub fn release(self) {
        drop(self);
    }
}

impl Drop for RecordingActivityLease {
    fn drop(&mut self) {
        let _ = release_if_owned(&self.path, &self.owner);
    }
}

fn lease_dir(state_dir: &Path) -> PathBuf {
    state_dir.join(LEASE_DIR)
}

fn ensure_lease_dir(directory: &Path) -> Result<(), LeaseError> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true).mode(LEASE_DIR_MODE);
    builder.create(directory).map_err(|_| LeaseError::Io)?;
    fs::set_permissions(directory, fs::Permissions::from_mode(LEASE_DIR_MODE))
        .map_err(|_| LeaseError::Io)
}

fn now_seconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |duration| duration.as_secs_f64())
}

fn read_owner(path: &Path) -> Result<Option<LeaseOwner>, LeaseError> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| LeaseError::Io),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(LeaseError::Io),
    }
}

fn remove_lease_file(path: &Path) -> Result<(), LeaseError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(LeaseError::Io),
    }
}

fn live_owner(
    directory: &Path,
    file_name: &str,
    platform: &dyn LeasePlatform,
) -> Result<Option<LeaseOwner>, LeaseError> {
    let path = directory.join(file_name);
    let Some(owner) = read_owner(&path)? else {
        return Ok(None);
    };
    if platform.process_alive(owner.pid, owner.started_at) {
        return Ok(Some(owner));
    }
    remove_lease_file(&path)?;
    Ok(None)
}

fn acquire(
    state_dir: &Path,
    platform: &dyn LeasePlatform,
    kind: LeaseKind,
) -> Result<RecordingActivityLease, LeaseError> {
    let directory = lease_dir(state_dir);
    ensure_lease_dir(&directory)?;
    let recording = live_owner(&directory, RECORDING_LEASE_FILE, platform)?;
    let maintenance = live_owner(&directory, MAINTENANCE_LEASE_FILE, platform)?;
    match kind {
        LeaseKind::Recording => {
            if recording.is_some() {
                return Err(LeaseError::RecordingActive);
            }
            if maintenance.is_some() {
                return Err(LeaseError::MaintenanceActive);
            }
        }
        LeaseKind::Maintenance => {
            if recording.is_some() {
                return Err(LeaseError::BlockedByRecording);
            }
            if maintenance.is_some() {
                return Err(LeaseError::BlockedByOperation);
            }
        }
    }
    let owner = LeaseOwner {
        pid: platform.current_pid(),
        started_at: now_seconds(),
        uid: Some(platform.current_uid()),
    };
    let path = directory.join(kind.file_name());
    write_owner(&path, &owner)?;
    Ok(RecordingActivityLease { path, owner })
}

fn write_owner(path: &Path, owner: &LeaseOwner) -> Result<(), LeaseError> {
    let bytes = serde_json::to_vec(owner).map_err(|_| LeaseError::Io)?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true).mode(LEASE_FILE_MODE);
    let Ok(mut file) = options.open(path) else {
        return Err(LeaseError::Io);
    };
    let result = file
        .set_permissions(fs::Permissions::from_mode(LEASE_FILE_MODE))
        .and_then(|()| file.write_all(&bytes))
        .and_then(|()| file.sync_all());
    drop(file);
    match result {
        Ok(()) => Ok(()),
        Err(_) => {
            let _ = fs::remove_file(path);
            Err(LeaseError::Io)
        }
    }
}

fn release_if_owned(path: &Path, owner: &LeaseOwner) -> Result<(), LeaseError> {
    let current = read_owner(path)?;
    if current.as_ref() != Some(owner) {
        return Ok(());
    }
    remove_lease_file(path)
}

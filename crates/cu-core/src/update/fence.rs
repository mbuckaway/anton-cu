// SPDX-License-Identifier: LicenseRef-Proprietary

//! The cross-process update activity lease and fence (RT129, RT95).
//!
//! The lease directory `<state_dir>/upgrade-activity` holds one
//! `recording.lease` and one `maintenance.lease` file. Each file is published
//! atomically: the owner record is written to a private temporary file, the
//! temporary file is locked with the platform's exclusive advisory lock and
//! then hard-linked to the lease name, which fails when a lease already
//! exists. The lock stays held through the publishing file handle for the
//! lifetime of the returned lease, so the kernel releases it when the owner
//! process exits.
//!
//! A stale owner is reclaimed only while the reclaimer holds the exclusive
//! lock on the stale lease inode and after re-verifying that the lease path
//! still names that inode, so two concurrent acquirers cannot both win.
//! `cu-service` carries the descriptor inheritance check.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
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

/// The number of probe or acquire attempts before contention returns an I/O
/// failure.
const LEASE_ATTEMPTS: usize = 16;

/// The next temporary lease-file nonce.
static NEXT_TEMP: AtomicU64 = AtomicU64::new(1);

/// The platform process and file-lock checks used by the lease state machine.
pub trait LeasePlatform {
    /// Return whether the process `pid` that started at `started_at` is alive.
    ///
    /// `started_at` is the Unix-epoch seconds process start time recorded in
    /// the lease. A live pid whose process start time is later than
    /// `started_at` reused the pid and is stale. When the platform cannot
    /// read the process start time, the check falls back to pid liveness
    /// alone.
    fn process_alive(&self, pid: u32, started_at: f64) -> bool;

    /// Return the Unix-epoch seconds start time of the process `pid`, or
    /// `None` when the platform cannot read it.
    fn process_started_at(&self, pid: u32) -> Option<f64>;

    /// Return the current process id.
    fn current_pid(&self) -> u32;

    /// Return the current user id.
    fn current_uid(&self) -> u32;

    /// Try to take a non-blocking exclusive advisory lock on `file`.
    ///
    /// Return `Ok(true)` when this open file description holds the lock,
    /// `Ok(false)` when another open file description holds it, and the I/O
    /// error otherwise. The lock ends when `file` closes.
    ///
    /// # Errors
    ///
    /// Return the operating-system error when the lock operation fails.
    fn try_lock_exclusive(&self, file: &File) -> io::Result<bool>;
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

/// The outcome of one lease-file probe.
enum LeaseProbe {
    /// No lease file exists.
    Absent,
    /// A live owner holds the lease.
    Live(LeaseOwner),
    /// A stale lease was unlinked while its inode was locked.
    Reclaimed,
    /// The lease path changed while it was being probed.
    Replaced,
    /// Another reclaimer holds the exclusive lock on a stale lease inode.
    Busy,
}

/// A held activity lease that removes its own file on release or drop.
///
/// The value keeps the lease file descriptor open, so the exclusive advisory
/// lock on the lease inode stays held until the lease is dropped.
#[derive(Debug)]
pub struct RecordingActivityLease {
    path: PathBuf,
    owner: LeaseOwner,
    file: File,
}

impl RecordingActivityLease {
    /// Acquire the live recording lease under `state_dir`.
    ///
    /// # Errors
    ///
    /// Return [`LeaseError::RecordingActive`] when a live recording lease
    /// exists, [`LeaseError::MaintenanceActive`] when a live maintenance
    /// lease exists, and [`LeaseError::Io`] when the lease file cannot be
    /// read, created, locked or permissioned.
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
    /// cannot be read, created, locked or permissioned.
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
        let _ = release_if_owned(&self.path, &self.owner, &self.file);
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

fn read_owner_file(file: &File) -> Result<LeaseOwner, LeaseError> {
    let mut bytes = Vec::new();
    let mut reader = file;
    reader.read_to_end(&mut bytes).map_err(|_| LeaseError::Io)?;
    serde_json::from_slice(&bytes).map_err(|_| LeaseError::Io)
}

fn remove_lease_file(path: &Path) -> Result<(), LeaseError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(LeaseError::Io),
    }
}

fn metadata_identity(metadata: &fs::Metadata) -> (u64, u64) {
    (metadata.dev(), metadata.ino())
}

fn path_matches_file(path: &Path, file: &File) -> Result<bool, LeaseError> {
    let file_metadata = file.metadata().map_err(|_| LeaseError::Io)?;
    match fs::metadata(path) {
        Ok(path_metadata) => {
            Ok(metadata_identity(&file_metadata) == metadata_identity(&path_metadata))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(LeaseError::Io),
    }
}

fn owner_probe(owner: LeaseOwner, platform: &dyn LeasePlatform) -> LeaseProbe {
    if platform.process_alive(owner.pid, owner.started_at) {
        LeaseProbe::Live(owner)
    } else {
        LeaseProbe::Busy
    }
}

fn probe_lease(path: &Path, platform: &dyn LeasePlatform) -> Result<LeaseProbe, LeaseError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(LeaseProbe::Absent),
        Err(_) => return Err(LeaseError::Io),
    };
    let locked = platform
        .try_lock_exclusive(&file)
        .map_err(|_| LeaseError::Io)?;
    let owner = read_owner_file(&file)?;
    if !locked {
        return Ok(owner_probe(owner, platform));
    }
    if platform.process_alive(owner.pid, owner.started_at) {
        return Ok(LeaseProbe::Live(owner));
    }
    if !path_matches_file(path, &file)? {
        return Ok(LeaseProbe::Replaced);
    }
    remove_lease_file(path)?;
    Ok(LeaseProbe::Reclaimed)
}

fn live_owner(
    directory: &Path,
    file_name: &str,
    platform: &dyn LeasePlatform,
) -> Result<Option<LeaseOwner>, LeaseError> {
    let path = directory.join(file_name);
    for _ in 0..LEASE_ATTEMPTS {
        match probe_lease(&path, platform)? {
            LeaseProbe::Absent | LeaseProbe::Reclaimed => return Ok(None),
            LeaseProbe::Live(owner) => return Ok(Some(owner)),
            LeaseProbe::Replaced | LeaseProbe::Busy => std::thread::yield_now(),
        }
    }
    Err(LeaseError::Io)
}

fn conflict(
    directory: &Path,
    platform: &dyn LeasePlatform,
    kind: LeaseKind,
) -> Result<Option<LeaseError>, LeaseError> {
    let recording = live_owner(directory, RECORDING_LEASE_FILE, platform)?.is_some();
    let maintenance = live_owner(directory, MAINTENANCE_LEASE_FILE, platform)?.is_some();
    let error = match kind {
        LeaseKind::Recording if recording => Some(LeaseError::RecordingActive),
        LeaseKind::Recording if maintenance => Some(LeaseError::MaintenanceActive),
        LeaseKind::Maintenance if recording => Some(LeaseError::BlockedByRecording),
        LeaseKind::Maintenance if maintenance => Some(LeaseError::BlockedByOperation),
        LeaseKind::Recording | LeaseKind::Maintenance => None,
    };
    Ok(error)
}

fn acquire(
    state_dir: &Path,
    platform: &dyn LeasePlatform,
    kind: LeaseKind,
) -> Result<RecordingActivityLease, LeaseError> {
    let directory = lease_dir(state_dir);
    ensure_lease_dir(&directory)?;
    for _ in 0..LEASE_ATTEMPTS {
        if let Some(error) = conflict(&directory, platform, kind)? {
            return Err(error);
        }
        let pid = platform.current_pid();
        let owner = LeaseOwner {
            pid,
            started_at: platform.process_started_at(pid).unwrap_or_else(now_seconds),
            uid: Some(platform.current_uid()),
        };
        let path = directory.join(kind.file_name());
        if let Some(file) = try_publish(&path, &owner, platform)? {
            return Ok(RecordingActivityLease { path, owner, file });
        }
        std::thread::yield_now();
    }
    Err(LeaseError::Io)
}

fn create_private_file(path: &Path) -> Result<File, LeaseError> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true).mode(LEASE_FILE_MODE);
    options.open(path).map_err(|_| LeaseError::Io)
}

fn write_owner_file(
    file: &mut File,
    owner: &LeaseOwner,
    platform: &dyn LeasePlatform,
) -> Result<(), LeaseError> {
    let locked = platform
        .try_lock_exclusive(file)
        .map_err(|_| LeaseError::Io)?;
    if !locked {
        return Err(LeaseError::Io);
    }
    let bytes = serde_json::to_vec(owner).map_err(|_| LeaseError::Io)?;
    file.set_permissions(fs::Permissions::from_mode(LEASE_FILE_MODE))
        .map_err(|_| LeaseError::Io)?;
    file.write_all(&bytes).map_err(|_| LeaseError::Io)?;
    file.sync_all().map_err(|_| LeaseError::Io)
}

fn try_publish(
    path: &Path,
    owner: &LeaseOwner,
    platform: &dyn LeasePlatform,
) -> Result<Option<File>, LeaseError> {
    let Some(directory) = path.parent() else {
        return Err(LeaseError::Io);
    };
    let nonce = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let temp = directory.join(format!(".lease.{}.{nonce}.tmp", std::process::id()));
    let mut file = create_private_file(&temp)?;
    if let Err(error) = write_owner_file(&mut file, owner, platform) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    let linked = match fs::hard_link(&temp, path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        Err(_) => Err(LeaseError::Io),
    };
    let _ = fs::remove_file(&temp);
    match linked {
        Ok(true) => Ok(Some(file)),
        Ok(false) => Ok(None),
        Err(error) => Err(error),
    }
}

fn release_if_owned(path: &Path, owner: &LeaseOwner, file: &File) -> Result<(), LeaseError> {
    let current = read_owner(path)?;
    if current.as_ref() != Some(owner) {
        return Ok(());
    }
    if !path_matches_file(path, file)? {
        return Ok(());
    }
    remove_lease_file(path)
}

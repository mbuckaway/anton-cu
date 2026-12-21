// SPDX-License-Identifier: LicenseRef-Proprietary

//! The per-session lock and session record for the recording plane (RT75).
//!
//! One directory per session holds `session.json` and the lock file. The
//! directory mode is 0700 and each file mode is 0600.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::normalise::SuppressionReason;
use crate::error::RecordingError;
use crate::paths::{FILE_MODE, ROOT_MODE};

/// The session record file name.
pub const SESSION_META_FILE: &str = "session.json";

/// The session lock file name.
pub const SESSION_LOCK_FILE: &str = "session.lock";

/// The persisted session record written to `session.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionMeta {
    /// The session id.
    pub id: String,
    /// The session start time in milliseconds from the injected clock.
    pub started_at_ms: u64,
    /// The total number of suppressed events, when known.
    #[serde(default)]
    pub suppressed_event_count: u64,
    /// The suppressed event count per suppression reason, when known.
    #[serde(default)]
    pub suppressed_event_counts: BTreeMap<String, u64>,
    /// Whether the session is scoped to one task.
    pub task_only: bool,
}

impl SessionMeta {
    /// Increment the total and per-reason suppressed event counts.
    pub fn record_suppression(&mut self, reason: SuppressionReason) {
        self.suppressed_event_count = self.suppressed_event_count.saturating_add(1);
        let entry = self
            .suppressed_event_counts
            .entry(reason.as_str().to_owned())
            .or_insert(0);
        *entry = entry.saturating_add(1);
    }

    /// Write this session record to `path` with mode 0600.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::WriteFailure`] when the record cannot be
    /// encoded or the file cannot be written.
    pub fn write_to(&self, path: &Path) -> Result<(), RecordingError> {
        let bytes = serde_json::to_vec(self).map_err(|_| RecordingError::WriteFailure)?;
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(FILE_MODE)
            .open(path)
            .map_err(|_| RecordingError::WriteFailure)?;
        file.write_all(&bytes)
            .map_err(|_| RecordingError::WriteFailure)?;
        file.set_permissions(fs::Permissions::from_mode(FILE_MODE))
            .map_err(|_| RecordingError::WriteFailure)
    }
}

/// Return the directory for `session_id` under `root`.
///
/// Refuse any id that is not one normal path component, so a session id can
/// never escape the recordings root.
///
/// # Errors
///
/// Return [`RecordingError::Traversal`] when `session_id` is empty, is `.`
/// or `..`, contains a separator or otherwise has more than one component.
pub fn session_directory(root: &Path, session_id: &str) -> Result<PathBuf, RecordingError> {
    let mut components = Path::new(session_id).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(name)), None) if name == OsStr::new(session_id) => {
            Ok(root.join(session_id))
        }
        _ => Err(RecordingError::Traversal),
    }
}

/// Create the recordings root and one 0700 session directory under it.
///
/// # Errors
///
/// Return [`RecordingError::Traversal`] for a path-escaping id,
/// [`RecordingError::SessionBusy`] when the session directory already exists,
/// and [`RecordingError::WriteFailure`] when the directory cannot be created
/// or its mode cannot be set.
pub fn create_session_directory(root: &Path, session_id: &str) -> Result<PathBuf, RecordingError> {
    let directory = session_directory(root, session_id)?;
    ensure_recording_root(root)?;
    match fs::create_dir(&directory) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            return Err(RecordingError::SessionBusy);
        }
        Err(_) => return Err(RecordingError::WriteFailure),
    }
    if fs::set_permissions(&directory, fs::Permissions::from_mode(ROOT_MODE)).is_err() {
        let _ = fs::remove_dir_all(&directory);
        return Err(RecordingError::WriteFailure);
    }
    Ok(directory)
}

fn ensure_recording_root(root: &Path) -> Result<(), RecordingError> {
    fs::create_dir_all(root).map_err(|_| RecordingError::WriteFailure)?;
    fs::set_permissions(root, fs::Permissions::from_mode(ROOT_MODE))
        .map_err(|_| RecordingError::WriteFailure)
}

/// An exclusive per-session lock file; the file is removed on drop.
#[derive(Debug, PartialEq, Eq)]
pub struct SessionLock {
    path: PathBuf,
}

impl SessionLock {
    /// Try to acquire the exclusive lock file at `path`.
    ///
    /// Return `Ok(None)` when the lock file already exists, so another holder
    /// owns the session.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::WriteFailure`] when the lock file cannot be
    /// created for any reason other than existing.
    pub fn try_acquire(path: &Path) -> Result<Option<Self>, RecordingError> {
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(FILE_MODE)
            .open(path)
        {
            Ok(_file) => Ok(Some(Self {
                path: path.to_path_buf(),
            })),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(None),
            Err(_) => Err(RecordingError::WriteFailure),
        }
    }

    /// Return the lock file path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for SessionLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests;

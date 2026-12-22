// SPDX-License-Identifier: LicenseRef-Proprietary

//! The per-session lock, session record and lifecycle for the recording plane
//! (RT75, RT82).
//!
//! One directory per session holds `session.json`, `events.jsonl` and the
//! lock file. The directory mode is 0700 and each file mode is 0600.
//! [`SessionMeta`] is the persisted session record: an open session has no
//! `ended_at_ms` and no `end_reason`, and a clean end carries both. Startup
//! [`recover_interrupted_sessions`] marks every unfinished session with
//! [`END_REASON_INTERRUPTED`], and [`finalise_session`] is the single finalise
//! function shared by stop, limit expiry and shutdown. [`ProcessShutdown`]
//! runs a cleanup callback at most once.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::normalise::SuppressionReason;
use crate::error::RecordingError;
use crate::paths::{FILE_MODE, ROOT_MODE};

/// The session record file name.
pub const SESSION_META_FILE: &str = "session.json";

/// The session lock file name.
pub const SESSION_LOCK_FILE: &str = "session.lock";

/// The events file name recorded in [`SessionMeta::events_path`].
pub const EVENTS_FILE: &str = "events.jsonl";

/// The end reason written when a live session stops cleanly.
pub const END_REASON_STOPPED: &str = "tool_stopped";

/// The end reason written when recovery or shutdown marks a session interrupted.
pub const END_REASON_INTERRUPTED: &str = "interrupted";

/// The consent source recorded for an admin `recording.start` (OPEN-5).
pub const CONSENT_SOURCE_ADMIN: &str = "admin";

/// The persisted session record written to `session.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionMeta {
    /// The session id.
    pub id: String,
    /// The session start time in milliseconds from the injected clock.
    pub started_at_ms: u64,
    /// The session end time in milliseconds, absent until the session ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
    /// The reason the session ended, absent until the session ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_reason: Option<String>,
    /// The events file name stored in the session directory.
    #[serde(default = "default_events_path")]
    pub events_path: String,
    /// The total number of suppressed events, when known.
    #[serde(default)]
    pub suppressed_event_count: u64,
    /// The suppressed event count per suppression reason, when known.
    #[serde(default)]
    pub suppressed_event_counts: BTreeMap<String, u64>,
    /// Whether the session is scoped to one task.
    pub task_only: bool,
    /// The source that asserted consent for the session (OPEN-5).
    #[serde(default = "default_consent_source")]
    pub consent_source: String,
}

fn default_events_path() -> String {
    EVENTS_FILE.to_owned()
}

fn default_consent_source() -> String {
    CONSENT_SOURCE_ADMIN.to_owned()
}

impl SessionMeta {
    /// Create an open session record with no end time or end reason.
    #[must_use]
    pub fn started(
        id: impl Into<String>,
        started_at_ms: u64,
        task_only: bool,
        consent_source: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            started_at_ms,
            ended_at_ms: None,
            end_reason: None,
            events_path: default_events_path(),
            suppressed_event_count: 0,
            suppressed_event_counts: BTreeMap::new(),
            task_only,
            consent_source: consent_source.into(),
        }
    }

    /// Set the end time and end reason on the session record.
    pub fn finalise(&mut self, ended_at_ms: u64, end_reason: impl Into<String>) {
        self.ended_at_ms = Some(ended_at_ms);
        self.end_reason = Some(end_reason.into());
    }

    /// Return true when the record carries both an end time and an end reason.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.ended_at_ms.is_some() && self.end_reason.is_some()
    }

    /// Increment the total and per-reason suppressed event counts.
    pub fn record_suppression(&mut self, reason: SuppressionReason) {
        self.suppressed_event_count = self.suppressed_event_count.saturating_add(1);
        let entry = self
            .suppressed_event_counts
            .entry(reason.as_str().to_owned())
            .or_insert(0);
        *entry = entry.saturating_add(1);
    }

    /// Write this session record to `path` atomically with mode 0600.
    ///
    /// The record is written to a sibling temporary file and renamed over
    /// `path`, so a crash mid-write cannot corrupt the stored record.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::WriteFailure`] when the record cannot be
    /// encoded, the temporary file cannot be written or the rename fails.
    pub fn write_to(&self, path: &Path) -> Result<(), RecordingError> {
        let bytes = serde_json::to_vec(self).map_err(|_| RecordingError::WriteFailure)?;
        let temp = meta_temp_path(path)?;
        if let Err(error) = write_meta_temp(&temp, &bytes) {
            let _ = fs::remove_file(&temp);
            return Err(error);
        }
        if fs::rename(&temp, path).is_err() {
            let _ = fs::remove_file(&temp);
            return Err(RecordingError::WriteFailure);
        }
        Ok(())
    }
}

/// Hold the suppressed event totals recorded by the capture pipeline.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SuppressionCounts {
    /// The total number of suppressed events.
    pub total: u64,
    /// The suppressed event count per suppression reason.
    pub by_reason: BTreeMap<String, u64>,
}

/// Return the sibling temporary path used for an atomic session-record write.
fn meta_temp_path(path: &Path) -> Result<PathBuf, RecordingError> {
    let Some(name) = path.file_name() else {
        return Err(RecordingError::WriteFailure);
    };
    let mut temp_name = OsString::from(".");
    temp_name.push(name);
    temp_name.push(".tmp");
    Ok(path.with_file_name(temp_name))
}

fn write_meta_temp(path: &Path, bytes: &[u8]) -> Result<(), RecordingError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(FILE_MODE)
        .open(path)
        .map_err(|_| RecordingError::WriteFailure)?;
    file.set_permissions(fs::Permissions::from_mode(FILE_MODE))
        .map_err(|_| RecordingError::WriteFailure)?;
    file.write_all(bytes)
        .map_err(|_| RecordingError::WriteFailure)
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
    match fs::DirBuilder::new().mode(ROOT_MODE).create(&directory) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            return Err(RecordingError::SessionBusy);
        }
        Err(_) => return Err(RecordingError::WriteFailure),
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

/// Load the session record at `path`, returning `None` when the file is absent.
fn load_meta(path: &Path) -> Result<Option<SessionMeta>, RecordingError> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| RecordingError::WriteFailure),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(RecordingError::WriteFailure),
    }
}

/// Finalise the stored session record for `session_id` under `root`.
///
/// This is the single finalise path shared by stop, limit expiry and shutdown.
/// It sets `ended_at_ms` and `end_reason` and writes `session.json`.
///
/// # Errors
///
/// Return [`RecordingError::Traversal`] for a path-escaping id,
/// [`RecordingError::InvalidSession`] when the session record does not exist,
/// and [`RecordingError::WriteFailure`] when the record cannot be read,
/// decoded or written.
pub fn finalise_session(
    root: &Path,
    session_id: &str,
    ended_at_ms: u64,
    end_reason: &str,
) -> Result<SessionMeta, RecordingError> {
    let (meta_path, mut meta) = load_session_meta(root, session_id)?;
    meta.finalise(ended_at_ms, end_reason);
    meta.write_to(&meta_path)?;
    Ok(meta)
}

/// Finalise the stored session record and apply the pipeline suppression counts.
///
/// This is the single finalise path for a live coordinator session. It sets
/// `ended_at_ms`, `end_reason` and the suppressed event counts, and writes
/// `session.json` atomically.
///
/// # Errors
///
/// Return [`RecordingError::Traversal`] for a path-escaping id,
/// [`RecordingError::InvalidSession`] when the session record does not exist,
/// and [`RecordingError::WriteFailure`] when the record cannot be read,
/// decoded or written.
pub fn finalise_session_with_suppression(
    root: &Path,
    session_id: &str,
    ended_at_ms: u64,
    end_reason: &str,
    counts: &SuppressionCounts,
) -> Result<SessionMeta, RecordingError> {
    let (meta_path, mut meta) = load_session_meta(root, session_id)?;
    meta.suppressed_event_count = counts.total;
    meta.suppressed_event_counts = counts.by_reason.clone();
    meta.finalise(ended_at_ms, end_reason);
    meta.write_to(&meta_path)?;
    Ok(meta)
}

fn load_session_meta(
    root: &Path,
    session_id: &str,
) -> Result<(PathBuf, SessionMeta), RecordingError> {
    let meta_path = session_directory(root, session_id)?.join(SESSION_META_FILE);
    let Some(meta) = load_meta(&meta_path)? else {
        return Err(RecordingError::InvalidSession);
    };
    Ok((meta_path, meta))
}

/// Remove the session directory for `session_id` under `root`.
///
/// An already-removed directory succeeds, so the discard is idempotent.
///
/// # Errors
///
/// Return [`RecordingError::Traversal`] for a path-escaping id and
/// [`RecordingError::WriteFailure`] when the directory cannot be removed.
pub fn discard_session(root: &Path, session_id: &str) -> Result<(), RecordingError> {
    let directory = session_directory(root, session_id)?;
    match fs::remove_dir_all(&directory) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(RecordingError::WriteFailure),
    }
}

/// Mark every unfinished session in the `task_only` scope as interrupted.
///
/// A session is unfinished when it has neither a clean end nor the interrupted
/// marker. Return the marked records sorted by session id. Skip directories
/// without `session.json`.
///
/// # Errors
///
/// Return [`RecordingError::WriteFailure`] when the root cannot be read, a
/// record cannot be decoded or a record cannot be written.
pub fn recover_interrupted_sessions(
    task_only: bool,
    root: &Path,
) -> Result<Vec<SessionMeta>, RecordingError> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err(RecordingError::WriteFailure),
    };
    let mut recovered = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|_| RecordingError::WriteFailure)?;
        if !entry.path().is_dir() {
            continue;
        }
        if entry.file_name().to_str().is_none() {
            continue;
        }
        let meta_path = entry.path().join(SESSION_META_FILE);
        let Some(mut meta) = load_meta(&meta_path)? else {
            continue;
        };
        if meta.task_only != task_only
            || meta.is_complete()
            || meta.end_reason.as_deref() == Some(END_REASON_INTERRUPTED)
        {
            continue;
        }
        meta.end_reason = Some(END_REASON_INTERRUPTED.to_owned());
        meta.write_to(&meta_path)?;
        recovered.push(meta);
    }
    recovered.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(recovered)
}

/// Run a process-shutdown cleanup callback at most once.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ProcessShutdown {
    finished: bool,
}

impl ProcessShutdown {
    /// Create a shutdown guard that has not run its cleanup.
    #[must_use]
    pub const fn new() -> Self {
        Self { finished: false }
    }

    /// Run `cleanup` once and return true; later calls do nothing and return false.
    pub fn finish(&mut self, cleanup: impl FnOnce()) -> bool {
        if self.finished {
            return false;
        }
        self.finished = true;
        cleanup();
        true
    }

    /// Return true when the cleanup already ran.
    #[must_use]
    pub const fn is_finished(&self) -> bool {
        self.finished
    }
}

#[cfg(test)]
mod tests;

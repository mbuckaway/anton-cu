// SPDX-License-Identifier: LicenseRef-Proprietary

//! The per-session recording storage (RT81).
//!
//! [`SessionStore`] maps the Swift `SessionStore`: it owns the recordings root
//! (`~/Library/Application Support/AntonCU/recordings`, D-10), one 0700
//! directory per session and the `events.jsonl`, `session.json` and lock file
//! URLs. [`JSONLStore`] maps `JSONLStore.append(_:) -> UInt64`, `readAll`,
//! `truncate(toOffset:)`, `replaceAll` and `truncateToZero`; each row is one
//! [`PersistedEvent`] JSON object per line produced by [`EventProjector`].
//! Swift throws map to [`RecordingError`]; a session id that escapes the root
//! returns [`RecordingError::Traversal`].
//!
//! [`RecordingService`] holds the store-side ingest for one live session: an
//! event whose expected session id names another session is dropped and
//! counted. The lock URL pairs with the existing [`crate::record::session::SessionLock`]
//! primitive, and `write_meta` replaces `session.json` through a temporary
//! file and a rename.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use super::RECORDINGS_DIR;
use super::attribution::expected_session_matches;
use super::event::{EventProjector, PersistedEvent, RecordedEvent};
use super::redact::Redactor;
use super::session::{
    SESSION_LOCK_FILE, SESSION_META_FILE, SessionMeta, create_session_directory, session_directory,
};
use crate::error::RecordingError;
use crate::paths::{FILE_MODE, InstallPaths};

pub use super::session::EVENTS_FILE;

/// The task-scoped subdirectory used by [`SessionStore::scoped`].
pub const TASK_SCOPE_DIR: &str = ".task-recordings";

/// The per-session JSONL event store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JSONLStore {
    url: PathBuf,
}

impl JSONLStore {
    /// Create a JSONL store over the file at `url`.
    #[must_use]
    pub fn new(url: impl Into<PathBuf>) -> Self {
        Self { url: url.into() }
    }

    /// Return the event file path.
    #[must_use]
    pub fn url(&self) -> &Path {
        &self.url
    }

    /// Append one event row with mode 0600 and return its byte offset.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::WriteFailure`] when the row cannot be encoded
    /// or the file cannot be opened, positioned or written.
    pub fn append(&self, event: RecordedEvent) -> Result<u64, RecordingError> {
        self.append_with_redactor(event, &Redactor::new())
    }

    /// Append one event row projected through `redactor`.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::WriteFailure`] when the row cannot be encoded
    /// or the file cannot be opened, positioned or written.
    pub fn append_with_redactor(
        &self,
        event: RecordedEvent,
        redactor: &Redactor,
    ) -> Result<u64, RecordingError> {
        let row = EventProjector::project_with(&event, redactor);
        self.append_row(&row)
    }

    /// Append one pre-projected row with mode 0600 and return its byte offset.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::WriteFailure`] when the row cannot be encoded
    /// or the file cannot be opened, positioned or written.
    pub fn append_row(&self, row: &PersistedEvent) -> Result<u64, RecordingError> {
        let bytes = encode_persisted_row(row)?;
        let mut file = open_write_file(&self.url, false)?;
        let offset = file
            .seek(SeekFrom::End(0))
            .map_err(|_| RecordingError::WriteFailure)?;
        file.write_all(&bytes)
            .map_err(|_| RecordingError::WriteFailure)?;
        Ok(offset)
    }

    /// Read all complete event rows and truncate an incomplete trailing row.
    ///
    /// Return an empty list when the file does not exist.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::WriteFailure`] when the file cannot be read,
    /// a complete row cannot be decoded or restored, or the partial tail
    /// cannot be truncated.
    pub fn read_all(&self) -> Result<Vec<RecordedEvent>, RecordingError> {
        let bytes = match fs::read(&self.url) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(_) => return Err(RecordingError::WriteFailure),
        };
        let complete_len = complete_prefix_len(&bytes);
        if complete_len < bytes.len() {
            truncate_file(
                &self.url,
                u64::try_from(complete_len).map_err(|_| RecordingError::WriteFailure)?,
            )?;
        }
        let mut events = Vec::new();
        for line in bytes
            .get(..complete_len)
            .unwrap_or(&[])
            .split(|byte| *byte == b'\n')
        {
            if line.is_empty() {
                continue;
            }
            let row: PersistedEvent =
                serde_json::from_slice(line).map_err(|_| RecordingError::WriteFailure)?;
            let event = EventProjector::restore(&row).map_err(|_| RecordingError::WriteFailure)?;
            events.push(event);
        }
        Ok(events)
    }

    /// Truncate the event file to `to_offset` bytes.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::WriteFailure`] when the file cannot be opened
    /// or truncated.
    pub fn truncate(&self, to_offset: u64) -> Result<(), RecordingError> {
        truncate_file(&self.url, to_offset)
    }

    /// Replace the event file with `events` and return each row byte offset.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::WriteFailure`] when a row cannot be encoded or
    /// the file cannot be opened or written.
    pub fn replace_all(&self, events: &[RecordedEvent]) -> Result<Vec<u64>, RecordingError> {
        let mut buffer = Vec::new();
        let mut offsets = Vec::with_capacity(events.len());
        for event in events {
            let row = encode_row(event)?;
            offsets.push(u64::try_from(buffer.len()).map_err(|_| RecordingError::WriteFailure)?);
            buffer.extend_from_slice(&row);
        }
        let mut file = open_write_file(&self.url, true)?;
        file.write_all(&buffer)
            .map_err(|_| RecordingError::WriteFailure)?;
        Ok(offsets)
    }

    /// Truncate the event file to zero bytes.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::WriteFailure`] when the file cannot be opened
    /// or written.
    pub fn truncate_to_zero(&self) -> Result<(), RecordingError> {
        self.replace_all(&[]).map(|_| ())
    }
}

/// The recordings root and per-session file paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionStore {
    root: PathBuf,
}

impl SessionStore {
    /// Create a session store rooted at `root`.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Return the recordings root derived from the state root for `home`.
    ///
    /// `lookup` receives [`crate::paths::DATA_DIR_ENV`] and mirrors
    /// [`InstallPaths::resolve`].
    #[must_use]
    pub fn default_root(lookup: impl FnOnce(&str) -> Option<String>, home: &Path) -> PathBuf {
        InstallPaths::resolve(lookup, home)
            .state_root()
            .join(RECORDINGS_DIR)
    }

    /// Return the recordings root.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Return a store rooted in the task-recording directory when `to_task` is true.
    #[must_use]
    pub fn scoped(&self, to_task: bool) -> Self {
        if to_task {
            Self {
                root: self.root.join(TASK_SCOPE_DIR),
            }
        } else {
            self.clone()
        }
    }

    /// Return the session directory under the recordings root.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::Traversal`] when `session_id` is not one
    /// normal path component.
    pub fn directory(&self, session_id: &str) -> Result<PathBuf, RecordingError> {
        session_directory(&self.root, session_id)
    }

    /// Return the `events.jsonl` path for `session_id`.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::Traversal`] when `session_id` escapes the root.
    pub fn events_url(&self, session_id: &str) -> Result<PathBuf, RecordingError> {
        self.session_file(session_id, EVENTS_FILE)
    }

    /// Return the `session.json` path for `session_id`.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::Traversal`] when `session_id` escapes the root.
    pub fn meta_url(&self, session_id: &str) -> Result<PathBuf, RecordingError> {
        self.session_file(session_id, SESSION_META_FILE)
    }

    /// Return the lock file path for `session_id`.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::Traversal`] when `session_id` escapes the root.
    pub fn lock_url(&self, session_id: &str) -> Result<PathBuf, RecordingError> {
        self.session_file(session_id, SESSION_LOCK_FILE)
    }

    /// Write `meta` to `session.json` through a temporary file and a rename.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::Traversal`] for a path-escaping id and
    /// [`RecordingError::WriteFailure`] when the directory or file cannot be
    /// created, the record cannot be encoded, or the rename fails.
    pub fn write_meta(&self, meta: &SessionMeta) -> Result<(), RecordingError> {
        let directory = self.ensure_directory(&meta.id)?;
        let target = self.meta_url(&meta.id)?;
        let temp = meta_temp_path(&directory);
        let bytes = serde_json::to_vec(meta).map_err(|_| RecordingError::WriteFailure)?;
        write_atomic(&temp, &target, &bytes)
    }

    /// Read `session.json` for `session_id`, or `None` when it is absent.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::Traversal`] for a path-escaping id and
    /// [`RecordingError::WriteFailure`] when the file cannot be read or
    /// decoded.
    pub fn read_meta(&self, session_id: &str) -> Result<Option<SessionMeta>, RecordingError> {
        let path = self.meta_url(session_id)?;
        match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|_| RecordingError::WriteFailure),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(RecordingError::WriteFailure),
        }
    }

    /// Read every session record under the root, sorted by session id.
    ///
    /// Return an empty list when the root does not exist. Skip directories
    /// without a `session.json`.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::WriteFailure`] when the root cannot be read or
    /// a session record cannot be decoded.
    pub fn all_metas(&self) -> Result<Vec<SessionMeta>, RecordingError> {
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(_) => return Err(RecordingError::WriteFailure),
        };
        let mut metas = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|_| RecordingError::WriteFailure)?;
            if !entry.path().is_dir() {
                continue;
            }
            let Some(session_id) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if let Some(meta) = self.read_meta(&session_id)? {
                metas.push(meta);
            }
        }
        metas.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(metas)
    }

    fn session_file(&self, session_id: &str, file_name: &str) -> Result<PathBuf, RecordingError> {
        Ok(self.directory(session_id)?.join(file_name))
    }

    fn ensure_directory(&self, session_id: &str) -> Result<PathBuf, RecordingError> {
        match create_session_directory(&self.root, session_id) {
            Ok(directory) => Ok(directory),
            Err(RecordingError::SessionBusy) => {
                let directory = self.directory(session_id)?;
                if directory.is_dir() {
                    Ok(directory)
                } else {
                    Err(RecordingError::WriteFailure)
                }
            }
            Err(error) => Err(error),
        }
    }
}

/// The store-side service for one live recording session.
#[derive(Debug)]
pub struct RecordingService {
    session_id: String,
    events: JSONLStore,
    suppressed_event_count: u64,
}

impl RecordingService {
    /// Bind a recording service to `session_id` under `store`.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::Traversal`] when `session_id` escapes the root.
    pub fn new(store: SessionStore, session_id: impl Into<String>) -> Result<Self, RecordingError> {
        let session_id = session_id.into();
        let events = JSONLStore::new(store.events_url(&session_id)?);
        Ok(Self {
            session_id,
            events,
            suppressed_event_count: 0,
        })
    }

    /// Append `event` unless `expected_session_id` names another session.
    ///
    /// A mismatched event is dropped and increments
    /// [`Self::suppressed_event_count`]. Return the appended row offset, or
    /// `None` when the event was dropped.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::WriteFailure`] when the event cannot be
    /// appended.
    pub fn ingest(
        &mut self,
        event: RecordedEvent,
        expected_session_id: Option<&str>,
    ) -> Result<Option<u64>, RecordingError> {
        if !expected_session_matches(&self.session_id, expected_session_id) {
            self.suppressed_event_count = self.suppressed_event_count.saturating_add(1);
            return Ok(None);
        }
        self.events.append(event).map(Some)
    }

    /// Return the live session id.
    #[must_use]
    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// Return the number of events dropped for a session id mismatch.
    #[must_use]
    pub fn suppressed_event_count(&self) -> u64 {
        self.suppressed_event_count
    }
}

fn encode_row(event: &RecordedEvent) -> Result<Vec<u8>, RecordingError> {
    let row = EventProjector::project(event);
    encode_persisted_row(&row)
}

fn encode_persisted_row(row: &PersistedEvent) -> Result<Vec<u8>, RecordingError> {
    let mut bytes = serde_json::to_vec(row).map_err(|_| RecordingError::WriteFailure)?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn complete_prefix_len(bytes: &[u8]) -> usize {
    if bytes.last() == Some(&b'\n') {
        return bytes.len();
    }
    match bytes.iter().rposition(|byte| *byte == b'\n') {
        Some(index) => index + 1,
        None => 0,
    }
}

fn open_write_file(path: &Path, truncate: bool) -> Result<File, RecordingError> {
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(truncate)
        .mode(FILE_MODE)
        .open(path)
        .map_err(|_| RecordingError::WriteFailure)?;
    file.set_permissions(fs::Permissions::from_mode(FILE_MODE))
        .map_err(|_| RecordingError::WriteFailure)?;
    Ok(file)
}

fn truncate_file(path: &Path, len: u64) -> Result<(), RecordingError> {
    let file = OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(|_| RecordingError::WriteFailure)?;
    file.set_len(len).map_err(|_| RecordingError::WriteFailure)
}

fn meta_temp_path(directory: &Path) -> PathBuf {
    directory.join(format!(".{SESSION_META_FILE}.tmp"))
}

fn write_atomic(temp: &Path, target: &Path, bytes: &[u8]) -> Result<(), RecordingError> {
    if let Err(error) = write_temp_file(temp, bytes) {
        let _ = fs::remove_file(temp);
        return Err(error);
    }
    if fs::rename(temp, target).is_err() {
        let _ = fs::remove_file(temp);
        return Err(RecordingError::WriteFailure);
    }
    Ok(())
}

fn write_temp_file(path: &Path, bytes: &[u8]) -> Result<(), RecordingError> {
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

#[cfg(test)]
mod tests;

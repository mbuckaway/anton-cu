// SPDX-License-Identifier: LicenseRef-Proprietary

//! The action journal sidecar `actions.jsonl` (RT84; `DESIGN.md` §6.5; D-18).
//!
//! [`ActionJournal`] maps `RecordingActionJournal`: `begin_session`, `begin`,
//! `started`, `finish` and `end_session` emit one JSON object per line into the
//! session directory. The filename is port-defined as `actions.jsonl` because
//! the source filename is unrecovered (D-18). Caps on queued items, queued
//! bytes and pending actions drop an over-cap record with a counted reason
//! instead of blocking the tool call. Swift throws map to [`RecordingError`].

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::RecordingError;
use crate::paths::FILE_MODE;

use super::attribution::RecordedActionClient;

/// The port-defined action journal filename (D-18).
pub const FILENAME: &str = "actions.jsonl";

/// The journal row schema version.
pub const JOURNAL_SCHEMA_VERSION: u32 = 1;

/// The default cap on queued journal items.
pub const DEFAULT_MAX_QUEUED_ITEMS: usize = 256;

/// The default cap on queued journal bytes.
pub const DEFAULT_MAX_QUEUED_BYTES: usize = 256 * 1024;

/// The default cap on pending actions in one session.
pub const DEFAULT_MAX_PENDING_ACTIONS: usize = 64;

/// The bounds on the journal queue and pending actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JournalCaps {
    /// The maximum number of queued journal records.
    pub max_queued_items: usize,
    /// The maximum total byte length of queued journal records.
    pub max_queued_bytes: usize,
    /// The maximum number of actions that are pending at once.
    pub max_pending_actions: usize,
}

impl Default for JournalCaps {
    fn default() -> Self {
        Self {
            max_queued_items: DEFAULT_MAX_QUEUED_ITEMS,
            max_queued_bytes: DEFAULT_MAX_QUEUED_BYTES,
            max_pending_actions: DEFAULT_MAX_PENDING_ACTIONS,
        }
    }
}

/// The reason one journal record was dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DropReason {
    /// The queued item cap was reached.
    QueuedItems,
    /// The queued byte cap was reached.
    QueuedBytes,
    /// The pending action cap was reached.
    PendingActions,
}

impl DropReason {
    /// Return the counted drop reason string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::QueuedItems => "queued_items",
            Self::QueuedBytes => "queued_bytes",
            Self::PendingActions => "pending_actions",
        }
    }
}

/// The outcome recorded when an action finishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionOutcome {
    /// The tool call succeeded.
    Ok,
    /// The tool call failed.
    Error,
    /// The tool call was cancelled.
    Cancelled,
    /// The tool call was cut off.
    Cutoff,
}

impl ActionOutcome {
    /// Return the recorded outcome string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Error => "error",
            Self::Cancelled => "cancelled",
            Self::Cutoff => "cutoff",
        }
    }
}

/// The handle returned by [`ActionJournal::begin`] for one accepted action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    recording_id: String,
    action_id: String,
}

impl Ticket {
    fn new(recording_id: &str, action_id: &str) -> Self {
        Self {
            recording_id: recording_id.to_owned(),
            action_id: action_id.to_owned(),
        }
    }

    /// Return the session id that owns this action.
    #[must_use]
    pub fn recording_id(&self) -> &str {
        &self.recording_id
    }

    /// Return the action id.
    #[must_use]
    pub fn action_id(&self) -> &str {
        &self.action_id
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct JournalRecord {
    schema_version: u32,
    phase: String,
    session_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    action_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    client_task_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    task_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    outcome: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    discard: Option<bool>,
}

impl JournalRecord {
    fn session(
        phase: &str,
        session_id: &str,
        task_id: Option<&str>,
        discard: Option<bool>,
    ) -> Self {
        Self {
            schema_version: JOURNAL_SCHEMA_VERSION,
            phase: phase.to_owned(),
            session_id: session_id.to_owned(),
            action_id: None,
            tool: None,
            client_task_id: None,
            task_id: task_id.map(str::to_owned),
            outcome: None,
            discard,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PendingAction {
    session_id: String,
    tool: String,
    client_task_id: Option<String>,
    task_id: Option<String>,
}

impl PendingAction {
    fn record(&self, phase: &str, action_id: &str, outcome: Option<&str>) -> JournalRecord {
        JournalRecord {
            schema_version: JOURNAL_SCHEMA_VERSION,
            phase: phase.to_owned(),
            session_id: self.session_id.clone(),
            action_id: Some(action_id.to_owned()),
            tool: Some(self.tool.clone()),
            client_task_id: self.client_task_id.clone(),
            task_id: self.task_id.clone(),
            outcome: outcome.map(str::to_owned),
            discard: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ActiveSession {
    session_id: String,
    path: PathBuf,
    task_id: Option<String>,
}

/// The per-session action journal writer with bounded queues.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionJournal {
    caps: JournalCaps,
    active: Option<ActiveSession>,
    queued: Vec<Vec<u8>>,
    queued_bytes: usize,
    pending: BTreeMap<String, PendingAction>,
    dropped: BTreeMap<DropReason, u64>,
}

impl Default for ActionJournal {
    fn default() -> Self {
        Self::new(JournalCaps::default())
    }
}

impl ActionJournal {
    /// Create a journal with explicit caps.
    #[must_use]
    pub fn new(caps: JournalCaps) -> Self {
        Self {
            caps,
            active: None,
            queued: Vec::new(),
            queued_bytes: 0,
            pending: BTreeMap::new(),
            dropped: BTreeMap::new(),
        }
    }

    /// Return the configured caps.
    #[must_use]
    pub const fn caps(&self) -> JournalCaps {
        self.caps
    }

    /// Return the live session id, when a session is active.
    #[must_use]
    pub fn session_id(&self) -> Option<&str> {
        self.active
            .as_ref()
            .map(|session| session.session_id.as_str())
    }

    /// Return the `actions.jsonl` path, when a session is active.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        self.active.as_ref().map(|session| session.path.as_path())
    }

    /// Start a journal session and create its `actions.jsonl` file.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::SessionBusy`] when a session is already
    /// active and [`RecordingError::WriteFailure`] when the file cannot be
    /// created or a record cannot be encoded.
    pub fn begin_session(
        &mut self,
        session_id: &str,
        directory: &Path,
        task_id: Option<&str>,
    ) -> Result<(), RecordingError> {
        if self.active.is_some() {
            return Err(RecordingError::SessionBusy);
        }
        let path = directory.join(FILENAME);
        create_journal_file(&path)?;
        let record = JournalRecord::session("session_begin", session_id, task_id, None);
        self.enqueue(record)?;
        self.active = Some(ActiveSession {
            session_id: session_id.to_owned(),
            path,
            task_id: task_id.map(str::to_owned),
        });
        Ok(())
    }

    /// Record the accepted phase of one action and return its ticket.
    ///
    /// Return `Ok(None)` when no session is active or the pending action cap
    /// is reached. A full queue drops the record and counts the reason while
    /// still returning the ticket, so the tool call is not blocked.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::WriteFailure`] when the record cannot be
    /// encoded.
    pub fn begin(
        &mut self,
        action_id: &str,
        client: &RecordedActionClient,
        tool: &str,
        task_id: Option<&str>,
    ) -> Result<Option<Ticket>, RecordingError> {
        let Some(session_id) = self.session_id().map(str::to_owned) else {
            return Ok(None);
        };
        if self.pending.len() >= self.caps.max_pending_actions {
            self.record_drop(DropReason::PendingActions);
            return Ok(None);
        }
        let effective_task_id = client.effective_task_id(task_id).map(str::to_owned);
        let pending = PendingAction {
            session_id: session_id.clone(),
            tool: tool.to_owned(),
            client_task_id: client.task_id.clone(),
            task_id: effective_task_id,
        };
        let record = pending.record("accepted", action_id, None);
        self.enqueue(record)?;
        self.pending.insert(action_id.to_owned(), pending);
        Ok(Some(Ticket::new(&session_id, action_id)))
    }

    /// Record the started phase of one pending action.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::InvalidSession`] when the ticket does not name
    /// an active session and pending action, and [`RecordingError::WriteFailure`]
    /// when the record cannot be encoded.
    pub fn started(&mut self, ticket: &Ticket) -> Result<(), RecordingError> {
        let record = self
            .pending_record(ticket, "started", None)?
            .ok_or(RecordingError::InvalidSession)?;
        self.enqueue(record)?;
        Ok(())
    }

    /// Record the finished phase of one pending action and release its slot.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::InvalidSession`] when the ticket does not name
    /// an active session and pending action, and [`RecordingError::WriteFailure`]
    /// when the record cannot be encoded.
    pub fn finish(
        &mut self,
        ticket: &Ticket,
        outcome: ActionOutcome,
    ) -> Result<(), RecordingError> {
        let record = self
            .pending_record(ticket, "finished", Some(outcome.as_str()))?
            .ok_or(RecordingError::InvalidSession)?;
        self.pending.remove(ticket.action_id());
        self.enqueue(record)?;
        Ok(())
    }

    /// Write every queued record to `actions.jsonl` atomically and return the
    /// count.
    ///
    /// Return zero when no session is active or the queue is empty. The
    /// existing file is replaced through a temporary file and a rename, so a
    /// failed drain leaves the file unchanged and the queue intact for retry.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::WriteFailure`] when the existing file cannot be
    /// read, or the temporary file cannot be written or renamed.
    pub fn drain(&mut self) -> Result<usize, RecordingError> {
        if self.queued.is_empty() {
            return Ok(0);
        }
        let Some(path) = self.active.as_ref().map(|session| session.path.clone()) else {
            return Ok(0);
        };
        let existing = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(_) => return Err(RecordingError::WriteFailure),
        };
        let capacity = existing.len().saturating_add(self.queued_bytes);
        let mut buffer = Vec::with_capacity(capacity);
        buffer.extend_from_slice(&existing);
        for bytes in &self.queued {
            buffer.extend_from_slice(bytes);
        }
        write_journal_atomic(&path, &buffer)?;
        let count = self.queued.len();
        self.queued.clear();
        self.queued_bytes = 0;
        Ok(count)
    }

    /// End the active session and write its `session_end` row.
    ///
    /// When `discard` is true, remove `actions.jsonl` instead of writing the
    /// row. Return true when `session_id` named the active session.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::WriteFailure`] when the file cannot be removed
    /// or the queued records cannot be written.
    pub fn end_session(&mut self, session_id: &str, discard: bool) -> Result<bool, RecordingError> {
        let Some(active) = self.active.as_ref() else {
            return Ok(false);
        };
        if active.session_id != session_id {
            return Ok(false);
        }
        if discard {
            let path = active.path.clone();
            match fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return Err(RecordingError::WriteFailure),
            }
            self.clear_active();
            return Ok(true);
        }
        let record = JournalRecord::session(
            "session_end",
            session_id,
            active.task_id.as_deref(),
            Some(false),
        );
        self.enqueue(record)?;
        self.drain()?;
        self.clear_active();
        Ok(true)
    }

    /// Return the number of records dropped for `reason`.
    #[must_use]
    pub fn dropped_count(&self, reason: DropReason) -> u64 {
        self.dropped.get(&reason).copied().unwrap_or(0)
    }

    fn pending_record(
        &self,
        ticket: &Ticket,
        phase: &str,
        outcome: Option<&str>,
    ) -> Result<Option<JournalRecord>, RecordingError> {
        let Some(active) = self.active.as_ref() else {
            return Ok(None);
        };
        if active.session_id != ticket.recording_id() {
            return Ok(None);
        }
        let Some(pending) = self.pending.get(ticket.action_id()) else {
            return Ok(None);
        };
        Ok(Some(pending.record(phase, ticket.action_id(), outcome)))
    }

    fn enqueue(&mut self, record: JournalRecord) -> Result<bool, RecordingError> {
        let bytes = encode_record(&record)?;
        if self.queued.len() >= self.caps.max_queued_items {
            self.record_drop(DropReason::QueuedItems);
            return Ok(false);
        }
        if self.queued_bytes.saturating_add(bytes.len()) > self.caps.max_queued_bytes {
            self.record_drop(DropReason::QueuedBytes);
            return Ok(false);
        }
        self.queued_bytes = self.queued_bytes.saturating_add(bytes.len());
        self.queued.push(bytes);
        Ok(true)
    }

    fn record_drop(&mut self, reason: DropReason) {
        let entry = self.dropped.entry(reason).or_insert(0);
        *entry = entry.saturating_add(1);
    }

    fn clear_active(&mut self) {
        self.active = None;
        self.queued.clear();
        self.queued_bytes = 0;
        self.pending.clear();
    }
}

fn journal_temp_path(path: &Path) -> Result<PathBuf, RecordingError> {
    let Some(name) = path.file_name() else {
        return Err(RecordingError::WriteFailure);
    };
    let mut temp_name = OsString::from(".");
    temp_name.push(name);
    temp_name.push(".tmp");
    Ok(path.with_file_name(temp_name))
}

fn write_journal_atomic(path: &Path, bytes: &[u8]) -> Result<(), RecordingError> {
    let temp = journal_temp_path(path)?;
    if let Err(error) = write_journal_temp(&temp, bytes) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    if fs::rename(&temp, path).is_err() {
        let _ = fs::remove_file(&temp);
        return Err(RecordingError::WriteFailure);
    }
    Ok(())
}

fn write_journal_temp(path: &Path, bytes: &[u8]) -> Result<(), RecordingError> {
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

fn create_journal_file(path: &Path) -> Result<(), RecordingError> {
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(FILE_MODE)
        .open(path)
        .map_err(|_| RecordingError::WriteFailure)?;
    file.set_permissions(fs::Permissions::from_mode(FILE_MODE))
        .map_err(|_| RecordingError::WriteFailure)
}

fn encode_record(record: &JournalRecord) -> Result<Vec<u8>, RecordingError> {
    let mut bytes = serde_json::to_vec(record).map_err(|_| RecordingError::WriteFailure)?;
    bytes.push(b'\n');
    Ok(bytes)
}

#[cfg(test)]
mod tests;

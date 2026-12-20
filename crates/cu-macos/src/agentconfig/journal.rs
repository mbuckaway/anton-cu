// SPDX-License-Identifier: LicenseRef-Proprietary

//! The shared backup, atomic-write, read-back, rollback and journal helpers.
//!
//! Every adapter writes through [`commit_write`]: the existing file is backed
//! up under `state_root/backups`, the new bytes land through a unique `0600`
//! temporary file created with `O_CREAT|O_EXCL` and renamed into place, the
//! file is read back and compared, and any mismatch or read-back error restores
//! the backup byte-for-byte. The journal is `0600` and holds paths, hashes and
//! outcomes only.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use cu_core::agentconfig::{self, AdapterError, AgentId, Journal, JournalEntry, Outcome};

use super::detect::{check_trusted_dir, check_trusted_file};

/// The journal file name under the state root.
pub const JOURNAL_FILE_NAME: &str = "agent-setup.json";

/// The backup directory name under the state root.
pub const BACKUP_DIR_NAME: &str = "backups";

/// The mode of every runtime file Anton-CU writes.
pub const FILE_MODE: u32 = 0o600;

/// The mode of the state root and backup directory.
pub const DIR_MODE: u32 = 0o700;

/// The number of unique names tried before a temp or backup name collision fails.
const TEMP_ATTEMPTS: u64 = 64;

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
static NEXT_BACKUP: AtomicU64 = AtomicU64::new(0);

/// A typed journal or file-write failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JournalError {
    /// A filesystem operation failed.
    Io(io::ErrorKind),
    /// The state root, backup directory, target or source failed trust checks.
    Untrusted,
    /// The existing journal file could not be parsed.
    Malformed,
    /// The read-back compared unequal and the write was rolled back.
    VerifyMismatch,
}

impl fmt::Display for JournalError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(kind) => write!(formatter, "a journal file operation failed: {kind:?}"),
            Self::Untrusted => formatter.write_str("the journal or config path is untrusted"),
            Self::Malformed => formatter.write_str("the agent-setup journal is malformed"),
            Self::VerifyMismatch => formatter.write_str("the read-back mismatch was rolled back"),
        }
    }
}

impl std::error::Error for JournalError {}

impl From<JournalError> for AdapterError {
    fn from(error: JournalError) -> Self {
        match error {
            JournalError::Io(kind) => AdapterError::Io(kind),
            JournalError::Untrusted => AdapterError::Untrusted {
                reason: error.to_string(),
            },
            JournalError::Malformed | JournalError::VerifyMismatch => AdapterError::Refused {
                reason: error.to_string(),
            },
        }
    }
}

fn io_error(error: io::Error) -> JournalError {
    JournalError::Io(error.kind())
}

fn map_trust(error: AdapterError) -> JournalError {
    match error {
        AdapterError::Io(kind) => JournalError::Io(kind),
        _ => JournalError::Untrusted,
    }
}

fn trust_dir(path: &Path) -> Result<(), JournalError> {
    check_trusted_dir(path, crate::ffi::current_uid()).map_err(map_trust)
}

fn trust_file(path: &Path) -> Result<(), JournalError> {
    check_trusted_file(path, crate::ffi::current_uid()).map_err(map_trust)
}

/// Return the journal path under `state_root`.
#[must_use]
pub fn journal_path(state_root: &Path) -> PathBuf {
    state_root.join(JOURNAL_FILE_NAME)
}

/// Return the backup directory under `state_root`.
#[must_use]
pub fn backup_dir(state_root: &Path) -> PathBuf {
    state_root.join(BACKUP_DIR_NAME)
}

fn ensure_dir(path: &Path, mode: u32) -> Result<(), JournalError> {
    trust_dir(path)?;
    fs::create_dir_all(path).map_err(io_error)?;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(io_error)?;
    trust_dir(path)
}

/// Return the candidate temporary path for `path` and `nonce`.
///
/// # Errors
///
/// Return [`JournalError::Io`] when `path` has no parent or file name.
pub(crate) fn temp_candidate(path: &Path, nonce: u64) -> Result<PathBuf, JournalError> {
    let parent = path
        .parent()
        .ok_or(JournalError::Io(io::ErrorKind::InvalidInput))?;
    let name = path
        .file_name()
        .ok_or(JournalError::Io(io::ErrorKind::InvalidInput))?;
    Ok(parent.join(format!(
        ".{}.{}.{}.tmp",
        name.to_string_lossy(),
        std::process::id(),
        nonce
    )))
}

fn create_temp(path: &Path, mode: u32, start_nonce: u64) -> Result<(PathBuf, File), JournalError> {
    for offset in 0..TEMP_ATTEMPTS {
        let candidate = temp_candidate(path, start_nonce.saturating_add(offset))?;
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&candidate)
        {
            Ok(file) => return Ok((candidate, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(io_error(error)),
        }
    }
    Err(JournalError::Io(io::ErrorKind::AlreadyExists))
}

fn write_temp(mut file: File, temp: &Path, bytes: &[u8], mode: u32) -> Result<(), JournalError> {
    let write_result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = write_result {
        let _ = fs::remove_file(temp);
        return Err(io_error(error));
    }
    if let Err(error) = fs::set_permissions(temp, fs::Permissions::from_mode(mode)) {
        let _ = fs::remove_file(temp);
        return Err(io_error(error));
    }
    Ok(())
}

/// Write `bytes` to `path` through a unique `0600` temp file and rename.
///
/// # Errors
///
/// Return [`JournalError::Io`] when a file operation fails and
/// [`JournalError::Untrusted`] when the parent or target fails a trust check.
pub fn write_file_atomic(path: &Path, bytes: &[u8], mode: u32) -> Result<(), JournalError> {
    let start = NEXT_TEMP.fetch_add(TEMP_ATTEMPTS, Ordering::Relaxed);
    write_file_atomic_with_nonce(path, bytes, mode, start)
}

/// Write `bytes` to `path` starting at an explicit temp nonce.
///
/// # Errors
///
/// Return [`JournalError::Io`] when a file operation fails and
/// [`JournalError::Untrusted`] when the parent or target fails a trust check.
pub(crate) fn write_file_atomic_with_nonce(
    path: &Path,
    bytes: &[u8],
    mode: u32,
    start_nonce: u64,
) -> Result<(), JournalError> {
    let parent = path
        .parent()
        .ok_or(JournalError::Io(io::ErrorKind::InvalidInput))?;
    trust_dir(parent)?;
    if !parent.exists() {
        fs::create_dir_all(parent).map_err(io_error)?;
        fs::set_permissions(parent, fs::Permissions::from_mode(DIR_MODE)).map_err(io_error)?;
    }
    trust_dir(parent)?;
    trust_file(path)?;
    let (temp, file) = create_temp(path, mode, start_nonce)?;
    write_temp(file, &temp, bytes, mode)?;
    match fs::rename(&temp, path) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = fs::remove_file(&temp);
            Err(io_error(error))
        }
    }
}

/// Return the collision-free backup name for `name`, `timestamp` and `sequence`.
#[must_use]
pub(crate) fn backup_candidate(
    directory: &Path,
    name: &str,
    timestamp: u64,
    sequence: u64,
) -> PathBuf {
    directory.join(format!("{name}.{timestamp}.{sequence}.bak"))
}

fn create_backup_file(
    directory: &Path,
    name: &str,
    timestamp: u64,
    start_sequence: u64,
    bytes: &[u8],
) -> Result<PathBuf, JournalError> {
    for offset in 0..TEMP_ATTEMPTS {
        let candidate = backup_candidate(
            directory,
            name,
            timestamp,
            start_sequence.saturating_add(offset),
        );
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(FILE_MODE)
            .open(&candidate)
        {
            Ok(file) => {
                write_temp(file, &candidate, bytes, FILE_MODE)?;
                return Ok(candidate);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(io_error(error)),
        }
    }
    Err(JournalError::Io(io::ErrorKind::AlreadyExists))
}

/// Back up `source` under a collision-free name with an explicit start sequence.
///
/// # Errors
///
/// Return [`JournalError::Io`] when reading or writing fails and
/// [`JournalError::Untrusted`] when the source or state root is untrusted.
pub(crate) fn backup_file_with_sequence(
    source: &Path,
    state_root: &Path,
    timestamp: u64,
    start_sequence: u64,
) -> Result<Option<PathBuf>, JournalError> {
    trust_file(source)?;
    match fs::symlink_metadata(source) {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(io_error(error)),
    }
    let bytes = fs::read(source).map_err(io_error)?;
    ensure_dir(state_root, DIR_MODE)?;
    let directory = backup_dir(state_root);
    ensure_dir(&directory, DIR_MODE)?;
    let name = source
        .file_name()
        .ok_or(JournalError::Io(io::ErrorKind::InvalidInput))?;
    let destination = create_backup_file(
        &directory,
        &name.to_string_lossy(),
        timestamp,
        start_sequence,
        &bytes,
    )?;
    Ok(Some(destination))
}

/// Back up `source` under `state_root/backups` when it exists.
///
/// Return the backup path, or `None` when the source does not exist.
///
/// # Errors
///
/// Return [`JournalError::Io`] when reading or writing fails and
/// [`JournalError::Untrusted`] when the source or state root is untrusted.
pub fn backup_file(
    source: &Path,
    state_root: &Path,
    timestamp: u64,
) -> Result<Option<PathBuf>, JournalError> {
    let start = NEXT_BACKUP.fetch_add(TEMP_ATTEMPTS, Ordering::Relaxed);
    backup_file_with_sequence(source, state_root, timestamp, start)
}

/// Back up, write atomically, read back and roll back on any mismatch or error.
///
/// `reader` performs the read-back and exists so a unit test can force a
/// mismatch without touching a real user file.
///
/// # Errors
///
/// Return [`JournalError::VerifyMismatch`] after a successful mismatch
/// rollback, the read-back I/O error after an error rollback, and another
/// [`JournalError`] when a file operation or trust check fails.
pub fn write_verified_atomic(
    path: &Path,
    bytes: &[u8],
    mode: u32,
    state_root: &Path,
    timestamp: u64,
    reader: &dyn Fn(&Path) -> io::Result<Vec<u8>>,
) -> Result<Option<PathBuf>, JournalError> {
    let backup = backup_file(path, state_root, timestamp)?;
    write_file_atomic(path, bytes, mode)?;
    let read_back = match reader(path) {
        Ok(read_back) => read_back,
        Err(error) => {
            rollback(path, backup.as_deref(), mode)?;
            return Err(io_error(error));
        }
    };
    if read_back == bytes {
        return Ok(backup);
    }
    rollback(path, backup.as_deref(), mode)?;
    Err(JournalError::VerifyMismatch)
}

fn rollback(path: &Path, backup: Option<&Path>, mode: u32) -> Result<(), JournalError> {
    match backup {
        Some(backup) => {
            let original = fs::read(backup).map_err(io_error)?;
            write_file_atomic(path, &original, mode)
        }
        None => match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(io_error(error)),
        },
    }
}

fn load_journal(path: &Path) -> Result<Journal, JournalError> {
    match fs::read(path) {
        Ok(bytes) => agentconfig::decode_journal(&bytes).map_err(|_| JournalError::Malformed),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Journal::default()),
        Err(error) => Err(io_error(error)),
    }
}

/// Append one entry to the journal under `state_root` and return its id.
///
/// # Errors
///
/// Return [`JournalError::Malformed`] when the existing journal is malformed,
/// [`JournalError::Untrusted`] when a path fails a trust check, and
/// [`JournalError::Io`] when a file operation fails.
pub fn append_journal(state_root: &Path, entry: JournalEntry) -> Result<String, JournalError> {
    ensure_dir(state_root, DIR_MODE)?;
    let path = journal_path(state_root);
    trust_file(&path)?;
    let mut journal = load_journal(&path)?;
    let id = journal.push(entry);
    let bytes = agentconfig::encode_journal(&journal).map_err(|_| JournalError::Malformed)?;
    write_file_atomic(&path, &bytes, FILE_MODE)?;
    Ok(id)
}

/// Return the last recorded `written` hash for `path`, when one exists.
///
/// # Errors
///
/// Return [`JournalError`] when the journal cannot be read or fails trust.
pub fn last_written_hash(state_root: &Path, path: &Path) -> Result<Option<String>, JournalError> {
    trust_dir(state_root)?;
    let journal_path = journal_path(state_root);
    trust_file(&journal_path)?;
    let journal = load_journal(&journal_path)?;
    let path_text = path.display().to_string();
    Ok(journal
        .entries
        .iter()
        .rev()
        .find(|entry| entry.path == path_text && entry.outcome == Outcome::Written.as_str())
        .map(|entry| entry.written_hash.clone()))
}

/// Record one agent-scope journal entry and return its id.
///
/// # Errors
///
/// Return [`JournalError`] when the journal cannot be read or written.
pub fn record_entry(
    state_root: &Path,
    agent: AgentId,
    path: &Path,
    outcome: Outcome,
    written_hash: &str,
    timestamp: u64,
) -> Result<String, JournalError> {
    append_journal(
        state_root,
        JournalEntry::new(
            agent,
            "user",
            path.display().to_string(),
            written_hash,
            outcome,
            timestamp,
        ),
    )
}

/// Write a verified change and journal the requested outcome.
///
/// # Errors
///
/// Return the journal error when the write, read-back or journal fails.
pub fn commit_write(
    agent: AgentId,
    path: &Path,
    bytes: &[u8],
    state_root: &Path,
    timestamp: u64,
    outcome: Outcome,
) -> Result<String, JournalError> {
    match write_verified_atomic(
        path,
        bytes,
        FILE_MODE,
        state_root,
        timestamp,
        &|candidate| fs::read(candidate),
    ) {
        Ok(_) => record_entry(
            state_root,
            agent,
            path,
            outcome,
            &agentconfig::sha256_hex(bytes),
            timestamp,
        ),
        Err(JournalError::VerifyMismatch) => {
            let _ = record_entry(state_root, agent, path, Outcome::RolledBack, "", timestamp);
            Err(JournalError::VerifyMismatch)
        }
        Err(error) => Err(error),
    }
}

/// Record a conflict refusal without storing any user content.
///
/// # Errors
///
/// Return [`JournalError`] when the journal cannot be written.
pub fn record_conflict(
    state_root: &Path,
    agent: AgentId,
    path: &Path,
    timestamp: u64,
) -> Result<String, JournalError> {
    record_entry(state_root, agent, path, Outcome::Conflict, "", timestamp)
}

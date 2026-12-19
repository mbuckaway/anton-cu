// SPDX-License-Identifier: LicenseRef-Proprietary

//! The shared backup, atomic-write, read-back, rollback and journal helpers.
//!
//! Every adapter writes through [`commit_write`]: the existing file is backed
//! up under `state_root/backups`, the new bytes land through a temporary file
//! and rename, the file is read back and compared, and a mismatch restores the
//! backup byte-for-byte. The journal is `0600` and holds paths, hashes and
//! outcomes only.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use cu_core::agentconfig::{self, AgentId, Journal, JournalEntry, Outcome};

/// The journal file name under the state root.
pub const JOURNAL_FILE_NAME: &str = "agent-setup.json";

/// The backup directory name under the state root.
pub const BACKUP_DIR_NAME: &str = "backups";

/// The mode of every runtime file Anton-CU writes.
pub const FILE_MODE: u32 = 0o600;

/// The mode of the state root and backup directory.
pub const DIR_MODE: u32 = 0o700;

/// A typed journal or file-write failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JournalError {
    /// A filesystem operation failed.
    Io(io::ErrorKind),
    /// The existing journal file could not be parsed.
    Malformed,
    /// The read-back compared unequal and the write was rolled back.
    VerifyMismatch,
}

impl fmt::Display for JournalError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(kind) => write!(formatter, "a journal file operation failed: {kind:?}"),
            Self::Malformed => formatter.write_str("the agent-setup journal is malformed"),
            Self::VerifyMismatch => formatter.write_str("the read-back mismatch was rolled back"),
        }
    }
}

impl std::error::Error for JournalError {}

impl From<JournalError> for cu_core::agentconfig::AdapterError {
    fn from(error: JournalError) -> Self {
        match error {
            JournalError::Io(kind) => cu_core::agentconfig::AdapterError::Io(kind),
            JournalError::Malformed => cu_core::agentconfig::AdapterError::Refused {
                reason: error.to_string(),
            },
            JournalError::VerifyMismatch => cu_core::agentconfig::AdapterError::Refused {
                reason: error.to_string(),
            },
        }
    }
}

fn io_error(error: io::Error) -> JournalError {
    JournalError::Io(error.kind())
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
    fs::create_dir_all(path).map_err(io_error)?;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(io_error)
}

/// Write `bytes` to `path` through a temporary file in the same directory.
///
/// # Errors
///
/// Return [`JournalError::Io`] when the temp file, rename or metadata fails.
pub fn write_file_atomic(path: &Path, bytes: &[u8], mode: u32) -> Result<(), JournalError> {
    let parent = path
        .parent()
        .ok_or(JournalError::Io(io::ErrorKind::InvalidInput))?;
    fs::create_dir_all(parent).map_err(io_error)?;
    let name = path
        .file_name()
        .ok_or(JournalError::Io(io::ErrorKind::InvalidInput))?;
    let temp = parent.join(format!(".{}.tmp", name.to_string_lossy()));
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(mode)
        .open(&temp)
        .map_err(io_error)?;
    file.write_all(bytes).map_err(io_error)?;
    file.sync_all().map_err(io_error)?;
    drop(file);
    fs::set_permissions(&temp, fs::Permissions::from_mode(mode)).map_err(io_error)?;
    match fs::rename(&temp, path) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = fs::remove_file(&temp);
            Err(io_error(error))
        }
    }
}

/// Back up `source` under `state_root/backups` when it exists.
///
/// Return the backup path, or `None` when the source does not exist.
///
/// # Errors
///
/// Return [`JournalError::Io`] when reading or writing fails.
pub fn backup_file(
    source: &Path,
    state_root: &Path,
    timestamp: u64,
) -> Result<Option<PathBuf>, JournalError> {
    match fs::symlink_metadata(source) {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(io_error(error)),
    }
    let bytes = fs::read(source).map_err(io_error)?;
    let dir = backup_dir(state_root);
    ensure_dir(&dir, DIR_MODE)?;
    let name = source
        .file_name()
        .ok_or(JournalError::Io(io::ErrorKind::InvalidInput))?;
    let dest = dir.join(format!("{}.{timestamp}.bak", name.to_string_lossy()));
    write_file_atomic(&dest, &bytes, FILE_MODE)?;
    Ok(Some(dest))
}

/// Back up, write atomically, read back and roll back on any mismatch.
///
/// `reader` performs the read-back and exists so a unit test can force a
/// mismatch without touching a real user file.
///
/// # Errors
///
/// Return [`JournalError::VerifyMismatch`] after a successful rollback, and
/// [`JournalError::Io`] when a file operation fails.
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
    let read_back = reader(path).map_err(io_error)?;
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
/// Return [`JournalError::Malformed`] when the existing journal is malformed
/// and [`JournalError::Io`] when a file operation fails.
pub fn append_journal(state_root: &Path, entry: JournalEntry) -> Result<String, JournalError> {
    ensure_dir(state_root, DIR_MODE)?;
    let path = journal_path(state_root);
    let mut journal = load_journal(&path)?;
    let id = journal.push(entry);
    let bytes = agentconfig::encode_journal(&journal).map_err(|_| JournalError::Malformed)?;
    write_file_atomic(&path, &bytes, FILE_MODE)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(FILE_MODE)).map_err(io_error)?;
    Ok(id)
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

/// Write a verified change and journal the `written` outcome.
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
            Outcome::Written,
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

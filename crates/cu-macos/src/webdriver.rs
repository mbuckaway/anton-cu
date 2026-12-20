// SPDX-License-Identifier: LicenseRef-Proprietary

//! The Safari automation plist write and restart state (RT115, RD-16).
//!
//! `write_and_restart_state` probes `~/Library/WebDriver` with the
//! `open(O_RDONLY|O_DIRECTORY|O_CLOEXEC)` Full Disk Access gate, backs up
//! `com.apple.Safari.plist`, writes `AllowRemoteAutomation = true` atomically,
//! reads the value back, rolls back on a mismatch and journals the outcome.
//! When Safari is running the outcome asks for a restart; Anton-CU never quits
//! Safari itself.

use std::path::{Path, PathBuf};

use cu_core::agentconfig::{JournalEntry, Outcome, sha256_hex};

use crate::agentconfig::detect::{check_trusted_dir, check_trusted_file};
use crate::agentconfig::journal;

/// The plist boolean key that enables Safari remote automation.
pub const WEBDRIVER_PLIST_KEY: &str = "AllowRemoteAutomation";

/// The Safari WebDriver plist file name.
pub const WEBDRIVER_PLIST_NAME: &str = "com.apple.Safari.plist";

/// The typed error code for a missing Full Disk Access grant.
pub const ERROR_WEBDRIVER_PLIST_DENIED: &str = "webdriver_plist_denied";

const PLIST_MODE: u32 = 0o600;
const BACKUP_PREFIX: &str = "com.apple.Safari.plist.";
const BACKUP_SUFFIX: &str = ".bak";

/// The result of the Full Disk Access directory probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessProbe {
    /// The directory opened.
    Opened,
    /// `ENOENT`: the directory does not exist yet.
    Absent,
    /// `EPERM`/`EACCES`: Full Disk Access is missing.
    Denied,
    /// Any other open error.
    Failed,
}

/// The write states of `mcp.safari.enable`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteState {
    /// The plist value was written.
    Written,
    /// The plist value already read true.
    AlreadyEquivalent,
    /// Full Disk Access is denied.
    Denied,
    /// `~/Library/WebDriver` or the plist is absent.
    Absent,
    /// The value was removed or restored from backup.
    Removed,
    /// A read-back mismatch was rolled back.
    RolledBack,
    /// Another refusal.
    Refused,
}

impl WriteState {
    /// Return the wire state string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Written => "written",
            Self::AlreadyEquivalent => "already_equivalent",
            Self::Denied => "denied",
            Self::Absent => "absent",
            Self::Removed => "removed",
            Self::RolledBack => "rolled_back",
            Self::Refused => "refused",
        }
    }
}

/// One `write_and_restart_state` outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteOutcome {
    /// The write state.
    pub state: WriteState,
    /// The journal id, when an entry was recorded.
    pub journal_id: Option<String>,
    /// Whether the panel must show the Restart-Safari dialog.
    pub restart_required: bool,
    /// The typed recovery code, when the outcome carries one.
    pub recovery: Option<String>,
}

/// The WebDriver paths below a home and state root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebdriverPaths {
    /// The `~/Library/WebDriver` directory.
    pub dir: PathBuf,
    /// The `com.apple.Safari.plist` path.
    pub plist: PathBuf,
    /// The Anton-CU state root.
    pub state_root: PathBuf,
}

impl WebdriverPaths {
    /// Build the paths from a home directory and the state root.
    #[must_use]
    pub fn system(home: &Path, state_root: &Path) -> Self {
        let dir = home.join("Library").join("WebDriver");
        let plist = dir.join(WEBDRIVER_PLIST_NAME);
        Self {
            dir,
            plist,
            state_root: state_root.to_path_buf(),
        }
    }
}

/// The Full Disk Access directory probe callback.
type ProbeFn = dyn Fn(&Path) -> AccessProbe + Send + Sync;

/// The read-back callback; unit tests inject a mismatch.
type ReadBackFn = dyn Fn(&Path) -> std::io::Result<Vec<u8>> + Send + Sync;

/// The I/O context for one write request.
pub struct WebdriverContext {
    paths: WebdriverPaths,
    timestamp: u64,
    safari_running: bool,
    uid: u32,
    probe: Box<ProbeFn>,
    read_back: Box<ReadBackFn>,
}

impl WebdriverContext {
    /// Build the production context with the real probe and read-back.
    #[must_use]
    pub fn system(home: &Path, state_root: &Path, timestamp: u64, safari_running: bool) -> Self {
        Self {
            paths: WebdriverPaths::system(home, state_root),
            timestamp,
            safari_running,
            uid: crate::ffi::current_uid(),
            probe: Box::new(system_probe),
            read_back: Box::new(|path| std::fs::read(path)),
        }
    }

    /// Build a test context with injected probe and read-back closures.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn with_io(
        paths: WebdriverPaths,
        timestamp: u64,
        safari_running: bool,
        uid: u32,
        probe: impl Fn(&Path) -> AccessProbe + Send + Sync + 'static,
        read_back: impl Fn(&Path) -> std::io::Result<Vec<u8>> + Send + Sync + 'static,
    ) -> Self {
        Self {
            paths,
            timestamp,
            safari_running,
            uid,
            probe: Box::new(probe),
            read_back: Box::new(read_back),
        }
    }

    /// Return the plist path for test assertions.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn plist_path(&self) -> &Path {
        &self.paths.plist
    }
}

fn system_probe(path: &Path) -> AccessProbe {
    match crate::ffi::probe_directory(path) {
        crate::ffi::DirectoryProbe::Opened => AccessProbe::Opened,
        crate::ffi::DirectoryProbe::Absent => AccessProbe::Absent,
        crate::ffi::DirectoryProbe::Denied => AccessProbe::Denied,
        crate::ffi::DirectoryProbe::Failed => AccessProbe::Failed,
    }
}

/// Return whether Safari is currently running.
#[must_use]
pub fn safari_running() -> bool {
    crate::ffi::safari_running()
}

fn record(
    context: &WebdriverContext,
    outcome: Outcome,
    written_hash: &str,
    recovery: Option<&str>,
) -> Option<String> {
    let entry = JournalEntry {
        agent: "safari_automation".to_owned(),
        scope: "webdriver".to_owned(),
        path: context.paths.plist.display().to_string(),
        written_hash: written_hash.to_owned(),
        outcome: outcome.as_str().to_owned(),
        timestamp: context.timestamp,
        recovery: recovery.map(str::to_owned),
    };
    journal::append_journal(&context.paths.state_root, entry).ok()
}

fn refused(context: &WebdriverContext) -> WriteOutcome {
    let journal_id = record(context, Outcome::Refused, "", None);
    WriteOutcome {
        state: WriteState::Refused,
        journal_id,
        restart_required: false,
        recovery: None,
    }
}

fn denied(context: &WebdriverContext) -> WriteOutcome {
    let journal_id = record(
        context,
        Outcome::Denied,
        "",
        Some(ERROR_WEBDRIVER_PLIST_DENIED),
    );
    WriteOutcome {
        state: WriteState::Denied,
        journal_id,
        restart_required: false,
        recovery: Some(ERROR_WEBDRIVER_PLIST_DENIED.to_owned()),
    }
}

fn absent(context: &WebdriverContext) -> WriteOutcome {
    let journal_id = record(context, Outcome::SkippedAbsent, "", None);
    WriteOutcome {
        state: WriteState::Absent,
        journal_id,
        restart_required: false,
        recovery: None,
    }
}

/// Write or remove the Safari automation plist value and report the restart state.
pub fn write_and_restart_state(context: &WebdriverContext, enable: bool) -> WriteOutcome {
    if check_trusted_dir(&context.paths.dir, context.uid).is_err()
        || check_trusted_file(&context.paths.plist, context.uid).is_err()
    {
        return refused(context);
    }
    match (context.probe)(&context.paths.dir) {
        AccessProbe::Denied => return denied(context),
        AccessProbe::Absent => return absent(context),
        AccessProbe::Failed => return refused(context),
        AccessProbe::Opened => {}
    }
    if enable {
        enable_plist(context)
    } else {
        disable_plist(context)
    }
}

fn enable_plist(context: &WebdriverContext) -> WriteOutcome {
    let existing = match std::fs::read(&context.paths.plist) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return refused(context),
    };
    if let Some(bytes) = &existing {
        if crate::ffi::plist_bool(bytes, WEBDRIVER_PLIST_KEY) == Some(true) {
            let journal_id = record(
                context,
                Outcome::AlreadyEquivalent,
                &sha256_hex(bytes),
                None,
            );
            return WriteOutcome {
                state: WriteState::AlreadyEquivalent,
                journal_id,
                restart_required: false,
                recovery: None,
            };
        }
    }
    let Some(new_bytes) =
        crate::ffi::plist_set_bool(existing.as_deref(), WEBDRIVER_PLIST_KEY, true)
    else {
        return refused(context);
    };
    match journal::write_verified_atomic(
        &context.paths.plist,
        &new_bytes,
        PLIST_MODE,
        &context.paths.state_root,
        context.timestamp,
        context.read_back.as_ref(),
    ) {
        Ok(_) => {
            let journal_id = record(context, Outcome::Written, &sha256_hex(&new_bytes), None);
            WriteOutcome {
                state: WriteState::Written,
                journal_id,
                restart_required: context.safari_running,
                recovery: None,
            }
        }
        Err(journal::JournalError::VerifyMismatch) => {
            let journal_id = record(context, Outcome::RolledBack, "", None);
            WriteOutcome {
                state: WriteState::RolledBack,
                journal_id,
                restart_required: false,
                recovery: None,
            }
        }
        Err(_) => refused(context),
    }
}

fn disable_plist(context: &WebdriverContext) -> WriteOutcome {
    let existing = match std::fs::read(&context.paths.plist) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return absent(context),
        Err(_) => return refused(context),
    };
    if !plist_matches_ours(context, &existing) {
        return refused(context);
    }
    let backup_dir = journal::backup_dir(&context.paths.state_root);
    let target = match newest_backup(&backup_dir) {
        Some(backup) => match std::fs::read(&backup) {
            Ok(bytes) => bytes,
            Err(_) => return refused(context),
        },
        None => match crate::ffi::plist_remove_key(&existing, WEBDRIVER_PLIST_KEY) {
            Some(bytes) => bytes,
            None => return refused(context),
        },
    };
    match journal::write_verified_atomic(
        &context.paths.plist,
        &target,
        PLIST_MODE,
        &context.paths.state_root,
        context.timestamp,
        context.read_back.as_ref(),
    ) {
        Ok(_) => {
            let journal_id = record(context, Outcome::Removed, &sha256_hex(&target), None);
            WriteOutcome {
                state: WriteState::Removed,
                journal_id,
                restart_required: context.safari_running,
                recovery: None,
            }
        }
        Err(journal::JournalError::VerifyMismatch) => {
            let journal_id = record(context, Outcome::RolledBack, "", None);
            WriteOutcome {
                state: WriteState::RolledBack,
                journal_id,
                restart_required: false,
                recovery: None,
            }
        }
        Err(_) => refused(context),
    }
}

fn newest_backup(directory: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(directory).ok()?;
    let mut best: Option<((u64, u64), PathBuf)> = None;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(stamp) = backup_stamp(&name) else {
            continue;
        };
        let replace = match &best {
            Some((current, _)) => stamp > *current,
            None => true,
        };
        if replace {
            best = Some((stamp, entry.path()));
        }
    }
    best.map(|(_, path)| path)
}

fn backup_stamp(name: &str) -> Option<(u64, u64)> {
    let rest = name.strip_prefix(BACKUP_PREFIX)?;
    let digits = rest.strip_suffix(BACKUP_SUFFIX)?;
    let mut parts = digits.split('.');
    let timestamp = parts.next()?.parse::<u64>().ok()?;
    let sequence = match parts.next() {
        Some(value) => value.parse::<u64>().ok()?,
        None => 0,
    };
    if parts.next().is_some() {
        return None;
    }
    Some((timestamp, sequence))
}

fn plist_matches_ours(context: &WebdriverContext, existing: &[u8]) -> bool {
    if crate::ffi::plist_bool(existing, WEBDRIVER_PLIST_KEY) != Some(true) {
        return false;
    }
    match journal::last_written_hash(&context.paths.state_root, &context.paths.plist) {
        Ok(Some(hash)) => hash == sha256_hex(existing),
        Ok(None) => true,
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests;

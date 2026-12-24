// SPDX-License-Identifier: LicenseRef-Proprietary

//! A deterministic update platform double for tests (DESIGN.md §3.5).
//!
//! Compiled under `cfg(test)` and the `test-platform` feature only. It records
//! the apply event order and can inject one forced failure.

use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier, Mutex, MutexGuard};
use std::time::UNIX_EPOCH;

use serde_json::json;

use super::UpdateError;
use super::apply::UpdatePlatform;
use super::fence::LeasePlatform;
use super::state::FileIdentity;

/// One recorded apply event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateEvent {
    /// The launch agent was stopped.
    Stop,
    /// The current bundle was backed up.
    Backup,
    /// The recovery journal was present before the swap.
    Journal,
    /// The staged bundle was swapped into place.
    Swap,
    /// The launch agent was restarted.
    Restart,
    /// The health check ran.
    Healthy,
    /// The backup was restored after a failure.
    Restore,
    /// The backup and journal were cleaned up.
    Cleanup,
}

#[derive(Debug)]
struct FakeState {
    events: Vec<UpdateEvent>,
    current_app: PathBuf,
    journal_path: Option<PathBuf>,
    failure: Option<UpdateEvent>,
    fail_extract: bool,
}

/// A stateful update platform fake with an event log and failure injection.
#[derive(Debug, Clone)]
pub struct FakeUpdatePlatform {
    state: Arc<Mutex<FakeState>>,
}

impl FakeUpdatePlatform {
    /// Build a fake whose installed bundle is `current_app`.
    #[must_use]
    pub fn new(current_app: impl Into<PathBuf>) -> Self {
        Self {
            state: Arc::new(Mutex::new(FakeState {
                events: Vec::new(),
                current_app: current_app.into(),
                journal_path: None,
                failure: None,
                fail_extract: false,
            })),
        }
    }

    /// Configure the recovery journal path that `swap_bundle` checks.
    #[must_use]
    pub fn with_journal_path(self, journal_path: impl Into<PathBuf>) -> Self {
        self.lock().journal_path = Some(journal_path.into());
        self
    }

    /// Configure one event at which the platform returns a typed failure.
    #[must_use]
    pub fn with_failure(self, event: UpdateEvent) -> Self {
        self.lock().failure = Some(event);
        self
    }

    /// Make `extract_app_from_dmg` return a typed staging failure.
    #[must_use]
    pub fn with_extract_failure(self) -> Self {
        self.lock().fail_extract = true;
        self
    }

    /// Return the recorded event order.
    #[must_use]
    pub fn events(&self) -> Vec<UpdateEvent> {
        self.lock().events.clone()
    }

    /// Clear the recorded event log.
    pub fn clear_events(&self) {
        self.lock().events.clear();
    }

    fn lock(&self) -> MutexGuard<'_, FakeState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn record(&self, event: UpdateEvent) -> Result<(), UpdateError> {
        let mut state = self.lock();
        state.events.push(event);
        if state.failure == Some(event) {
            return Err(UpdateError::ApplyFailed);
        }
        Ok(())
    }
}

impl UpdatePlatform for FakeUpdatePlatform {
    fn current_app_bundle(&self) -> Result<PathBuf, UpdateError> {
        Ok(self.lock().current_app.clone())
    }

    fn extract_app_from_dmg(
        &self,
        dmg_path: &Path,
        staging_dir: &Path,
        _expected_version: &str,
    ) -> Result<PathBuf, UpdateError> {
        if self.lock().fail_extract || !dmg_path.is_file() {
            return Err(UpdateError::StagingFailed);
        }
        let app = staging_dir.join("AntonCU.app");
        fs::create_dir_all(app.join("Contents")).map_err(|_| UpdateError::StagingFailed)?;
        fs::write(app.join("Contents/Info.plist"), b"fixture")
            .map_err(|_| UpdateError::StagingFailed)?;
        Ok(app)
    }

    fn file_identity(&self, path: &Path) -> Result<FileIdentity, UpdateError> {
        let metadata = fs::metadata(path).map_err(|_| UpdateError::StagingFailed)?;
        let birth_seconds = metadata
            .created()
            .ok()
            .and_then(|created| created.duration_since(UNIX_EPOCH).ok())
            .map_or(serde_json::Value::Null, |duration| {
                json!(duration.as_secs_f64())
            });
        Ok(FileIdentity {
            device: json!(metadata.dev()),
            inode: json!(metadata.ino()),
            birth_seconds,
            open_runtime_directory: path.to_string_lossy().into_owned(),
        })
    }

    fn stop_agent(&self) -> Result<(), UpdateError> {
        self.record(UpdateEvent::Stop)
    }

    fn backup_bundle(&self, current: &Path, backup: &Path) -> Result<(), UpdateError> {
        self.record(UpdateEvent::Backup)?;
        remove_path(backup)?;
        copy_dir(current, backup)
    }

    fn swap_bundle(&self, staged: &Path, destination: &Path) -> Result<(), UpdateError> {
        let journal_path = self.lock().journal_path.clone();
        if let Some(journal_path) = journal_path {
            if !journal_path.is_file() {
                return Err(UpdateError::ApplyFailed);
            }
            self.lock().events.push(UpdateEvent::Journal);
        }
        self.record(UpdateEvent::Swap)?;
        remove_path(destination)?;
        copy_dir(staged, destination)
    }

    fn restore_backup(&self, backup: &Path, destination: &Path) -> Result<(), UpdateError> {
        self.record(UpdateEvent::Restore)?;
        remove_path(destination)?;
        copy_dir(backup, destination)
    }

    fn start_agent(&self) -> Result<(), UpdateError> {
        self.record(UpdateEvent::Restart)
    }

    fn verify_healthy(&self, _expected_version: &str) -> Result<(), UpdateError> {
        self.record(UpdateEvent::Healthy)
    }

    fn cleanup(&self, backup: &Path, journal_path: &Path) -> Result<(), UpdateError> {
        self.record(UpdateEvent::Cleanup)?;
        remove_path(backup)?;
        if journal_path.is_file() {
            fs::remove_file(journal_path).map_err(|_| UpdateError::ApplyFailed)?;
        }
        Ok(())
    }
}

/// A test barrier that releases after an exact number of lock calls.
#[derive(Debug)]
struct LockBarrier {
    barrier: Arc<Barrier>,
    remaining: Mutex<usize>,
}

impl LockBarrier {
    fn wait(&self) {
        let mut remaining = self
            .remaining
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *remaining > 0 {
            *remaining -= 1;
            drop(remaining);
            let _ = self.barrier.wait();
        }
    }
}

/// A deterministic lease platform double with an explicit live pid set.
#[derive(Debug, Clone)]
pub struct FakeLeasePlatform {
    current_pid: u32,
    current_uid: u32,
    alive: Vec<u32>,
    lock_busy: bool,
    lock_error: bool,
    process_started_at: Option<f64>,
    lock_barrier: Option<Arc<LockBarrier>>,
}

impl FakeLeasePlatform {
    /// Build a double with `current_pid` and `current_uid` and no live pids.
    #[must_use]
    pub fn new(current_pid: u32, current_uid: u32) -> Self {
        Self {
            current_pid,
            current_uid,
            alive: Vec::new(),
            lock_busy: false,
            lock_error: false,
            process_started_at: None,
            lock_barrier: None,
        }
    }

    /// Mark `pid` as alive for `process_alive`.
    #[must_use]
    pub fn with_alive(mut self, pid: u32) -> Self {
        self.alive.push(pid);
        self
    }

    /// Make `try_lock_exclusive` report that another open file holds the lock.
    #[must_use]
    pub fn with_lock_busy(mut self) -> Self {
        self.lock_busy = true;
        self
    }

    /// Make `try_lock_exclusive` return an I/O error.
    #[must_use]
    pub fn with_lock_error(mut self) -> Self {
        self.lock_error = true;
        self
    }

    /// Make `process_started_at` return `seconds`.
    #[must_use]
    pub fn with_process_started_at(mut self, seconds: f64) -> Self {
        self.process_started_at = Some(seconds);
        self
    }

    /// Make the first `parties` calls to `try_lock_exclusive` wait on `barrier`.
    #[must_use]
    pub fn with_lock_barrier(mut self, barrier: Arc<Barrier>, parties: usize) -> Self {
        self.lock_barrier = Some(Arc::new(LockBarrier {
            barrier,
            remaining: Mutex::new(parties),
        }));
        self
    }
}

impl LeasePlatform for FakeLeasePlatform {
    fn process_alive(&self, pid: u32, _started_at: f64) -> bool {
        self.alive.contains(&pid)
    }

    fn process_started_at(&self, _pid: u32) -> Option<f64> {
        self.process_started_at
    }

    fn current_pid(&self) -> u32 {
        self.current_pid
    }

    fn current_uid(&self) -> u32 {
        self.current_uid
    }

    fn try_lock_exclusive(&self, _file: &fs::File) -> io::Result<bool> {
        if let Some(barrier) = &self.lock_barrier {
            barrier.wait();
        }
        if self.lock_error {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        Ok(!self.lock_busy)
    }
}

fn remove_path(path: &Path) -> Result<(), UpdateError> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_dir() => {
            fs::remove_dir_all(path).map_err(|_| UpdateError::ApplyFailed)
        }
        Ok(_) => fs::remove_file(path).map_err(|_| UpdateError::ApplyFailed),
        Err(_) => Ok(()),
    }
}

fn copy_dir(source: &Path, destination: &Path) -> Result<(), UpdateError> {
    fs::create_dir_all(destination).map_err(|_| UpdateError::ApplyFailed)?;
    for entry in fs::read_dir(source).map_err(|_| UpdateError::ApplyFailed)? {
        let entry = entry.map_err(|_| UpdateError::ApplyFailed)?;
        let source_path = entry.path();
        let target_path = destination.join(entry.file_name());
        if entry
            .file_type()
            .map_err(|_| UpdateError::ApplyFailed)?
            .is_dir()
        {
            copy_dir(&source_path, &target_path)?;
        } else {
            fs::copy(&source_path, &target_path).map_err(|_| UpdateError::ApplyFailed)?;
        }
    }
    Ok(())
}

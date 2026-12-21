// SPDX-License-Identifier: LicenseRef-Proprietary

//! The recording coordinator: service-side consent, one live session and
//! the per-session lock (RE8 RT75).
//!
//! Clones share one thread-safe coordinator, so a session started on one
//! connection is visible to `recording.status` on every other connection.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use cu_core::clock::Clock;
use cu_core::error::RecordingError;
use cu_core::record::ConsentDecision;
use cu_core::record::session::{
    SESSION_LOCK_FILE, SESSION_META_FILE, SessionLock, SessionMeta, create_session_directory,
    session_directory,
};

/// Convert a clock reading to milliseconds, saturating at `u64::MAX`.
fn clock_ms(clock: &dyn Clock) -> u64 {
    u64::try_from(clock.now().as_millis()).unwrap_or(u64::MAX)
}

/// The recording state reported by `recording.status` and `status.get`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordingState {
    /// No live recording session exists.
    Idle,
    /// One live recording session exists.
    Recording,
}

impl RecordingState {
    /// Return the wire state string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Recording => "recording",
        }
    }
}

/// One `recording.start` reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartReply {
    /// The minted live session id.
    pub session_id: String,
    /// The session start time in milliseconds.
    pub started_at_ms: u64,
}

/// One `recording.status` reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusReply {
    /// The live-or-idle state.
    pub state: RecordingState,
    /// The live session id, when recording.
    pub session_id: Option<String>,
    /// The live session start time, when recording.
    pub started_at_ms: Option<u64>,
    /// The end reason of the last finalised session, when present.
    pub end_reason: Option<String>,
}

/// One `recording.stop` reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StopReply {
    /// The finalised session id.
    pub session_id: String,
    /// The session start time in milliseconds.
    pub started_at_ms: u64,
    /// The session end time in milliseconds.
    pub ended_at_ms: u64,
}

/// One `recording.discard` reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscardReply {
    /// The discarded session id.
    pub session_id: String,
}

struct LiveSession {
    session_id: String,
    started_at_ms: u64,
    _lock: SessionLock,
}

#[derive(Default)]
struct CoordinatorState {
    live: Option<LiveSession>,
}

/// The thread-safe recording coordinator shared by every connection.
#[derive(Clone)]
pub struct RecordingCoordinator {
    inner: Arc<Mutex<CoordinatorState>>,
    root: PathBuf,
    clock: Arc<dyn Clock + Send + Sync>,
}

impl fmt::Debug for RecordingCoordinator {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RecordingCoordinator")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

fn populate_session(
    directory: &Path,
    session_id: &str,
    task_only: bool,
    clock: &dyn Clock,
) -> Result<(SessionLock, u64), RecordingError> {
    let Some(lock) = SessionLock::try_acquire(&directory.join(SESSION_LOCK_FILE))? else {
        return Err(RecordingError::SessionBusy);
    };
    let started_at_ms = clock_ms(clock);
    let meta = SessionMeta {
        id: session_id.to_owned(),
        started_at_ms,
        suppressed_event_count: 0,
        suppressed_event_counts: BTreeMap::new(),
        task_only,
    };
    meta.write_to(&directory.join(SESSION_META_FILE))?;
    Ok((lock, started_at_ms))
}

fn create_live_session(
    root: &Path,
    session_id: &str,
    task_only: bool,
    clock: &dyn Clock,
) -> Result<LiveSession, RecordingError> {
    let directory = create_session_directory(root, session_id)?;
    match populate_session(&directory, session_id, task_only, clock) {
        Ok((lock, started_at_ms)) => Ok(LiveSession {
            session_id: session_id.to_owned(),
            started_at_ms,
            _lock: lock,
        }),
        Err(error) => {
            let _ = fs::remove_dir_all(&directory);
            Err(error)
        }
    }
}

impl RecordingCoordinator {
    /// Create a coordinator with an explicit recordings root and clock.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>, clock: Arc<dyn Clock + Send + Sync>) -> Self {
        Self {
            inner: Arc::new(Mutex::new(CoordinatorState::default())),
            root: root.into(),
            clock,
        }
    }

    fn lock(&self) -> MutexGuard<'_, CoordinatorState> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Start one live recording session after the consent gate.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::ConsentRequired`] when consent is refused,
    /// [`RecordingError::SessionBusy`] when a session is live, and
    /// [`RecordingError::WriteFailure`] when the session files cannot be
    /// created.
    pub fn start(
        &self,
        consent: ConsentDecision,
        task_only: bool,
    ) -> Result<StartReply, RecordingError> {
        if !consent.is_granted() {
            return Err(RecordingError::ConsentRequired);
        }
        let mut state = self.lock();
        if state.live.is_some() {
            return Err(RecordingError::SessionBusy);
        }
        let session_id = cu_core::uds::new_uuid();
        let live = create_live_session(&self.root, &session_id, task_only, self.clock.as_ref())?;
        let reply = StartReply {
            session_id: live.session_id.clone(),
            started_at_ms: live.started_at_ms,
        };
        state.live = Some(live);
        Ok(reply)
    }

    /// Stop the live session and release its lock.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::Traversal`] for a path-escaping id and
    /// [`RecordingError::InvalidSession`] when `session_id` is not the live
    /// session.
    pub fn stop(&self, session_id: &str) -> Result<StopReply, RecordingError> {
        session_directory(&self.root, session_id)?;
        let mut state = self.lock();
        match state.live.take() {
            Some(live) if live.session_id == session_id => {
                let reply = StopReply {
                    session_id: live.session_id.clone(),
                    started_at_ms: live.started_at_ms,
                    ended_at_ms: clock_ms(self.clock.as_ref()),
                };
                drop(live);
                Ok(reply)
            }
            Some(live) => {
                state.live = Some(live);
                Err(RecordingError::InvalidSession)
            }
            None => Err(RecordingError::InvalidSession),
        }
    }

    /// Discard the live session and remove its directory.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::Traversal`] for a path-escaping id,
    /// [`RecordingError::InvalidSession`] when `session_id` is not the live
    /// session, and [`RecordingError::WriteFailure`] when the directory
    /// cannot be removed.
    pub fn discard(&self, session_id: &str) -> Result<DiscardReply, RecordingError> {
        let directory = session_directory(&self.root, session_id)?;
        let mut state = self.lock();
        match state.live.take() {
            Some(live) if live.session_id == session_id => drop(live),
            Some(live) => {
                state.live = Some(live);
                return Err(RecordingError::InvalidSession);
            }
            None => return Err(RecordingError::InvalidSession),
        }
        drop(state);
        match fs::remove_dir_all(&directory) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(RecordingError::WriteFailure),
        }
        Ok(DiscardReply {
            session_id: session_id.to_owned(),
        })
    }

    /// Return the live-or-idle recording state.
    #[must_use]
    pub fn status(&self) -> StatusReply {
        let state = self.lock();
        match state.live.as_ref() {
            Some(live) => StatusReply {
                state: RecordingState::Recording,
                session_id: Some(live.session_id.clone()),
                started_at_ms: Some(live.started_at_ms),
                end_reason: None,
            },
            None => StatusReply {
                state: RecordingState::Idle,
                session_id: None,
                started_at_ms: None,
                end_reason: None,
            },
        }
    }
}

#[cfg(test)]
mod tests;

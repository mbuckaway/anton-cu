// SPDX-License-Identifier: LicenseRef-Proprietary

//! The recording coordinator: service-side consent, one live session, the
//! per-session lock, the session lifecycle and the time limit (RE8 RT75, RT82,
//! RT83).
//!
//! Clones share one thread-safe coordinator, so a session started on one
//! connection is visible to `recording.status` on every other connection.
//! [`RecordingCoordinator::stop`], limit expiry and shutdown all finalise
//! `session.json` through the one `cu-core` finalise function, and
//! [`RecordingHook`] recovers interrupted sessions on startup and finalises a
//! live session once on shutdown. The time limit reads `recording_limit_s`
//! from `settings.json` at start and uses the injected monotonic clock.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use cu_core::access::{SETTINGS_FILE, SETTINGS_VERSION, SettingsFile, read_json_or_default};
use cu_core::clock::Clock;
use cu_core::error::RecordingError;
use cu_core::record::ConsentDecision;
use cu_core::record::limit::{DEFAULT_RECORDING_LIMIT, RecordingTimeLimit};
use cu_core::record::session::{
    CONSENT_SOURCE_ADMIN, END_REASON_INTERRUPTED, END_REASON_STOPPED, ProcessShutdown,
    SESSION_LOCK_FILE, SESSION_META_FILE, SessionLock, SessionMeta, create_session_directory,
    discard_session, finalise_session, recover_interrupted_sessions as recover_sessions,
    session_directory,
};

use crate::lifecycle::LifecycleHook;

/// Convert a monotonic duration to milliseconds, saturating at `u64::MAX`.
fn duration_ms(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// Convert a clock reading to milliseconds, saturating at `u64::MAX`.
fn clock_ms(clock: &dyn Clock) -> u64 {
    duration_ms(clock.now())
}

/// Return the `settings.json` path beside the recordings root.
fn state_settings_path(root: &Path) -> Option<PathBuf> {
    root.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.join(SETTINGS_FILE))
}

/// Read the recording limit from `settings.json`, defaulting to 1800 s.
fn recording_limit(settings_path: Option<&Path>) -> Duration {
    let Some(path) = settings_path else {
        return DEFAULT_RECORDING_LIMIT;
    };
    match read_json_or_default::<SettingsFile>(path, SETTINGS_VERSION) {
        Ok(settings) => settings.recording_limit(),
        Err(_) => DEFAULT_RECORDING_LIMIT,
    }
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
    started_at: Duration,
    started_at_ms: u64,
    limit: RecordingTimeLimit,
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
    settings_path: Option<PathBuf>,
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
) -> Result<(SessionLock, Duration), RecordingError> {
    let Some(lock) = SessionLock::try_acquire(&directory.join(SESSION_LOCK_FILE))? else {
        return Err(RecordingError::SessionBusy);
    };
    let started_at = clock.now();
    let started_at_ms = duration_ms(started_at);
    let meta = SessionMeta::started(session_id, started_at_ms, task_only, CONSENT_SOURCE_ADMIN);
    meta.write_to(&directory.join(SESSION_META_FILE))?;
    Ok((lock, started_at))
}

fn create_live_session(
    root: &Path,
    session_id: &str,
    task_only: bool,
    clock: &dyn Clock,
    limit: RecordingTimeLimit,
) -> Result<LiveSession, RecordingError> {
    let directory = create_session_directory(root, session_id)?;
    match populate_session(&directory, session_id, task_only, clock) {
        Ok((lock, started_at)) => Ok(LiveSession {
            session_id: session_id.to_owned(),
            started_at,
            started_at_ms: duration_ms(started_at),
            limit,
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
        let root = root.into();
        let settings_path = state_settings_path(&root);
        Self {
            inner: Arc::new(Mutex::new(CoordinatorState::default())),
            root,
            settings_path,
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
        let limit = RecordingTimeLimit::new(recording_limit(self.settings_path.as_deref()));
        let live = create_live_session(
            &self.root,
            &session_id,
            task_only,
            self.clock.as_ref(),
            limit,
        )?;
        let reply = StartReply {
            session_id: live.session_id.clone(),
            started_at_ms: live.started_at_ms,
        };
        state.live = Some(live);
        Ok(reply)
    }

    /// Stop the live session, finalise `session.json` and release its lock.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::Traversal`] for a path-escaping id,
    /// [`RecordingError::InvalidSession`] when `session_id` is not the live
    /// session, and [`RecordingError::WriteFailure`] when the session record
    /// cannot be finalised.
    pub fn stop(&self, session_id: &str) -> Result<StopReply, RecordingError> {
        session_directory(&self.root, session_id)?;
        let mut state = self.lock();
        let Some(live) = state.live.take() else {
            return Err(RecordingError::InvalidSession);
        };
        if live.session_id != session_id {
            state.live = Some(live);
            return Err(RecordingError::InvalidSession);
        }
        let ended_at_ms = clock_ms(self.clock.as_ref());
        let session_id = live.session_id.clone();
        let started_at_ms = live.started_at_ms;
        if let Err(error) =
            finalise_session(&self.root, &session_id, ended_at_ms, END_REASON_STOPPED)
        {
            state.live = Some(live);
            return Err(error);
        }
        drop(live);
        Ok(StopReply {
            session_id,
            started_at_ms,
            ended_at_ms,
        })
    }

    /// Discard the live session after confirmation and remove its directory.
    ///
    /// The removal is idempotent for an already-removed directory.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::Traversal`] for a path-escaping id,
    /// [`RecordingError::InvalidSession`] when `confirm` is false or
    /// `session_id` is not the live session, and
    /// [`RecordingError::WriteFailure`] when the directory cannot be removed.
    pub fn discard(&self, session_id: &str, confirm: bool) -> Result<DiscardReply, RecordingError> {
        if !confirm {
            return Err(RecordingError::InvalidSession);
        }
        session_directory(&self.root, session_id)?;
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
        discard_session(&self.root, session_id)?;
        Ok(DiscardReply {
            session_id: session_id.to_owned(),
        })
    }

    /// Mark unfinished sessions in the `task_only` scope as interrupted.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::WriteFailure`] when the recordings root cannot
    /// be read or a session record cannot be read or written.
    pub fn recover_interrupted_sessions(
        &self,
        task_only: bool,
    ) -> Result<Vec<SessionMeta>, RecordingError> {
        recover_sessions(task_only, &self.root)
    }

    /// Finalise the live session as interrupted and release its lock.
    ///
    /// Return `Ok(None)` when no session is live.
    fn finalise_live_as_interrupted(&self) -> Result<Option<StopReply>, RecordingError> {
        let mut state = self.lock();
        let Some(live) = state.live.take() else {
            return Ok(None);
        };
        let ended_at_ms = clock_ms(self.clock.as_ref());
        let session_id = live.session_id.clone();
        let started_at_ms = live.started_at_ms;
        let result = finalise_session(&self.root, &session_id, ended_at_ms, END_REASON_INTERRUPTED);
        drop(live);
        result?;
        Ok(Some(StopReply {
            session_id,
            started_at_ms,
            ended_at_ms,
        }))
    }

    /// Poll the live session limit and finalise it once when it expires.
    fn expire_live_if_due(&self, state: &mut CoordinatorState) -> Option<String> {
        let mut live = state.live.take()?;
        let now = self.clock.now();
        let started_at = live.started_at;
        let Some(reason) = live.limit.check(started_at, now) else {
            state.live = Some(live);
            return None;
        };
        let ended_at_ms = duration_ms(now);
        let session_id = live.session_id.clone();
        let result = finalise_session(&self.root, &session_id, ended_at_ms, reason.as_str());
        drop(live);
        result.ok().map(|_| reason.as_str().to_owned())
    }

    /// Return the live-or-idle recording state.
    ///
    /// This polls the live session time limit and finalises the session once
    /// when the limit expires.
    #[must_use]
    pub fn status(&self) -> StatusReply {
        let mut state = self.lock();
        let expired_end_reason = self.expire_live_if_due(&mut state);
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
                end_reason: expired_end_reason,
            },
        }
    }
}

/// The lifecycle hook that recovers interrupted sessions and finalises a live
/// session once on shutdown.
pub struct RecordingHook {
    coordinator: RecordingCoordinator,
    shutdown: ProcessShutdown,
}

impl RecordingHook {
    /// Build the hook over the shared recording `coordinator`.
    #[must_use]
    pub fn new(coordinator: RecordingCoordinator) -> Self {
        Self {
            coordinator,
            shutdown: ProcessShutdown::new(),
        }
    }
}

impl LifecycleHook for RecordingHook {
    fn on_startup(&mut self) {
        // The lifecycle seam has no result channel; an unreadable record stays
        // for the next startup to recover.
        let _ = self.coordinator.recover_interrupted_sessions(false);
        let _ = self.coordinator.recover_interrupted_sessions(true);
    }

    fn on_shutdown(&mut self) {
        let Self {
            coordinator,
            shutdown,
        } = self;
        let _ = shutdown.finish(|| {
            let _ = coordinator.finalise_live_as_interrupted();
        });
    }

    fn recording_coordinator(&self) -> Option<RecordingCoordinator> {
        Some(self.coordinator.clone())
    }
}

#[cfg(test)]
mod tests;

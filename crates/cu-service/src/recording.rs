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
//! through the declared settings accessor (`cu_core::access::read_settings`)
//! at start and uses the injected monotonic clock.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use cu_core::access::{SETTINGS_FILE, read_settings};
use cu_core::clock::Clock;
use cu_core::error::RecordingError;
use cu_core::platform::Capture;
use cu_core::record::attribution::RecordedActionClient;
use cu_core::record::event::{EventKind, EventProjector, RecordedEvent};
use cu_core::record::filter::RecordFilter;
use cu_core::record::journal::{ActionJournal, ActionOutcome, DropReason, JournalCaps, Ticket};
use cu_core::record::limit::{DEFAULT_RECORDING_LIMIT, RecordingTimeLimit};
use cu_core::record::normalise::{
    EventNormalizer, KeyboardReducer, KeyboardReducerOptions, KeyboardReducerOutput,
    NormalizerDecision, NormalizerOptions,
};
use cu_core::record::redact::Redactor;
use cu_core::record::secure_input::SecureInputProbe;
use cu_core::record::session::{
    CONSENT_SOURCE_ADMIN, END_REASON_INTERRUPTED, END_REASON_STOPPED, EVENTS_FILE, ProcessShutdown,
    SESSION_LOCK_FILE, SESSION_META_FILE, SessionLock, SessionMeta, SuppressionCounts,
    create_session_directory, discard_session, finalise_session_with_suppression,
    recover_interrupted_sessions as recover_sessions, session_directory,
};
use cu_core::record::source::{EventSink, RecordingSource};
use cu_core::record::store::JSONLStore;
use cu_core::record::{ConsentDecision, RECORDINGS_DIR};
use cu_core::screenshot::{CaptureMode, ScreenshotRequest};
use cu_core::update::fence::{LeaseError, RecordingActivityLease};

use crate::admin::{PreviewStore, decodable_jpeg};
use crate::lifecycle::LifecycleHook;
use crate::update::MacLeasePlatform;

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

/// Derive the lease state directory from the recordings root.
///
/// Use the parent directory when the root's file name is `recordings`; else
/// use the recordings root itself.
fn lease_state_dir(root: &Path) -> PathBuf {
    if root.file_name().is_some_and(|name| name == RECORDINGS_DIR) {
        root.parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map_or_else(|| root.to_path_buf(), Path::to_path_buf)
    } else {
        root.to_path_buf()
    }
}

/// Map a lease acquisition failure to the closest typed recording failure.
fn recording_lease_error(error: LeaseError) -> RecordingError {
    match error {
        LeaseError::RecordingActive
        | LeaseError::MaintenanceActive
        | LeaseError::BlockedByRecording
        | LeaseError::BlockedByOperation => RecordingError::SessionBusy,
        LeaseError::InvalidDescriptor | LeaseError::Io => RecordingError::WriteFailure,
    }
}

/// Read the recording limit through the declared settings accessor, defaulting
/// to 1800 s.
fn recording_limit(settings_path: Option<&Path>) -> Duration {
    let Some(path) = settings_path else {
        return DEFAULT_RECORDING_LIMIT;
    };
    match read_settings(path) {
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

/// The pipeline thread name.
const PIPELINE_THREAD_NAME: &str = "anton-cu-record-pipeline";

/// The limit-timer thread name.
const LIMIT_TIMER_THREAD_NAME: &str = "anton-cu-record-limit";

/// A cancellation token returned when a session limit timer is armed.
///
/// Dropping the token cancels the pending wakeup.
pub type LimitTimerGuard = Box<dyn std::any::Any + Send>;

/// Schedule the session limit expiry after `duration`.
///
/// The returned guard cancels the wakeup when dropped.
pub type LimitTimer =
    Arc<dyn Fn(Duration, Box<dyn FnOnce() + Send>) -> LimitTimerGuard + Send + Sync>;

/// Return the process id of the current process for own-pid suppression.
fn current_process_pid() -> i32 {
    i32::try_from(std::process::id()).unwrap_or(i32::MAX)
}

/// The default wakeup scheduler, driven by the injected session limit duration.
fn default_limit_timer() -> LimitTimer {
    Arc::new(|duration, expire| system_limit_timer(duration, expire))
}

/// Arm the system limit timer over a cancellable channel.
fn system_limit_timer(duration: Duration, expire: Box<dyn FnOnce() + Send>) -> LimitTimerGuard {
    let (sender, receiver) = mpsc::channel::<()>();
    let _ = thread::Builder::new()
        .name(LIMIT_TIMER_THREAD_NAME.to_owned())
        .spawn(move || wait_for_limit_timer(receiver, duration, expire));
    Box::new(sender)
}

/// Wait for the limit timeout and run the expiry callback.
fn wait_for_limit_timer(receiver: Receiver<()>, duration: Duration, expire: impl FnOnce()) {
    if matches!(
        receiver.recv_timeout(duration),
        Err(mpsc::RecvTimeoutError::Timeout)
    ) {
        expire();
    }
}

/// The preview frame capture interval while a session is live.
const PREVIEW_INTERVAL: Duration = Duration::from_secs(1);

/// The largest preview JPEG frame the producer stores, in bytes.
///
/// `preview.get` embeds the frame as base64 in one JSON envelope under the
/// 8 MiB `cu_core::uds::frame::MAX_BODY` cap (8_388_608 bytes). The envelope
/// adds 88 bytes around the base64 string
/// (`{"id":0,"ok":true,"value":{"ok":true,"state":"live","frame_base64":""},"attachments":[]}`)
/// plus the echoed request id, so 1_024 bytes are reserved for the envelope
/// and the id: `(8_388_608 - 1_024) / 4 * 3 = 6_290_688` bytes. Base64
/// expands 3 frame bytes to 4 characters, so at this cap the base64 string
/// is 8_387_584 bytes and the envelope with a 36-byte id is 8_387_708 bytes,
/// which fits; the next frame byte raises the base64 length by 4 bytes past
/// the reserved envelope budget. An over-cap frame is dropped and the prior
/// frame stays.
pub const PREVIEW_MAX_FRAME_BYTES: usize = 6_290_688;

/// Schedule one preview frame capture after `duration`.
///
/// The returned guard cancels the pending capture when dropped.
pub type PreviewTimer = LimitTimer;

/// Build the display screenshot request for one preview frame.
fn preview_request() -> ScreenshotRequest {
    ScreenshotRequest {
        mode: CaptureMode::Display,
        ..ScreenshotRequest::default()
    }
}

/// Return `data` when it is a JPEG frame within the preview byte cap.
fn bounded_preview_frame(data: Vec<u8>) -> Option<Vec<u8>> {
    if decodable_jpeg(&data) && data.len() <= PREVIEW_MAX_FRAME_BYTES {
        Some(data)
    } else {
        None
    }
}

/// The fallback suppression reason for a disposition without a typed reason.
const UNCATEGORISED_SUPPRESSION: &str = "suppressed";

#[derive(Debug, Default)]
struct PipelineStats {
    total: u64,
    by_reason: BTreeMap<String, u64>,
}

impl PipelineStats {
    fn record(&mut self, reason: &str) {
        self.total = self.total.saturating_add(1);
        let entry = self.by_reason.entry(reason.to_owned()).or_insert(0);
        *entry = entry.saturating_add(1);
    }
}

fn lock_stats(stats: &Mutex<PipelineStats>) -> MutexGuard<'_, PipelineStats> {
    stats
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn lock_limit_guard(
    slot: &Mutex<Option<LimitTimerGuard>>,
) -> MutexGuard<'_, Option<LimitTimerGuard>> {
    slot.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn suppression_counts(stats: &Mutex<PipelineStats>) -> SuppressionCounts {
    let stats = lock_stats(stats);
    SuppressionCounts {
        total: stats.total,
        by_reason: stats.by_reason.clone(),
    }
}

/// Optional capture pipeline dependencies for a [`RecordingCoordinator`].
pub struct RecordingPipelineOptions {
    source: Option<Box<dyn RecordingSource + Send>>,
    redactor: Redactor,
    secure_input_probe: Option<Arc<dyn SecureInputProbe>>,
    preview: PreviewStore,
    capture: Option<Arc<dyn Capture + Send + Sync>>,
}

impl fmt::Debug for RecordingPipelineOptions {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RecordingPipelineOptions")
            .field("has_source", &self.source.is_some())
            .field("redactor", &self.redactor)
            .field("has_secure_input_probe", &self.secure_input_probe.is_some())
            .field("has_capture", &self.capture.is_some())
            .finish()
    }
}

impl Default for RecordingPipelineOptions {
    fn default() -> Self {
        Self {
            source: None,
            redactor: Redactor::new(),
            secure_input_probe: None,
            preview: PreviewStore::new(),
            capture: None,
        }
    }
}

impl RecordingPipelineOptions {
    /// Create options with no capture source, the default redactor and no probe.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Attach the capture source that the coordinator arms with the pipeline sink.
    #[must_use]
    pub fn with_source(mut self, source: Box<dyn RecordingSource + Send>) -> Self {
        self.source = Some(source);
        self
    }

    /// Use `redactor` for the write path.
    #[must_use]
    pub fn with_redactor(mut self, redactor: Redactor) -> Self {
        self.redactor = redactor;
        self
    }

    /// Attach the secure-input probe.
    #[must_use]
    pub fn with_secure_input_probe(mut self, probe: Arc<dyn SecureInputProbe>) -> Self {
        self.secure_input_probe = Some(probe);
        self
    }

    /// Use `preview` as the shared preview frame store.
    #[must_use]
    pub fn with_preview(mut self, preview: PreviewStore) -> Self {
        self.preview = preview;
        self
    }

    /// Attach the capture seam that produces preview frames.
    #[must_use]
    pub fn with_capture(mut self, capture: Arc<dyn Capture + Send + Sync>) -> Self {
        self.capture = Some(capture);
        self
    }
}

struct LiveSession {
    session_id: String,
    started_at: Duration,
    started_at_ms: u64,
    limit: RecordingTimeLimit,
    journal: ActionJournal,
    _lock: SessionLock,
    _lease: RecordingActivityLease,
    sink: Option<EventSink>,
    pipeline: Option<JoinHandle<()>>,
    stats: Arc<Mutex<PipelineStats>>,
    _limit_guard: Arc<Mutex<Option<LimitTimerGuard>>>,
    _preview_guard: Arc<Mutex<Option<LimitTimerGuard>>>,
}

#[derive(Default)]
struct CoordinatorState {
    live: Option<LiveSession>,
    source: Option<Box<dyn RecordingSource + Send>>,
    pipeline_errors: Arc<AtomicU64>,
}

/// The thread-safe recording coordinator shared by every connection.
#[derive(Clone)]
pub struct RecordingCoordinator {
    inner: Arc<Mutex<CoordinatorState>>,
    root: PathBuf,
    settings_path: Option<PathBuf>,
    clock: Arc<dyn Clock + Send + Sync>,
    journal_caps: JournalCaps,
    redactor: Redactor,
    secure_input_probe: Option<Arc<dyn SecureInputProbe>>,
    preview: PreviewStore,
    capture: Option<Arc<dyn Capture + Send + Sync>>,
    limit_timer: LimitTimer,
    preview_timer: PreviewTimer,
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
    journal_caps: JournalCaps,
) -> Result<LiveSession, RecordingError> {
    let lease =
        RecordingActivityLease::acquire_recording(&lease_state_dir(root), &MacLeasePlatform::new())
            .map_err(recording_lease_error)?;
    let directory = create_session_directory(root, session_id)?;
    let (lock, started_at) = match populate_session(&directory, session_id, task_only, clock) {
        Ok(values) => values,
        Err(error) => {
            let _ = fs::remove_dir_all(&directory);
            return Err(error);
        }
    };
    let mut journal = ActionJournal::new(journal_caps);
    let events = JSONLStore::new(directory.join(EVENTS_FILE));
    let started = journal
        .begin_session(session_id, &directory, None)
        .and_then(|()| journal.drain().map(|_| ()))
        .and_then(|()| events.truncate_to_zero());
    match started {
        Ok(()) => Ok(LiveSession {
            session_id: session_id.to_owned(),
            started_at,
            started_at_ms: duration_ms(started_at),
            limit,
            journal,
            _lock: lock,
            _lease: lease,
            sink: None,
            pipeline: None,
            stats: Arc::new(Mutex::new(PipelineStats::default())),
            _limit_guard: Arc::new(Mutex::new(None)),
            _preview_guard: Arc::new(Mutex::new(None)),
        }),
        Err(error) => {
            drop(lock);
            let _ = fs::remove_dir_all(&directory);
            Err(error)
        }
    }
}

impl RecordingCoordinator {
    /// Create a coordinator with an explicit recordings root and clock.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>, clock: Arc<dyn Clock + Send + Sync>) -> Self {
        Self::with_journal_caps(root, clock, JournalCaps::default())
    }

    /// Create a coordinator with explicit action journal caps.
    #[must_use]
    pub fn with_journal_caps(
        root: impl Into<PathBuf>,
        clock: Arc<dyn Clock + Send + Sync>,
        journal_caps: JournalCaps,
    ) -> Self {
        Self::with_options(
            root,
            clock,
            journal_caps,
            RecordingPipelineOptions::default(),
        )
    }

    /// Create a coordinator with capture pipeline options.
    #[must_use]
    pub fn with_pipeline(
        root: impl Into<PathBuf>,
        clock: Arc<dyn Clock + Send + Sync>,
        options: RecordingPipelineOptions,
    ) -> Self {
        Self::with_options(root, clock, JournalCaps::default(), options)
    }

    fn with_options(
        root: impl Into<PathBuf>,
        clock: Arc<dyn Clock + Send + Sync>,
        journal_caps: JournalCaps,
        options: RecordingPipelineOptions,
    ) -> Self {
        let root = root.into();
        let settings_path = state_settings_path(&root);
        let RecordingPipelineOptions {
            source,
            redactor,
            secure_input_probe,
            preview,
            capture,
        } = options;
        let state = CoordinatorState {
            source,
            ..CoordinatorState::default()
        };
        Self {
            inner: Arc::new(Mutex::new(state)),
            root,
            settings_path,
            clock,
            journal_caps,
            redactor,
            secure_input_probe,
            preview,
            capture,
            limit_timer: default_limit_timer(),
            preview_timer: default_limit_timer(),
        }
    }

    /// Replace the recording-limit wakeup scheduler.
    #[must_use]
    pub fn with_limit_timer(mut self, limit_timer: LimitTimer) -> Self {
        self.limit_timer = limit_timer;
        self
    }

    /// Replace the preview frame wakeup scheduler.
    #[must_use]
    pub fn with_preview_timer(mut self, preview_timer: PreviewTimer) -> Self {
        self.preview_timer = preview_timer;
        self
    }

    /// Return the shared preview frame store that the producer writes.
    #[must_use]
    pub fn preview_store(&self) -> PreviewStore {
        self.preview.clone()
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
    /// [`RecordingError::SessionBusy`] when a session is live or a live
    /// activity lease blocks the start, and [`RecordingError::WriteFailure`]
    /// when the session or lease files cannot be created.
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
        let limit_duration = limit.limit();
        let mut live = create_live_session(
            &self.root,
            &session_id,
            task_only,
            self.clock.as_ref(),
            limit,
            self.journal_caps,
        )?;
        let directory = session_directory(&self.root, &session_id)?;
        let (sink, receiver) = EventSink::channel();
        let source_result = match state.source.as_mut() {
            Some(source) => {
                source.arm(sink.clone());
                source.start()
            }
            None => Ok(()),
        };
        if source_result.is_err() {
            drop(live);
            let _ = fs::remove_dir_all(&directory);
            return Err(RecordingError::WriteFailure);
        }
        let errors = Arc::new(AtomicU64::new(0));
        let mut filter = RecordFilter::standard();
        filter.recorder_pid = Some(current_process_pid());
        let runtime = PipelineRuntime {
            clock: Arc::clone(&self.clock),
            redactor: self.redactor,
            probe: self.secure_input_probe.clone(),
            normalizer: EventNormalizer::new(NormalizerOptions::default()),
            keyboard: KeyboardReducer::new(KeyboardReducerOptions::default()),
            filter,
            store: JSONLStore::new(directory.join(EVENTS_FILE)),
            stats: Arc::clone(&live.stats),
        };
        let pipeline_errors = Arc::clone(&errors);
        let handle = match thread::Builder::new()
            .name(PIPELINE_THREAD_NAME.to_owned())
            .spawn(move || run_pipeline(runtime, receiver, &pipeline_errors))
        {
            Ok(handle) => handle,
            Err(_) => {
                if let Some(source) = state.source.as_mut() {
                    source.stop();
                }
                drop(sink);
                drop(live);
                let _ = fs::remove_dir_all(&directory);
                return Err(RecordingError::WriteFailure);
            }
        };
        state.pipeline_errors = errors;
        live.sink = Some(sink);
        live.pipeline = Some(handle);
        let reply = StartReply {
            session_id: live.session_id.clone(),
            started_at_ms: live.started_at_ms,
        };
        let guard_slot = Arc::clone(&live._limit_guard);
        let preview_guard_slot = Arc::clone(&live._preview_guard);
        state.live = Some(live);
        drop(state);
        self.preview.start_session(&reply.session_id);
        self.capture_preview_frame(&reply.session_id);
        self.arm_preview_timer(&reply.session_id, &preview_guard_slot);
        let coordinator = self.clone();
        let timer_session = reply.session_id.clone();
        let guard = (self.limit_timer)(
            limit_duration,
            Box::new(move || {
                let _ = coordinator.expire_limit_for(&timer_session);
            }),
        );
        *lock_limit_guard(&guard_slot) = Some(guard);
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
        let session_id = live.session_id.clone();
        let started_at_ms = live.started_at_ms;
        let mut live = live;
        stop_pipeline(&mut state, &mut live);
        let ended_at_ms = clock_ms(self.clock.as_ref());
        let counts = suppression_counts(&live.stats);
        if let Err(error) = finalise_session_with_suppression(
            &self.root,
            &session_id,
            ended_at_ms,
            END_REASON_STOPPED,
            &counts,
        ) {
            state.live = Some(live);
            return Err(error);
        }
        self.preview.end_session(&session_id);
        let journal_result = live.journal.end_session(&session_id, false);
        drop(live);
        journal_result?;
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
        let mut live = match state.live.take() {
            Some(live) if live.session_id == session_id => live,
            Some(live) => {
                state.live = Some(live);
                return Err(RecordingError::InvalidSession);
            }
            None => return Err(RecordingError::InvalidSession),
        };
        stop_pipeline(&mut state, &mut live);
        self.preview.end_session(session_id);
        let journal_result = live.journal.end_session(session_id, true);
        drop(live);
        drop(state);
        journal_result?;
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
        let recovered = recover_sessions(task_only, &self.root)?;
        for meta in &recovered {
            self.preview.end_session(&meta.id);
        }
        Ok(recovered)
    }

    /// Finalise the live session as interrupted and release its lock.
    ///
    /// Return `Ok(None)` when no session is live.
    fn finalise_live_as_interrupted(&self) -> Result<Option<StopReply>, RecordingError> {
        let mut state = self.lock();
        let Some(mut live) = state.live.take() else {
            return Ok(None);
        };
        let session_id = live.session_id.clone();
        let started_at_ms = live.started_at_ms;
        stop_pipeline(&mut state, &mut live);
        self.preview.end_session(&session_id);
        let ended_at_ms = clock_ms(self.clock.as_ref());
        let counts = suppression_counts(&live.stats);
        let result = finalise_session_with_suppression(
            &self.root,
            &session_id,
            ended_at_ms,
            END_REASON_INTERRUPTED,
            &counts,
        );
        let journal_result = live.journal.end_session(&session_id, false);
        drop(live);
        result?;
        journal_result?;
        Ok(Some(StopReply {
            session_id,
            started_at_ms,
            ended_at_ms,
        }))
    }

    /// Expire the named live session when its limit timer wakes.
    fn expire_limit_for(&self, session_id: &str) -> Option<String> {
        let mut state = self.lock();
        let matches = state
            .live
            .as_ref()
            .is_some_and(|live| live.session_id == session_id);
        if !matches {
            return None;
        }
        self.expire_live_if_due(&mut state)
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
        stop_pipeline(state, &mut live);
        if live.journal.end_session(&session_id, false).is_err() {
            state.live = Some(live);
            return None;
        }
        let counts = suppression_counts(&live.stats);
        if finalise_session_with_suppression(
            &self.root,
            &session_id,
            ended_at_ms,
            reason.as_str(),
            &counts,
        )
        .is_err()
        {
            state.live = Some(live);
            return None;
        }
        self.preview.end_session(&session_id);
        drop(live);
        Some(reason.as_str().to_owned())
    }

    /// Record the accepted phase of one tool call in the live journal.
    ///
    /// Return `Ok(None)` when no session is live or the pending action cap is
    /// reached. A full queue drops the record with a counted reason without
    /// blocking the tool call.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::WriteFailure`] when the journal row cannot be
    /// encoded or written.
    pub fn record_action_begin(
        &self,
        action_id: &str,
        client: &RecordedActionClient,
        tool: &str,
        task_id: Option<&str>,
    ) -> Result<Option<Ticket>, RecordingError> {
        let mut state = self.lock();
        let Some(live) = state.live.as_mut() else {
            return Ok(None);
        };
        let ticket = live.journal.begin(action_id, client, tool, task_id)?;
        live.journal.drain()?;
        Ok(ticket)
    }

    /// Record the started phase of one pending tool call.
    ///
    /// When no session is live this is a no-op.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::InvalidSession`] when the ticket does not name
    /// the live session and a pending action, and [`RecordingError::WriteFailure`]
    /// when the journal row cannot be encoded or written.
    pub fn record_action_started(&self, ticket: &Ticket) -> Result<(), RecordingError> {
        let mut state = self.lock();
        let Some(live) = state.live.as_mut() else {
            return Ok(());
        };
        live.journal.started(ticket)?;
        live.journal.drain()?;
        Ok(())
    }

    /// Record the finished phase of one pending tool call.
    ///
    /// When no session is live this is a no-op.
    ///
    /// # Errors
    ///
    /// Return [`RecordingError::InvalidSession`] when the ticket does not name
    /// the live session and a pending action, and [`RecordingError::WriteFailure`]
    /// when the journal row cannot be encoded or written.
    pub fn record_action_finish(
        &self,
        ticket: &Ticket,
        outcome: ActionOutcome,
    ) -> Result<(), RecordingError> {
        let mut state = self.lock();
        let Some(live) = state.live.as_mut() else {
            return Ok(());
        };
        live.journal.finish(ticket, outcome)?;
        live.journal.drain()?;
        Ok(())
    }

    /// Return the number of capture pipeline errors counted for the current or
    /// last session.
    #[must_use]
    pub fn pipeline_error_count(&self) -> u64 {
        self.lock().pipeline_errors.load(Ordering::SeqCst)
    }

    /// Return the live journal drop count for `reason`, or zero when idle.
    #[must_use]
    pub fn journal_dropped_count(&self, reason: DropReason) -> u64 {
        let state = self.lock();
        state
            .live
            .as_ref()
            .map_or(0, |live| live.journal.dropped_count(reason))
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

    /// Return the preview guard slot of the named live session, when live.
    fn preview_guard_slot(&self, session_id: &str) -> Option<Arc<Mutex<Option<LimitTimerGuard>>>> {
        let state = self.lock();
        state
            .live
            .as_ref()
            .filter(|live| live.session_id == session_id)
            .map(|live| Arc::clone(&live._preview_guard))
    }

    /// Arm one preview wakeup when a capture seam is wired.
    fn arm_preview_timer(&self, session_id: &str, slot: &Arc<Mutex<Option<LimitTimerGuard>>>) {
        if self.capture.is_none() {
            return;
        }
        let coordinator = self.clone();
        let timer_session = session_id.to_owned();
        let guard = (self.preview_timer)(
            PREVIEW_INTERVAL,
            Box::new(move || coordinator.run_preview_tick(&timer_session)),
        );
        *lock_limit_guard(slot) = Some(guard);
    }

    /// Capture one preview frame and re-arm the next tick while live.
    fn run_preview_tick(&self, session_id: &str) {
        if self.preview_guard_slot(session_id).is_none() {
            return;
        }
        self.capture_preview_frame(session_id);
        let Some(slot) = self.preview_guard_slot(session_id) else {
            return;
        };
        self.arm_preview_timer(session_id, &slot);
    }

    /// Capture one display frame and store it when it is a bounded JPEG.
    fn capture_preview_frame(&self, session_id: &str) {
        let Some(capture) = self.capture.as_ref() else {
            return;
        };
        let Ok(result) = capture.capture(&preview_request()) else {
            return;
        };
        let Some(frame) = bounded_preview_frame(result.image_data) else {
            return;
        };
        let _ = self.preview.put_frame(session_id, frame);
    }
}

fn stop_pipeline(state: &mut CoordinatorState, live: &mut LiveSession) {
    if let Some(source) = state.source.as_mut() {
        source.stop();
    }
    let sink = live.sink.take();
    drop(sink);
    if let Some(handle) = live.pipeline.take() {
        if handle.join().is_err() {
            state.pipeline_errors.fetch_add(1, Ordering::SeqCst);
        }
    }
}

struct PipelineRuntime {
    clock: Arc<dyn Clock + Send + Sync>,
    redactor: Redactor,
    probe: Option<Arc<dyn SecureInputProbe>>,
    normalizer: EventNormalizer,
    keyboard: KeyboardReducer,
    filter: RecordFilter,
    store: JSONLStore,
    stats: Arc<Mutex<PipelineStats>>,
}

impl PipelineRuntime {
    fn process(&mut self, mut event: RecordedEvent) -> Result<(), RecordingError> {
        event.timestamp_ms = pipeline_timestamp_ms(self.clock.as_ref());
        if let Some(probe) = self.probe.as_deref() {
            apply_secure_input(&mut event, probe);
        }
        if event.kind == EventKind::KeyDown {
            return self.process_key_down(event);
        }
        if event.kind != EventKind::KeyUp {
            self.flush_keyboard()?;
        }
        self.write_event(event)
    }

    fn process_key_down(&mut self, event: RecordedEvent) -> Result<(), RecordingError> {
        let recorded = match self.normalizer.ingest(event) {
            NormalizerDecision::Record(recorded) => *recorded,
            NormalizerDecision::Suppress { reason } => {
                self.record_suppression(reason.as_str());
                return Ok(());
            }
        };
        let output = self.keyboard.key_down(
            recorded.key.as_deref().unwrap_or_default(),
            recorded.value.as_deref(),
            recorded.keyboard_modifiers.as_deref().unwrap_or(&[]),
            recorded.timestamp_ms,
            recorded.target.as_ref(),
            recorded.app.as_ref(),
            recorded.window.as_ref(),
            recorded.secure_input.unwrap_or(false),
        );
        match output {
            KeyboardReducerOutput::Buffered => Ok(()),
            KeyboardReducerOutput::Emit(events) => {
                for emitted in events {
                    self.write_event(emitted)?;
                }
                Ok(())
            }
        }
    }

    fn flush_keyboard(&mut self) -> Result<(), RecordingError> {
        if let Some(event) = self.keyboard.flush() {
            self.write_event(event)?;
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), RecordingError> {
        self.flush_keyboard()
    }

    fn write_event(&mut self, event: RecordedEvent) -> Result<(), RecordingError> {
        let event = match self.normalizer.ingest(event) {
            NormalizerDecision::Record(recorded) => *recorded,
            NormalizerDecision::Suppress { reason } => {
                self.record_suppression(reason.as_str());
                return Ok(());
            }
        };
        let disposition = self.filter.disposition(&event);
        if !disposition.is_recorded() {
            let reason = disposition
                .reason()
                .map_or(UNCATEGORISED_SUPPRESSION, |reason| reason.as_str());
            self.record_suppression(reason);
            return Ok(());
        }
        let row = EventProjector::project_with(&event, &self.redactor);
        self.store.append_row(&row).map(|_| ())
    }

    fn record_suppression(&self, reason: &str) {
        lock_stats(&self.stats).record(reason);
    }
}

fn run_pipeline(
    mut runtime: PipelineRuntime,
    receiver: Receiver<RecordedEvent>,
    errors: &AtomicU64,
) {
    for event in receiver {
        if runtime.process(event).is_err() {
            errors.fetch_add(1, Ordering::SeqCst);
        }
    }
    if runtime.flush().is_err() {
        errors.fetch_add(1, Ordering::SeqCst);
    }
}

fn pipeline_timestamp_ms(clock: &dyn Clock) -> i64 {
    i64::try_from(clock.now().as_millis()).unwrap_or(i64::MAX)
}

/// Stamp `secure_input` while any process owns secure keyboard input.
///
/// Secure input is a system-wide state (`kCGSSessionSecureInputPID`), so a
/// tap event carries the CoreGraphics source pid rather than the pid of the
/// secure field. The rule from `fixtures/kimicu-0.7.10/recording/secure-input.json`
/// applies regardless of the event target pid: while a secure field owns
/// keyboard input, every event is stamped `secureInput:true`, and the projector
/// then strips the text and key payload from keyboard events.
fn apply_secure_input(event: &mut RecordedEvent, probe: &dyn SecureInputProbe) {
    if probe.owner_pid().is_some() {
        event.secure_input = Some(true);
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

// SPDX-License-Identifier: LicenseRef-Proprietary

//! `rec11_session_lock_and_recovery`: the per-session lock, the session
//! record, startup recovery, stop, discard and the one-shot shutdown cleanup
//! (RE8 RT82).

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use cu_core::access::{SETTINGS_FILE, SETTINGS_VERSION};
use cu_core::clock::MockClock;
use cu_core::error::RecordingError;
use cu_core::record::event::RecordingEndReason;
use cu_core::record::session::{
    END_REASON_INTERRUPTED, END_REASON_STOPPED, SESSION_LOCK_FILE, SESSION_META_FILE, SessionLock,
    SessionMeta,
};
use cu_core::record::{ConsentDecision, RECORDINGS_DIR};
use cu_core::uds::frame::FrameCodec;
use cu_service::lifecycle::LifecycleHook;
use cu_service::recording::{RecordingCoordinator, RecordingHook, RecordingState};
use serde_json::{Value, json};

type TestError = Box<dyn std::error::Error>;

/// The first stderr line of the service process.
const START_LINE: &str = "anton-cu runtime: listening on UDS\n";

/// A stable session id for pre-seeded session directories.
const SEEDED_ID: &str = "11111111-1111-4111-8111-111111111111";

/// A second stable session id for pre-seeded session directories.
const CLEAN_ID: &str = "22222222-2222-4222-8222-222222222222";

fn mock_clock(times: usize, millis: u64) -> MockClock {
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(times)
        .returning(move || Duration::from_millis(millis));
    clock
}

fn coordinator(root: &Path, clock: MockClock) -> RecordingCoordinator {
    RecordingCoordinator::new(root.to_path_buf(), Arc::new(clock))
}

/// The default recording limit in milliseconds (1800 s).
const DEFAULT_LIMIT_MS: u64 = 1_800_000;

/// A shortened recording limit in seconds for the settings-key case.
const SHORT_LIMIT_S: u64 = 60;

fn shared_clock(now_ms: &Arc<AtomicU64>, times: usize) -> MockClock {
    let now = Arc::clone(now_ms);
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(times)
        .returning(move || Duration::from_millis(now.load(Ordering::SeqCst)));
    clock
}

fn assert_default_limit_expires_once() -> Result<(), TestError> {
    // Arrange: a live session under a recordings root with no settings file.
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join(RECORDINGS_DIR);
    let now_ms = Arc::new(AtomicU64::new(0));
    let coordinator = coordinator(&root, shared_clock(&now_ms, 3));
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act: poll just before the 1800 s default, then at the limit.
    now_ms.store(DEFAULT_LIMIT_MS - 1, Ordering::SeqCst);
    let before = coordinator.status();
    now_ms.store(DEFAULT_LIMIT_MS, Ordering::SeqCst);
    let expired = coordinator.status();

    // Assert: the session stays live before the limit and finalises once at it.
    assert_eq!(before.state, RecordingState::Recording);
    assert_eq!(before.end_reason, None);
    assert_eq!(expired.state, RecordingState::Idle);
    assert_eq!(
        expired.end_reason.as_deref(),
        Some(RecordingEndReason::MaxDuration.as_str())
    );
    let meta = read_meta(&root, &started.session_id)?;
    assert_eq!(meta.ended_at_ms, Some(DEFAULT_LIMIT_MS));
    assert_eq!(
        meta.end_reason.as_deref(),
        Some(RecordingEndReason::MaxDuration.as_str())
    );
    assert!(meta.is_complete());
    assert!(
        !root
            .join(&started.session_id)
            .join(SESSION_LOCK_FILE)
            .exists()
    );

    // Act: time moves past the limit, status is polled again, and stop is tried.
    now_ms.store(DEFAULT_LIMIT_MS + 10_000, Ordering::SeqCst);
    let after = coordinator.status();
    let stopped = coordinator.stop(&started.session_id);

    // Assert: expiry fires once and writes no second end reason.
    assert_eq!(after.state, RecordingState::Idle);
    assert_eq!(after.end_reason, None);
    assert_eq!(stopped, Err(RecordingError::InvalidSession));
    let later = read_meta(&root, &started.session_id)?;
    assert_eq!(later.ended_at_ms, Some(DEFAULT_LIMIT_MS));
    assert_eq!(
        later.end_reason.as_deref(),
        Some(RecordingEndReason::MaxDuration.as_str())
    );
    Ok(())
}

fn assert_user_stop_before_limit_wins() -> Result<(), TestError> {
    // Arrange: a live session with the default 1800 s limit.
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join(RECORDINGS_DIR);
    let now_ms = Arc::new(AtomicU64::new(0));
    let coordinator = coordinator(&root, shared_clock(&now_ms, 3));
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act: poll at 1000 s, then stop at 1500 s before the limit.
    now_ms.store(1_000_000, Ordering::SeqCst);
    let live = coordinator.status();
    now_ms.store(1_500_000, Ordering::SeqCst);
    let stopped = coordinator.stop(&started.session_id)?;

    // Assert: the user stop writes the stopped end reason.
    assert_eq!(live.state, RecordingState::Recording);
    assert_eq!(stopped.ended_at_ms, 1_500_000);
    let meta = read_meta(&root, &started.session_id)?;
    assert_eq!(meta.ended_at_ms, Some(1_500_000));
    assert_eq!(
        meta.end_reason.as_deref(),
        Some(RecordingEndReason::ToolStopped.as_str())
    );

    // Act: time passes the limit after the stop, then status is polled.
    now_ms.store(DEFAULT_LIMIT_MS + 60_000, Ordering::SeqCst);
    let after = coordinator.status();

    // Assert: the stop wins and no second end reason is written.
    assert_eq!(after.state, RecordingState::Idle);
    assert_eq!(after.end_reason, None);
    let later = read_meta(&root, &started.session_id)?;
    assert_eq!(later.ended_at_ms, Some(1_500_000));
    assert_eq!(
        later.end_reason.as_deref(),
        Some(RecordingEndReason::ToolStopped.as_str())
    );
    Ok(())
}

fn assert_shortened_setting_is_honoured() -> Result<(), TestError> {
    // Arrange: settings.json beside the recordings root sets a 60 s limit.
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join(RECORDINGS_DIR);
    let settings = temp.path().join(SETTINGS_FILE);
    let bytes = serde_json::to_vec(&json!({
        "version": SETTINGS_VERSION,
        "recording_limit_s": SHORT_LIMIT_S,
    }))?;
    fs::write(&settings, bytes)?;
    let now_ms = Arc::new(AtomicU64::new(0));
    let coordinator = coordinator(&root, shared_clock(&now_ms, 3));
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act: poll just before 60 s, then at 60 s.
    let short_ms = SHORT_LIMIT_S * 1_000;
    now_ms.store(short_ms - 1, Ordering::SeqCst);
    let before = coordinator.status();
    now_ms.store(short_ms, Ordering::SeqCst);
    let expired = coordinator.status();

    // Assert: the shortened limit fires at 60 s, not the 1800 s default.
    assert_eq!(before.state, RecordingState::Recording);
    assert_eq!(expired.state, RecordingState::Idle);
    assert_eq!(
        expired.end_reason.as_deref(),
        Some(RecordingEndReason::MaxDuration.as_str())
    );
    let meta = read_meta(&root, &started.session_id)?;
    assert_eq!(meta.ended_at_ms, Some(short_ms));
    assert_eq!(
        meta.end_reason.as_deref(),
        Some(RecordingEndReason::MaxDuration.as_str())
    );
    assert!(meta.is_complete());
    Ok(())
}

fn unfinished_meta(session_id: &str) -> SessionMeta {
    SessionMeta {
        id: session_id.to_owned(),
        started_at_ms: 1_700_000_000_000,
        ended_at_ms: None,
        end_reason: None,
        events_path: "events.jsonl".to_owned(),
        suppressed_event_count: 0,
        suppressed_event_counts: BTreeMap::new(),
        task_only: false,
        consent_source: "admin".to_owned(),
    }
}

fn read_meta(root: &Path, session_id: &str) -> Result<SessionMeta, TestError> {
    let bytes = fs::read(root.join(session_id).join(SESSION_META_FILE))?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn assert_second_live_session_refused() -> Result<(), TestError> {
    // Arrange: one live session on a temporary recordings root.
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join(RECORDINGS_DIR);
    let coordinator = coordinator(&root, mock_clock(2, 100));
    let first = coordinator.start(ConsentDecision::Granted, false)?;
    let lock_path = root.join(&first.session_id).join(SESSION_LOCK_FILE);

    // Act: a second start and a second direct lock acquisition.
    let second = coordinator.start(ConsentDecision::Granted, false);
    let second_lock = SessionLock::try_acquire(&lock_path)?;
    let status = coordinator.status();

    // Assert: the single live session is kept and no second directory exists.
    assert_eq!(second, Err(RecordingError::SessionBusy));
    assert_eq!(second_lock, None);
    assert_eq!(status.state, RecordingState::Recording);
    assert_eq!(
        status.session_id.as_deref(),
        Some(first.session_id.as_str())
    );
    assert_eq!(fs::read_dir(&root)?.count(), 1);
    Ok(())
}

fn assert_unfinished_session_marked_interrupted() -> Result<(), TestError> {
    // Arrange: one unfinished directory and one cleanly ended directory.
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join(RECORDINGS_DIR);
    let seeded = root.join(SEEDED_ID);
    fs::create_dir_all(&seeded)?;
    unfinished_meta(SEEDED_ID).write_to(&seeded.join(SESSION_META_FILE))?;
    let clean = root.join(CLEAN_ID);
    fs::create_dir_all(&clean)?;
    let mut clean_meta = unfinished_meta(CLEAN_ID);
    clean_meta.finalise(1_700_000_000_900, END_REASON_STOPPED);
    clean_meta.write_to(&clean.join(SESSION_META_FILE))?;
    let coordinator = coordinator(&root, mock_clock(0, 0));
    let mut hook = RecordingHook::new(coordinator);

    // Act: the startup hook recovers interrupted sessions, then recovery runs again.
    hook.on_startup();
    let recovered = cu_core::record::session::recover_interrupted_sessions(false, &root)?;

    // Assert: the unfinished session is interrupted and never complete.
    let seeded_meta = read_meta(&root, SEEDED_ID)?;
    assert_eq!(
        seeded_meta.end_reason.as_deref(),
        Some(END_REASON_INTERRUPTED)
    );
    assert_eq!(seeded_meta.ended_at_ms, None);
    assert!(!seeded_meta.is_complete());
    let stored: Value = serde_json::from_slice(&fs::read(seeded.join(SESSION_META_FILE))?)?;
    assert_eq!(stored["end_reason"], json!(END_REASON_INTERRUPTED));
    assert_eq!(stored.get("ended_at_ms"), None);
    assert_eq!(recovered, Vec::<SessionMeta>::new());
    let clean_meta = read_meta(&root, CLEAN_ID)?;
    assert_eq!(clean_meta.end_reason.as_deref(), Some(END_REASON_STOPPED));
    assert_eq!(clean_meta.ended_at_ms, Some(1_700_000_000_900));
    assert!(clean_meta.is_complete());
    Ok(())
}

fn assert_clean_stop_finalises_meta() -> Result<(), TestError> {
    // Arrange: one live session with a clock that reads once at start and once at stop.
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join(RECORDINGS_DIR);
    let coordinator = coordinator(&root, mock_clock(2, 1_700_000_000_500));
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act: a clean stop.
    let stopped = coordinator.stop(&started.session_id)?;

    // Assert: the reply and session.json carry the end time and end reason.
    assert_eq!(stopped.ended_at_ms, 1_700_000_000_500);
    let meta = read_meta(&root, &started.session_id)?;
    assert_eq!(meta.ended_at_ms, Some(1_700_000_000_500));
    assert_eq!(meta.end_reason.as_deref(), Some(END_REASON_STOPPED));
    assert_eq!(meta.events_path, "events.jsonl");
    assert_eq!(meta.consent_source, "admin");
    assert!(meta.is_complete());
    Ok(())
}

fn assert_discard_requires_confirm_and_is_idempotent() -> Result<(), TestError> {
    // Arrange: one live session.
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join(RECORDINGS_DIR);
    let coordinator = coordinator(&root, mock_clock(2, 200));
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let first_directory = root.join(&started.session_id);

    // Act: discard without confirmation, then with confirmation.
    let refused = coordinator.discard(&started.session_id, false);
    let kept = first_directory.exists();
    let discarded = coordinator.discard(&started.session_id, true)?;

    // Assert: only the confirmed discard removes the directory.
    assert_eq!(refused, Err(RecordingError::InvalidSession));
    assert!(kept);
    assert_eq!(discarded.session_id, started.session_id);
    assert!(!first_directory.exists());

    // Arrange: a second live session whose directory is already gone.
    let second = coordinator.start(ConsentDecision::Granted, false)?;
    fs::remove_dir_all(root.join(&second.session_id))?;

    // Act: discard the session whose directory is already removed.
    let again = coordinator.discard(&second.session_id, true)?;

    // Assert: the discard is idempotent for the absent directory.
    assert_eq!(again.session_id, second.session_id);
    assert!(!root.join(&second.session_id).exists());
    Ok(())
}

fn assert_shutdown_finalises_live_session_once() -> Result<(), TestError> {
    // Arrange: one live session and a hook with two clock readings (start and shutdown).
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join(RECORDINGS_DIR);
    let coordinator = coordinator(&root, mock_clock(2, 700));
    let mut hook = RecordingHook::new(coordinator.clone());
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act: two signal deliveries call on_shutdown twice.
    hook.on_shutdown();
    hook.on_shutdown();

    // Assert: the live session is finalised once as interrupted and the coordinator is idle.
    let status = coordinator.status();
    assert_eq!(status.state, RecordingState::Idle);
    let meta = read_meta(&root, &started.session_id)?;
    assert_eq!(meta.ended_at_ms, Some(700));
    assert_eq!(meta.end_reason.as_deref(), Some(END_REASON_INTERRUPTED));
    assert!(meta.is_complete());
    Ok(())
}

struct ChildGuard {
    child: Child,
}

impl ChildGuard {
    fn new(child: Child) -> Self {
        Self { child }
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn send_frame(stream: &mut UnixStream, value: &Value) -> Result<(), TestError> {
    let body = serde_json::to_vec(value)?;
    let frame = FrameCodec::encode(&body)?;
    stream.write_all(&frame)?;
    stream.flush()?;
    Ok(())
}

fn read_frame(stream: &mut UnixStream) -> Result<Value, TestError> {
    let body = FrameCodec::read_frame(stream)?;
    Ok(serde_json::from_slice(&body)?)
}

fn assert_process_startup_recovers_interrupted() -> Result<(), TestError> {
    // Arrange: a state root with one unfinished session directory.
    let temp = tempfile::TempDir::new()?;
    let root = temp.path();
    let seeded = root.join(RECORDINGS_DIR).join(SEEDED_ID);
    fs::create_dir_all(&seeded)?;
    unfinished_meta(SEEDED_ID).write_to(&seeded.join(SESSION_META_FILE))?;
    let mut child = ChildGuard::new(
        Command::new(env!("CARGO_BIN_EXE_anton-cu"))
            .arg("service")
            .env("ANTON_CU_DATA_DIR", root)
            .env("ANTON_CU_ALLOW_UNSIGNED_PEERS", "1")
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?,
    );
    let stderr = child
        .child
        .stderr
        .take()
        .ok_or_else(|| std::io::Error::other("the child has no stderr"))?;
    let mut reader = BufReader::new(stderr);
    let mut line = String::new();
    reader.read_line(&mut line)?;

    // Act: connect and complete hello, which the accept loop handles after on_startup.
    let token = fs::read_to_string(root.join("runtime.token"))?;
    let mut stream = UnixStream::connect(root.join("runtime.sock"))?;
    send_frame(
        &mut stream,
        &json!({
            "type": "hello",
            "id": "rec11-hello",
            "protocol": "ANTON-CU-UDS-1",
            "versions": [1],
            "token": token,
        }),
    )?;
    let hello = read_frame(&mut stream)?;

    // Assert: startup recovery marked the directory interrupted, never complete.
    assert_eq!(line, START_LINE);
    assert_eq!(hello["ok"], json!(true));
    let meta = read_meta(&root.join(RECORDINGS_DIR), SEEDED_ID)?;
    assert_eq!(meta.end_reason.as_deref(), Some(END_REASON_INTERRUPTED));
    assert_eq!(meta.ended_at_ms, None);
    assert!(!meta.is_complete());

    // Act: terminate the process cleanly.
    let killed = Command::new("kill")
        .arg("-TERM")
        .arg(child.child.id().to_string())
        .status()?;
    let status = child.child.wait()?;

    // Assert: the graceful shutdown exits zero and leaves the recovered record.
    assert!(killed.success());
    assert_eq!(status.code(), Some(0));
    let after = read_meta(&root.join(RECORDINGS_DIR), SEEDED_ID)?;
    assert_eq!(after.end_reason.as_deref(), Some(END_REASON_INTERRUPTED));
    Ok(())
}

#[test]
fn rec11_session_lock_and_recovery() -> Result<(), TestError> {
    assert_second_live_session_refused()?;
    assert_unfinished_session_marked_interrupted()?;
    assert_clean_stop_finalises_meta()?;
    assert_discard_requires_confirm_and_is_idempotent()?;
    assert_shutdown_finalises_live_session_once()?;
    assert_process_startup_recovers_interrupted()?;
    Ok(())
}

#[test]
fn rec14_time_limit_1800() -> Result<(), TestError> {
    assert_default_limit_expires_once()?;
    assert_user_stop_before_limit_wins()?;
    assert_shortened_setting_is_honoured()?;
    Ok(())
}

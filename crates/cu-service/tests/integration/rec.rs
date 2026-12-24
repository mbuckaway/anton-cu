// SPDX-License-Identifier: LicenseRef-Proprietary

//! `rec11_session_lock_and_recovery`: the per-session lock, the session
//! record, startup recovery, stop, discard and the one-shot shutdown cleanup
//! (RE8 RT82).
//! `rec14_time_limit_1800`: the 1800 s monotonic limit (RE8 RT83).
//! `rec18_task_attribution`: `recording_task_id` binding, per-call context,
//! cached repeat receipts and expected-session drop (RE8 RT84).

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::access::{SETTINGS_FILE, SETTINGS_VERSION};
use cu_core::clock::MockClock;
use cu_core::error::RecordingError;
use cu_core::record::attribution::RecordedActionClient;
use cu_core::record::event::RecordingEndReason;
use cu_core::record::journal::{ActionOutcome, FILENAME};
use cu_core::record::session::{
    END_REASON_INTERRUPTED, END_REASON_STOPPED, SESSION_LOCK_FILE, SESSION_META_FILE, SessionLock,
    SessionMeta,
};
use cu_core::record::{ConsentDecision, RECORDINGS_DIR};
use cu_core::uds::dispatch::optional_uuid;
use cu_core::uds::frame::FrameCodec;
use cu_service::lifecycle::LifecycleHook;
use cu_service::recording::{LimitTimer, RecordingCoordinator, RecordingHook, RecordingState};
use serde_json::{Value, json};

type TestError = Box<dyn std::error::Error>;
type PendingExpire = Box<dyn FnOnce() + Send>;

/// The first stderr line of the service process.
const START_LINE: &str = "anton-cu runtime: listening on UDS\n";

/// A stable session id for pre-seeded session directories.
const SEEDED_ID: &str = "11111111-1111-4111-8111-111111111111";

/// A second stable session id for pre-seeded session directories.
const CLEAN_ID: &str = "22222222-2222-4222-8222-222222222222";

const STALE_IDENTIFIER_TOKENS: &[&str] = &[
    "KIMICU_",
    "kimi-record-replay",
    "ai.kimi.cu",
    "ai.kimi.record-replay",
];

fn collect_production_sources(
    dir: &Path,
    out: &mut Vec<std::path::PathBuf>,
) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            if entry.file_name() != "tests" {
                collect_production_sources(&path, out)?;
            }
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("rs")
            && path.file_name().and_then(|name| name.to_str()) != Some("tests.rs")
        {
            out.push(path);
        }
    }
    Ok(())
}

fn collect_swift_sources(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            collect_swift_sources(&path, out)?;
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("swift") {
            out.push(path);
        }
    }
    Ok(())
}

fn repo_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn production_sources() -> Result<Vec<std::path::PathBuf>, TestError> {
    let root = repo_root();
    let crates = root.join("crates");
    let mut sources = Vec::new();
    for entry in fs::read_dir(crates)? {
        let src = entry?.path().join("src");
        if src.is_dir() {
            collect_production_sources(&src, &mut sources)?;
        }
    }
    for swift_root in [
        root.join("apps/AntonCU/Sources"),
        root.join("apps/AntonCU/Packages/ShellKit/Sources"),
    ] {
        assert!(
            swift_root.is_dir(),
            "Swift source root was discovered: {}",
            swift_root.display()
        );
        collect_swift_sources(&swift_root, &mut sources)?;
    }
    sources.sort();
    Ok(sources)
}

fn stale_identifier_in_text(text: &str) -> Option<&'static str> {
    STALE_IDENTIFIER_TOKENS
        .iter()
        .copied()
        .find(|token| text.contains(token))
}

fn stale_identifier_in_bytes(bytes: &[u8]) -> Option<&'static str> {
    STALE_IDENTIFIER_TOKENS.iter().copied().find(|token| {
        let needle = token.as_bytes();
        bytes.windows(needle.len()).any(|window| window == needle)
    })
}

fn assert_binary_has_no_stale_identifiers(path: &Path) -> Result<(), TestError> {
    let binary = fs::read(path)?;
    match stale_identifier_in_bytes(&binary) {
        Some(token) => Err(format!("{} contains stale identifier {token}", path.display()).into()),
        None => Ok(()),
    }
}

fn assert_no_stale_identifiers() -> Result<(), TestError> {
    let sources = production_sources()?;
    assert!(!sources.is_empty(), "production sources were discovered");
    for path in sources {
        let text = fs::read_to_string(&path)?;
        if let Some(token) = stale_identifier_in_text(&text) {
            return Err(format!("{} contains stale identifier {token}", path.display()).into());
        }
    }
    assert_binary_has_no_stale_identifiers(Path::new(env!("CARGO_BIN_EXE_anton-cu")))?;
    Ok(())
}

#[test]
fn rec11_stale_identifier_scan_includes_production_swift_sources() -> Result<(), TestError> {
    // Arrange
    let sources = production_sources()?;

    // Act
    let swift_sources: Vec<&std::path::PathBuf> = sources
        .iter()
        .filter(|path| path.extension().and_then(|extension| extension.to_str()) == Some("swift"))
        .collect();
    let display = swift_sources
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect::<Vec<String>>();
    let has_app_source = display
        .iter()
        .any(|path| path.contains("apps/AntonCU/Sources/"));
    let has_shellkit_source = display
        .iter()
        .any(|path| path.contains("apps/AntonCU/Packages/ShellKit/Sources/"));

    // Assert
    assert!(
        has_app_source,
        "apps/AntonCU/Sources Swift sources are scanned"
    );
    assert!(
        has_shellkit_source,
        "ShellKit Sources Swift sources are scanned"
    );
    Ok(())
}

#[test]
fn rec11_stale_identifier_scan_detects_token_in_binary_bytes() {
    // Arrange
    let stale = b"prefix ai.kimi.cu suffix";
    let clean = b"prefix io.github.mbuckaway.anton-cu suffix";

    // Act
    let found = stale_identifier_in_bytes(stale);
    let missing = stale_identifier_in_bytes(clean);

    // Assert
    assert_eq!(found, Some("ai.kimi.cu"));
    assert_eq!(missing, None);
}

#[test]
fn rec11_stale_identifier_scan_rejects_stale_binary_fixture() -> Result<(), TestError> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let binary = temp.path().join("fixture-binary");
    fs::write(&binary, b"prefix ai.kimi.cu suffix")?;

    // Act
    let result = assert_binary_has_no_stale_identifiers(&binary);

    // Assert
    assert_eq!(
        result.err().map(|error| error.to_string()),
        Some(format!(
            "{} contains stale identifier ai.kimi.cu",
            binary.display()
        ))
    );
    Ok(())
}

#[test]
fn rec11_stale_identifier_scan_accepts_clean_binary_fixture() -> Result<(), TestError> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let binary = temp.path().join("fixture-binary");
    fs::write(&binary, b"prefix io.github.mbuckaway.anton-cu suffix")?;

    // Act
    let result = assert_binary_has_no_stale_identifiers(&binary);

    // Assert
    assert_eq!(result.map_err(|error| error.to_string()), Ok(()));
    Ok(())
}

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

fn assert_limit_fires_without_status_poll() -> Result<(), TestError> {
    // Arrange: a live session with an injected wakeup and no status poll.
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join(RECORDINGS_DIR);
    let now_ms = Arc::new(AtomicU64::new(0));
    let pending: Arc<Mutex<Option<PendingExpire>>> = Arc::new(Mutex::new(None));
    let slot = Arc::clone(&pending);
    let timer: LimitTimer = Arc::new(move |_duration, expire| {
        *slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(expire);
        Box::new(())
    });
    let coordinator = coordinator(&root, shared_clock(&now_ms, 2)).with_limit_timer(timer);
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act: advance the injected clock and run the armed wakeup.
    now_ms.store(DEFAULT_LIMIT_MS, Ordering::SeqCst);
    let expire = pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
        .ok_or_else(|| std::io::Error::other("the limit timer was not armed"))?;
    expire();
    let meta = read_meta(&root, &started.session_id)?;
    let status = coordinator.status();

    // Assert: the session finalises at the limit and releases its lock.
    assert_eq!(meta.ended_at_ms, Some(DEFAULT_LIMIT_MS));
    assert_eq!(
        meta.end_reason.as_deref(),
        Some(RecordingEndReason::MaxDuration.as_str())
    );
    assert!(meta.is_complete());
    assert_eq!(status.state, RecordingState::Idle);
    assert_eq!(status.end_reason, None);
    assert!(
        !root
            .join(&started.session_id)
            .join(SESSION_LOCK_FILE)
            .exists()
    );
    Ok(())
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
    assert_eq!(stored["endReason"], json!(END_REASON_INTERRUPTED));
    assert_eq!(stored.get("endedAtMs"), None);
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
    assert_no_stale_identifiers()?;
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
    assert_limit_fires_without_status_poll()?;
    Ok(())
}

const TASK_ID: &str = "55555555-5555-4555-8555-555555555555";
const PER_CALL_TASK_ID: &str = "66666666-6666-4666-8666-666666666666";
const SESSION_ID_A: &str = "77777777-7777-4777-8777-777777777777";
const SESSION_ID_B: &str = "88888888-8888-4888-8888-888888888888";

fn read_journal_lines(path: &Path) -> Result<Vec<Value>, TestError> {
    let text = fs::read_to_string(path)?;
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| -> Result<Value, TestError> { Ok(serde_json::from_str(line)?) })
        .collect()
}

fn spawn_service(root: &Path) -> Result<ChildGuard, TestError> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_anton-cu"))
        .arg("service")
        .env("ANTON_CU_DATA_DIR", root)
        .env("ANTON_CU_ALLOW_UNSIGNED_PEERS", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| std::io::Error::other("the child has no stderr"))?;
    let mut reader = BufReader::new(stderr);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    if line != START_LINE {
        return Err(std::io::Error::other(format!("unexpected start line: {line:?}")).into());
    }
    Ok(ChildGuard::new(child))
}

fn assert_hello_rejects_non_uuid_task_id_and_closes() -> Result<(), TestError> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path();
    let service = spawn_service(root)?;
    let token = fs::read_to_string(root.join("runtime.token"))?;
    let mut invalid_stream = UnixStream::connect(root.join("runtime.sock"))?;
    let invalid = json!({
        "type": "hello",
        "id": "rec18-bad",
        "protocol": "ANTON-CU-UDS-1",
        "versions": [1],
        "token": token,
        "recording_task_id": "not-a-uuid",
    });

    // Act
    send_frame(&mut invalid_stream, &invalid)?;
    let refusal = read_frame(&mut invalid_stream)?;
    let mut byte = [0_u8; 1];
    let closed = invalid_stream.read(&mut byte)?;

    // Assert
    assert_eq!(refusal["error_code"], json!("invalid_request"));
    assert_eq!(refusal["error"], json!("recording_task_id must be a UUID"));
    assert_eq!(closed, 0);

    // Act: a valid UUID hello is accepted and binds the connection.
    let mut valid_stream = UnixStream::connect(root.join("runtime.sock"))?;
    let valid = json!({
        "type": "hello",
        "id": "rec18-ok",
        "protocol": "ANTON-CU-UDS-1",
        "versions": [1],
        "token": token,
        "recording_task_id": TASK_ID,
    });
    send_frame(&mut valid_stream, &valid)?;
    let hello = read_frame(&mut valid_stream)?;

    // Assert
    assert_eq!(hello["ok"], json!(true));
    assert_eq!(hello["id"], json!("rec18-ok"));
    drop(service);
    Ok(())
}

fn assert_hello_task_id_binds_connection_and_calls() -> Result<(), TestError> {
    // Arrange: the same optional_uuid gate that dispatch runs at hello binds the client.
    let hello = json!({
        "type": "hello",
        "id": "rec18-bind",
        "protocol": "ANTON-CU-UDS-1",
        "versions": [1],
        "recording_task_id": TASK_ID,
    });
    let hello_object = hello
        .as_object()
        .ok_or_else(|| std::io::Error::other("hello must be an object"))?;
    let bound_task_id = optional_uuid(hello_object, "recording_task_id")?;
    let client = RecordedActionClient::new(bound_task_id);
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join(RECORDINGS_DIR);
    let coordinator = coordinator(&root, mock_clock(2, 10));
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let session_id = started.session_id.clone();

    // Act
    let ticket = coordinator
        .record_action_begin("action-1", &client, "list_apps", None)?
        .ok_or_else(|| std::io::Error::other("the action must be accepted"))?;
    coordinator.record_action_started(&ticket)?;
    coordinator.record_action_finish(&ticket, ActionOutcome::Ok)?;
    coordinator.stop(&session_id)?;
    let lines = read_journal_lines(&root.join(&session_id).join(FILENAME))?;

    // Assert: every action row names the connection's task id.
    assert_eq!(client.task_id(), Some(TASK_ID));
    assert_eq!(lines.len(), 5);
    assert_eq!(lines[1]["phase"], json!("accepted"));
    assert_eq!(lines[1]["task_id"], json!(TASK_ID));
    assert_eq!(lines[2]["task_id"], json!(TASK_ID));
    assert_eq!(lines[3]["task_id"], json!(TASK_ID));
    Ok(())
}

fn assert_per_call_context_attributes_tool_call() -> Result<(), TestError> {
    // Arrange
    let context = json!({"recording_task_id": PER_CALL_TASK_ID});
    let context_object = context
        .as_object()
        .ok_or_else(|| std::io::Error::other("context must be an object"))?;
    let per_call_task_id = optional_uuid(context_object, "recording_task_id")?;
    let invalid_context = json!({"recording_task_id": "not-a-uuid"});
    let invalid_object = invalid_context
        .as_object()
        .ok_or_else(|| std::io::Error::other("context must be an object"))?;
    let invalid = optional_uuid(invalid_object, "recording_task_id")
        .err()
        .ok_or_else(|| std::io::Error::other("a non-UUID context must be refused"))?;
    let client = RecordedActionClient::new(Some(TASK_ID.to_owned()));
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join(RECORDINGS_DIR);
    let coordinator = coordinator(&root, mock_clock(2, 20));
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let session_id = started.session_id.clone();

    // Act
    let ticket = coordinator
        .record_action_begin(
            "action-2",
            &client,
            "list_apps",
            per_call_task_id.as_deref(),
        )?
        .ok_or_else(|| std::io::Error::other("the action must be accepted"))?;
    coordinator.record_action_started(&ticket)?;
    coordinator.record_action_finish(&ticket, ActionOutcome::Ok)?;
    coordinator.stop(&session_id)?;
    let lines = read_journal_lines(&root.join(&session_id).join(FILENAME))?;

    // Assert: the per-call task wins and the connection task is still recorded.
    assert_eq!(invalid.code(), "invalid_request");
    assert_eq!(invalid.message(), "recording_task_id must be a UUID");
    assert_eq!(per_call_task_id.as_deref(), Some(PER_CALL_TASK_ID));
    assert_eq!(lines[1]["task_id"], json!(PER_CALL_TASK_ID));
    assert_eq!(lines[1]["client_task_id"], json!(TASK_ID));
    assert_eq!(lines[2]["task_id"], json!(PER_CALL_TASK_ID));
    assert_eq!(lines[3]["task_id"], json!(PER_CALL_TASK_ID));
    Ok(())
}

fn assert_repeat_request_returns_cached_receipt() -> Result<(), TestError> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join(RECORDINGS_DIR);
    let coordinator = coordinator(&root, mock_clock(2, 30));
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let session_id = started.session_id.clone();
    let mut client = RecordedActionClient::new(Some(TASK_ID.to_owned()));
    let reply = json!({"ok": true, "apps": []});

    // Act: the first request records one action and caches the receipt.
    let ticket = coordinator
        .record_action_begin("req-repeat", &client, "list_apps", None)?
        .ok_or_else(|| std::io::Error::other("the action must be accepted"))?;
    coordinator.record_action_started(&ticket)?;
    coordinator.record_action_finish(&ticket, ActionOutcome::Ok)?;
    client.cache_receipt("req-repeat", Some(TASK_ID), reply.clone());
    let journal_path = root.join(&session_id).join(FILENAME);
    let before = read_journal_lines(&journal_path)?;
    let cached = client
        .cached_receipt("req-repeat")
        .map(|receipt| receipt.value.clone());
    let after = read_journal_lines(&journal_path)?;
    coordinator.stop(&session_id)?;

    // Assert: the cached receipt serves the repeat without a second journal row.
    assert_eq!(cached, Some(reply));
    assert_eq!(before.len(), 4);
    assert_eq!(after.len(), 4);
    let recorded: Vec<Value> = after
        .iter()
        .filter(|line| line["action_id"] == json!("req-repeat"))
        .cloned()
        .collect();
    assert_eq!(recorded.len(), 3);
    assert_eq!(client.cached_receipt("missing"), None);
    Ok(())
}

fn assert_expected_session_mismatch_dropped() -> Result<(), TestError> {
    // Arrange
    let mut client = RecordedActionClient::new(Some(TASK_ID.to_owned()));

    // Act
    let mismatched = client.accept_expected_session(SESSION_ID_A, Some(SESSION_ID_B));
    let matched = client.accept_expected_session(SESSION_ID_A, Some(SESSION_ID_A));
    let unspecified = client.accept_expected_session(SESSION_ID_A, None);

    // Assert
    assert!(!mismatched);
    assert_eq!(client.suppressed_event_count(), 1);
    assert!(matched);
    assert!(unspecified);
    assert_eq!(client.suppressed_event_count(), 1);
    Ok(())
}

#[test]
fn rec18_task_attribution() -> Result<(), TestError> {
    assert_hello_rejects_non_uuid_task_id_and_closes()?;
    assert_hello_task_id_binds_connection_and_calls()?;
    assert_per_call_context_attributes_tool_call()?;
    assert_repeat_request_returns_cached_receipt()?;
    assert_expected_session_mismatch_dropped()?;
    Ok(())
}

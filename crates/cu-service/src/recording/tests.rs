// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the recording coordinator consent gate, session lock and
//! status state machine (RT75).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use cu_core::access::{SETTINGS_FILE, SETTINGS_VERSION};
use cu_core::clock::MockClock;
use cu_core::error::RecordingError;
use cu_core::paths::{FILE_MODE, ROOT_MODE};
use cu_core::record::attribution::RecordedActionClient;
use cu_core::record::event::RecordingEndReason;
use cu_core::record::journal::{ActionOutcome, DropReason, FILENAME, JournalCaps};
use cu_core::record::session::{
    CONSENT_SOURCE_ADMIN, END_REASON_INTERRUPTED, END_REASON_STOPPED, SESSION_LOCK_FILE,
    SESSION_META_FILE, SessionMeta,
};
use cu_core::record::{ConsentDecision, RECORDINGS_DIR};
use serde_json::{Value, json};

use super::{
    DiscardReply, RecordingCoordinator, RecordingHook, RecordingState, StartReply, StatusReply,
    StopReply, clock_ms, populate_session, recording_limit, state_settings_path,
};
use crate::lifecycle::LifecycleHook;

fn mock_clock(times: usize, millis: u64) -> MockClock {
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(times)
        .returning(move || Duration::from_millis(millis));
    clock
}

fn root_path(temp: &tempfile::TempDir) -> std::path::PathBuf {
    temp.path().join(RECORDINGS_DIR)
}

fn coordinator(root: &Path, clock: MockClock) -> RecordingCoordinator {
    RecordingCoordinator::new(root.to_path_buf(), Arc::new(clock))
}

fn started_session(reply: &StartReply) -> String {
    reply.session_id.clone()
}

fn shared_clock(now_ms: &Arc<AtomicU64>, times: usize) -> MockClock {
    let now = Arc::clone(now_ms);
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(times)
        .returning(move || Duration::from_millis(now.load(Ordering::SeqCst)));
    clock
}

fn write_settings(
    temp: &tempfile::TempDir,
    body: &Value,
) -> Result<(), Box<dyn std::error::Error>> {
    fs::write(temp.path().join(SETTINGS_FILE), serde_json::to_vec(body)?)?;
    Ok(())
}

#[test]
fn test_recording_state_as_str_covers_variants() {
    // Act
    let idle = RecordingState::Idle.as_str();
    let recording = RecordingState::Recording.as_str();

    // Assert
    assert_eq!(idle, "idle");
    assert_eq!(recording, "recording");
}

#[test]
fn test_recording_new_reports_idle_status() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let coordinator = coordinator(&root_path(&temp), mock_clock(0, 0));

    // Act
    let status = coordinator.status();

    // Assert
    assert_eq!(
        status,
        StatusReply {
            state: RecordingState::Idle,
            session_id: None,
            started_at_ms: None,
            end_reason: None,
        }
    );
    Ok(())
}

#[test]
fn test_recording_start_consent_denied_returns_consent_required()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    fs::create_dir_all(&root)?;
    let coordinator = coordinator(&root, mock_clock(0, 0));

    // Act
    let result = coordinator.start(ConsentDecision::Denied, false);
    let status = coordinator.status();

    // Assert
    assert_eq!(result, Err(RecordingError::ConsentRequired));
    assert_eq!(fs::read_dir(&root)?.count(), 0);
    assert_eq!(status.state, RecordingState::Idle);
    Ok(())
}

#[test]
fn test_recording_start_granted_writes_meta_and_reports_recording()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(2, 1234));

    // Act
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let status = coordinator.status();

    // Assert
    assert_eq!(
        started,
        StartReply {
            session_id: started.session_id.clone(),
            started_at_ms: 1234,
        }
    );
    assert!(cu_core::uds::is_uuid(&started.session_id));
    let directory = root.join(started_session(&started));
    assert_eq!(
        fs::metadata(&directory)?.permissions().mode() & 0o777,
        ROOT_MODE
    );
    let meta_path = directory.join(SESSION_META_FILE);
    let meta: Value = serde_json::from_slice(&fs::read(&meta_path)?)?;
    assert_eq!(
        meta,
        json!({
            "id": started.session_id,
            "started_at_ms": 1234,
            "events_path": "events.jsonl",
            "suppressed_event_count": 0,
            "suppressed_event_counts": {},
            "task_only": false,
            "consent_source": "admin",
        })
    );
    assert_eq!(
        fs::metadata(&meta_path)?.permissions().mode() & 0o777,
        FILE_MODE
    );
    assert!(directory.join(SESSION_LOCK_FILE).exists());
    assert_eq!(
        status,
        StatusReply {
            state: RecordingState::Recording,
            session_id: Some(started_session(&started)),
            started_at_ms: Some(1234),
            end_reason: None,
        }
    );
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_start_task_only_writes_meta_flag() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(1, 42));

    // Act
    let started = coordinator.start(ConsentDecision::Granted, true)?;

    // Assert
    let meta: Value = serde_json::from_slice(&fs::read(
        root.join(started_session(&started)).join(SESSION_META_FILE),
    )?)?;
    assert_eq!(meta["task_only"], json!(true));
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_start_while_live_returns_session_busy() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(2, 55));
    let first = coordinator.start(ConsentDecision::Granted, false)?;

    // Act
    let second = coordinator.start(ConsentDecision::Granted, false);
    let status = coordinator.status();

    // Assert
    assert_eq!(second, Err(RecordingError::SessionBusy));
    assert_eq!(fs::read_dir(&root)?.count(), 1);
    assert_eq!(status.session_id, Some(started_session(&first)));
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_start_root_is_file_returns_write_failure()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    fs::write(&root, b"x")?;
    let coordinator = coordinator(&root, mock_clock(0, 0));

    // Act
    let result = coordinator.start(ConsentDecision::Granted, false);

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    assert_eq!(coordinator.status().state, RecordingState::Idle);
    fs::remove_file(&root)?;
    Ok(())
}

#[test]
fn test_recording_populate_session_lock_held_returns_session_busy()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let directory = temp.path().join("s1");
    fs::create_dir_all(&directory)?;
    fs::write(directory.join(SESSION_LOCK_FILE), b"")?;
    let clock = mock_clock(0, 0);

    // Act
    let result = populate_session(&directory, "s1", false, &clock);

    // Assert
    assert_eq!(result, Err(RecordingError::SessionBusy));
    Ok(())
}

#[test]
fn test_recording_populate_session_missing_directory_returns_write_failure()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let directory = temp.path().join("missing");
    let clock = mock_clock(0, 0);

    // Act
    let result = populate_session(&directory, "s1", false, &clock);

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    Ok(())
}

#[test]
fn test_recording_populate_session_meta_write_failure_returns_write_failure()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let directory = temp.path().join("s1");
    fs::create_dir_all(directory.join(SESSION_META_FILE))?;
    let clock = mock_clock(1, 7);

    // Act
    let result = populate_session(&directory, "s1", false, &clock);

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    assert!(!directory.join(SESSION_LOCK_FILE).exists());
    Ok(())
}

#[test]
fn test_recording_clock_ms_saturates_on_overflow() {
    // Arrange
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_secs(u64::MAX));

    // Act
    let millis = clock_ms(&clock);

    // Assert
    assert_eq!(millis, u64::MAX);
}

#[test]
fn test_recording_stop_without_session_returns_invalid_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let coordinator = coordinator(&root_path(&temp), mock_clock(0, 0));

    // Act
    let result = coordinator.stop("missing");

    // Assert
    assert_eq!(result, Err(RecordingError::InvalidSession));
    Ok(())
}

#[test]
fn test_recording_stop_mismatched_session_keeps_live() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(2, 100));
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act
    let result = coordinator.stop("other-session");
    let status = coordinator.status();

    // Assert
    assert_eq!(result, Err(RecordingError::InvalidSession));
    assert_eq!(status.session_id, Some(started_session(&started)));
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_stop_traversal_returns_traversal() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let coordinator = coordinator(&root_path(&temp), mock_clock(0, 0));

    // Act
    let result = coordinator.stop("../escape");

    // Assert
    assert_eq!(result, Err(RecordingError::Traversal));
    Ok(())
}

#[test]
fn test_recording_stop_live_session_returns_summary_and_idle()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(2, 200));
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act
    let stopped = coordinator.stop(&started.session_id)?;
    let status = coordinator.status();
    let again = coordinator.stop(&started.session_id);

    // Assert
    assert_eq!(
        stopped,
        StopReply {
            session_id: started.session_id.clone(),
            started_at_ms: 200,
            ended_at_ms: 200,
        }
    );
    assert_eq!(status.state, RecordingState::Idle);
    assert_eq!(status.session_id, None);
    assert_eq!(again, Err(RecordingError::InvalidSession));
    let directory = root.join(&started.session_id);
    assert!(!directory.join(SESSION_LOCK_FILE).exists());
    assert!(directory.join(SESSION_META_FILE).exists());
    let meta: SessionMeta = serde_json::from_slice(&fs::read(directory.join(SESSION_META_FILE))?)?;
    assert_eq!(meta.ended_at_ms, Some(200));
    assert_eq!(meta.end_reason.as_deref(), Some(END_REASON_STOPPED));
    assert_eq!(meta.events_path, "events.jsonl");
    assert_eq!(meta.consent_source, "admin");
    assert!(meta.is_complete());
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_discard_without_session_returns_invalid_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let coordinator = coordinator(&root_path(&temp), mock_clock(0, 0));

    // Act
    let result = coordinator.discard("missing", true);

    // Assert
    assert_eq!(result, Err(RecordingError::InvalidSession));
    Ok(())
}

#[test]
fn test_recording_discard_without_confirmation_keeps_live_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(2, 250));
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act
    let refused = coordinator.discard(&started.session_id, false);
    let status = coordinator.status();
    let kept = root.join(&started.session_id).exists();

    // Assert
    assert_eq!(refused, Err(RecordingError::InvalidSession));
    assert_eq!(status.state, RecordingState::Recording);
    assert_eq!(status.session_id, Some(started.session_id.clone()));
    assert!(kept);
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_discard_mismatched_session_keeps_live() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(2, 300));
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act
    let result = coordinator.discard("other-session", true);
    let status = coordinator.status();

    // Assert
    assert_eq!(result, Err(RecordingError::InvalidSession));
    assert_eq!(status.session_id, Some(started_session(&started)));
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_discard_traversal_returns_traversal() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let coordinator = coordinator(&root_path(&temp), mock_clock(0, 0));

    // Act
    let result = coordinator.discard("../escape", true);

    // Assert
    assert_eq!(result, Err(RecordingError::Traversal));
    Ok(())
}

#[test]
fn test_recording_discard_live_session_removes_directory() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(1, 400));
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act
    let discarded = coordinator.discard(&started.session_id, true);
    let status = coordinator.status();

    // Assert
    assert_eq!(
        discarded,
        Ok(DiscardReply {
            session_id: started.session_id.clone(),
        })
    );
    assert_eq!(status.state, RecordingState::Idle);
    assert!(!root.join(&started.session_id).exists());
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_discard_missing_directory_returns_ok() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(1, 500));
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    fs::remove_dir_all(root.join(&started.session_id))?;

    // Act
    let discarded = coordinator.discard(&started.session_id, true);

    // Assert
    assert_eq!(
        discarded,
        Ok(DiscardReply {
            session_id: started.session_id,
        })
    );
    drop(coordinator);
    Ok(())
}

#[test]
fn test_recording_stop_finalise_failure_keeps_live_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(3, 210));
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    fs::remove_file(root.join(&started.session_id).join(SESSION_META_FILE))?;

    // Act
    let result = coordinator.stop(&started.session_id);
    let status = coordinator.status();

    // Assert
    assert_eq!(result, Err(RecordingError::InvalidSession));
    assert_eq!(status.state, RecordingState::Recording);
    assert_eq!(status.session_id, Some(started.session_id.clone()));
    assert!(
        root.join(&started.session_id)
            .join(SESSION_LOCK_FILE)
            .exists()
    );
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

fn seed_unfinished(root: &Path, session_id: &str) -> Result<(), Box<dyn std::error::Error>> {
    let directory = root.join(session_id);
    fs::create_dir_all(&directory)?;
    SessionMeta::started(session_id, 10, false, CONSENT_SOURCE_ADMIN)
        .write_to(&directory.join(SESSION_META_FILE))?;
    Ok(())
}

#[test]
fn test_recording_recover_interrupted_marks_unfinished() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    seed_unfinished(&root, "s1")?;
    let coordinator = coordinator(&root, mock_clock(0, 0));

    // Act
    let recovered = coordinator.recover_interrupted_sessions(false)?;
    let again = coordinator.recover_interrupted_sessions(false)?;

    // Assert
    assert_eq!(recovered.first().map(|meta| meta.id.as_str()), Some("s1"));
    let stored: SessionMeta =
        serde_json::from_slice(&fs::read(root.join("s1").join(SESSION_META_FILE))?)?;
    assert_eq!(stored.end_reason.as_deref(), Some(END_REASON_INTERRUPTED));
    assert_eq!(stored.ended_at_ms, None);
    assert!(!stored.is_complete());
    assert_eq!(again.len(), 0);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_hook_startup_recovers_and_shutdown_finalises_once()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    seed_unfinished(&root, "seeded")?;
    let coordinator = coordinator(&root, mock_clock(2, 700));
    let mut hook = RecordingHook::new(coordinator.clone());

    // Act: startup recovery, then a live session and two shutdown deliveries.
    hook.on_startup();
    let shared = hook
        .recording_coordinator()
        .map(|shared| shared.status().state);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    hook.on_shutdown();
    hook.on_shutdown();

    // Assert: the seeded record is interrupted and the live session is finalised once.
    let seeded: SessionMeta =
        serde_json::from_slice(&fs::read(root.join("seeded").join(SESSION_META_FILE))?)?;
    assert_eq!(seeded.end_reason.as_deref(), Some(END_REASON_INTERRUPTED));
    assert_eq!(shared, Some(RecordingState::Idle));
    assert_eq!(coordinator.status().state, RecordingState::Idle);
    let live: SessionMeta = serde_json::from_slice(&fs::read(
        root.join(&started.session_id).join(SESSION_META_FILE),
    )?)?;
    assert_eq!(live.ended_at_ms, Some(700));
    assert_eq!(live.end_reason.as_deref(), Some(END_REASON_INTERRUPTED));
    assert!(live.is_complete());
    Ok(())
}

#[test]
fn test_recording_hook_shutdown_without_live_session_is_noop()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let coordinator = coordinator(&root_path(&temp), mock_clock(0, 0));
    let mut hook = RecordingHook::new(coordinator.clone());

    // Act
    hook.on_shutdown();

    // Assert
    assert_eq!(coordinator.status().state, RecordingState::Idle);
    Ok(())
}

#[test]
fn test_recording_hook_shutdown_finalise_failure_clears_live_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(2, 800));
    let mut hook = RecordingHook::new(coordinator.clone());
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    fs::remove_file(root.join(&started.session_id).join(SESSION_META_FILE))?;

    // Act
    hook.on_shutdown();
    hook.on_shutdown();

    // Assert
    assert_eq!(coordinator.status().state, RecordingState::Idle);
    assert!(
        !root
            .join(&started.session_id)
            .join(SESSION_LOCK_FILE)
            .exists()
    );
    Ok(())
}

#[test]
fn test_recording_debug_names_coordinator_and_root() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(0, 0));

    // Act
    let text = format!("{coordinator:?}");

    // Assert
    assert_eq!(
        text,
        format!("RecordingCoordinator {{ root: {:?}, .. }}", root)
    );
    Ok(())
}

#[test]
fn test_recording_state_settings_path_uses_recordings_parent() {
    // Act
    let path = state_settings_path(Path::new("/tmp/state/recordings"));
    let bare = state_settings_path(Path::new("recordings"));

    // Assert
    assert_eq!(path, Some(PathBuf::from("/tmp/state/settings.json")));
    assert_eq!(bare, None);
}

#[test]
fn test_recording_limit_defaults_when_path_absent_or_file_missing()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let missing = temp.path().join(SETTINGS_FILE);

    // Act
    let no_path = recording_limit(None);
    let absent = recording_limit(Some(&missing));

    // Assert
    assert_eq!(no_path, Duration::from_secs(1800));
    assert_eq!(absent, Duration::from_secs(1800));
    Ok(())
}

#[test]
fn test_recording_limit_malformed_settings_falls_back_to_1800()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let path = temp.path().join(SETTINGS_FILE);
    fs::write(&path, b"not json")?;

    // Act
    let limit = recording_limit(Some(&path));

    // Assert
    assert_eq!(limit, Duration::from_secs(1800));
    Ok(())
}

#[test]
fn test_recording_limit_reads_recording_limit_s() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let path = temp.path().join(SETTINGS_FILE);
    write_settings(
        &temp,
        &json!({"version": SETTINGS_VERSION, "recording_limit_s": 60}),
    )?;

    // Act
    let limit = recording_limit(Some(&path));

    // Assert
    assert_eq!(limit, Duration::from_secs(60));
    Ok(())
}

#[test]
fn test_recording_status_expires_at_default_limit_once() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let now_ms = Arc::new(AtomicU64::new(0));
    let coordinator = coordinator(&root, shared_clock(&now_ms, 3));
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act
    now_ms.store(1_799_999, Ordering::SeqCst);
    let before = coordinator.status();
    now_ms.store(1_800_000, Ordering::SeqCst);
    let expired = coordinator.status();
    now_ms.store(1_900_000, Ordering::SeqCst);
    let after = coordinator.status();

    // Assert
    assert_eq!(before.state, RecordingState::Recording);
    assert_eq!(expired.state, RecordingState::Idle);
    assert_eq!(
        expired.end_reason.as_deref(),
        Some(RecordingEndReason::MaxDuration.as_str())
    );
    assert_eq!(after.state, RecordingState::Idle);
    assert_eq!(after.end_reason, None);
    let meta: SessionMeta = serde_json::from_slice(&fs::read(
        root.join(&started.session_id).join(SESSION_META_FILE),
    )?)?;
    assert_eq!(meta.ended_at_ms, Some(1_800_000));
    assert_eq!(
        meta.end_reason.as_deref(),
        Some(RecordingEndReason::MaxDuration.as_str())
    );
    assert!(meta.is_complete());
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_status_honours_shortened_settings_limit() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    write_settings(
        &temp,
        &json!({"version": SETTINGS_VERSION, "recording_limit_s": 60}),
    )?;
    let now_ms = Arc::new(AtomicU64::new(0));
    let coordinator = coordinator(&root, shared_clock(&now_ms, 3));
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act
    now_ms.store(59_999, Ordering::SeqCst);
    let before = coordinator.status();
    now_ms.store(60_000, Ordering::SeqCst);
    let expired = coordinator.status();

    // Assert
    assert_eq!(before.state, RecordingState::Recording);
    assert_eq!(expired.state, RecordingState::Idle);
    assert_eq!(
        expired.end_reason.as_deref(),
        Some(RecordingEndReason::MaxDuration.as_str())
    );
    let meta: SessionMeta = serde_json::from_slice(&fs::read(
        root.join(&started.session_id).join(SESSION_META_FILE),
    )?)?;
    assert_eq!(meta.ended_at_ms, Some(60_000));
    assert_eq!(
        meta.end_reason.as_deref(),
        Some(RecordingEndReason::MaxDuration.as_str())
    );
    assert!(meta.is_complete());
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_status_limit_finalise_failure_clears_live_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let now_ms = Arc::new(AtomicU64::new(0));
    let coordinator = coordinator(&root, shared_clock(&now_ms, 2));
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    fs::remove_file(root.join(&started.session_id).join(SESSION_META_FILE))?;

    // Act
    now_ms.store(1_800_000, Ordering::SeqCst);
    let expired = coordinator.status();

    // Assert
    assert_eq!(expired.state, RecordingState::Idle);
    assert_eq!(expired.end_reason, None);
    assert!(
        !root
            .join(&started.session_id)
            .join(SESSION_LOCK_FILE)
            .exists()
    );
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_discard_cancels_limit_timer() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let now_ms = Arc::new(AtomicU64::new(0));
    let coordinator = coordinator(&root, shared_clock(&now_ms, 1));
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act
    coordinator.discard(&started.session_id, true)?;
    now_ms.store(1_800_000, Ordering::SeqCst);
    let status = coordinator.status();

    // Assert
    assert_eq!(status.state, RecordingState::Idle);
    assert_eq!(status.end_reason, None);
    assert!(!root.join(&started.session_id).exists());
    Ok(())
}

#[test]
fn test_recording_shutdown_cancels_limit_timer() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let now_ms = Arc::new(AtomicU64::new(0));
    let coordinator = coordinator(&root, shared_clock(&now_ms, 2));
    let mut hook = RecordingHook::new(coordinator.clone());
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act
    hook.on_shutdown();
    now_ms.store(1_800_000, Ordering::SeqCst);
    let status = coordinator.status();

    // Assert
    assert_eq!(status.state, RecordingState::Idle);
    assert_eq!(status.end_reason, None);
    let meta: SessionMeta = serde_json::from_slice(&fs::read(
        root.join(&started.session_id).join(SESSION_META_FILE),
    )?)?;
    assert_eq!(meta.ended_at_ms, Some(0));
    assert_eq!(meta.end_reason.as_deref(), Some(END_REASON_INTERRUPTED));
    Ok(())
}

const JOURNAL_TASK: &str = "44444444-4444-4444-8444-444444444444";

fn read_journal(directory: &Path) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    let text = fs::read_to_string(directory.join(FILENAME))?;
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| -> Result<Value, Box<dyn std::error::Error>> {
            Ok(serde_json::from_str(line)?)
        })
        .collect()
}

#[test]
fn test_recording_start_creates_actions_journal_with_session_begin()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(1, 42));

    // Act
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let lines = read_journal(&root.join(&started.session_id))?;

    // Assert
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["phase"], json!("session_begin"));
    assert_eq!(lines[0]["session_id"], json!(started.session_id));
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_record_action_after_stop_is_noop() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(2, 10));
    let client = RecordedActionClient::new(Some(JOURNAL_TASK.to_owned()));
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let ticket = coordinator
        .record_action_begin("action-1", &client, "list_apps", None)?
        .ok_or_else(|| std::io::Error::other("ticket"))?;
    coordinator.stop(&started.session_id)?;

    // Act
    let after_stop_ticket =
        coordinator.record_action_begin("action-2", &client, "list_apps", None)?;
    let started_after_stop = coordinator.record_action_started(&ticket);
    let finished_after_stop = coordinator.record_action_finish(&ticket, ActionOutcome::Ok);

    // Assert
    assert_eq!(after_stop_ticket, None);
    assert_eq!(started_after_stop, Ok(()));
    assert_eq!(finished_after_stop, Ok(()));
    assert_eq!(
        coordinator.journal_dropped_count(DropReason::PendingActions),
        0
    );
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_record_action_writes_phases_and_stop_writes_session_end()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(2, 30));
    let client = RecordedActionClient::new(Some(JOURNAL_TASK.to_owned()));
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act
    let ticket = coordinator
        .record_action_begin("action-1", &client, "list_apps", None)?
        .ok_or_else(|| std::io::Error::other("ticket"))?;
    coordinator.record_action_started(&ticket)?;
    coordinator.record_action_finish(&ticket, ActionOutcome::Ok)?;
    coordinator.stop(&started.session_id)?;
    let lines = read_journal(&root.join(&started.session_id))?;
    let phases: Vec<&str> = lines
        .iter()
        .filter_map(|line| line["phase"].as_str())
        .collect();

    // Assert
    assert_eq!(
        phases,
        vec![
            "session_begin",
            "accepted",
            "started",
            "finished",
            "session_end"
        ]
    );
    assert_eq!(lines[1]["task_id"], json!(JOURNAL_TASK));
    assert_eq!(lines[2]["task_id"], json!(JOURNAL_TASK));
    assert_eq!(lines[3]["task_id"], json!(JOURNAL_TASK));
    assert_eq!(lines[3]["outcome"], json!("ok"));
    assert_eq!(lines[4]["discard"], json!(false));
    assert_eq!(
        coordinator.journal_dropped_count(DropReason::PendingActions),
        0
    );
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_record_action_pending_cap_drops_and_counts()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let caps = JournalCaps {
        max_queued_items: 10,
        max_queued_bytes: 1_000_000,
        max_pending_actions: 1,
    };
    let coordinator =
        RecordingCoordinator::with_journal_caps(root.clone(), Arc::new(mock_clock(2, 40)), caps);
    let client = RecordedActionClient::new(Some(JOURNAL_TASK.to_owned()));
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act
    let first = coordinator.record_action_begin("action-1", &client, "list_apps", None)?;
    let second = coordinator.record_action_begin("action-2", &client, "list_apps", None)?;
    let dropped = coordinator.journal_dropped_count(DropReason::PendingActions);
    coordinator.stop(&started.session_id)?;

    // Assert
    assert_ne!(first, None);
    assert_eq!(second, None);
    assert_eq!(dropped, 1);
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_record_action_started_after_finish_returns_invalid_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(2, 50));
    let client = RecordedActionClient::new(None);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let ticket = coordinator
        .record_action_begin("action-1", &client, "list_apps", None)?
        .ok_or_else(|| std::io::Error::other("ticket"))?;
    coordinator.record_action_finish(&ticket, ActionOutcome::Ok)?;

    // Act
    let result = coordinator.record_action_started(&ticket);
    coordinator.stop(&started.session_id)?;

    // Assert
    assert_eq!(result, Err(RecordingError::InvalidSession));
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_discard_removes_actions_journal() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(1, 60));
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act
    coordinator.discard(&started.session_id, true)?;

    // Assert
    assert!(!root.join(&started.session_id).join(FILENAME).exists());
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

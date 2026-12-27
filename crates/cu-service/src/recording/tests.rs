// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the recording coordinator consent gate, session lock and
//! status state machine (RT75).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::access::{SETTINGS_FILE, SETTINGS_VERSION};
use cu_core::clock::MockClock;
use cu_core::error::RecordingError;
use cu_core::paths::{FILE_MODE, ROOT_MODE};
use cu_core::platform::{Capture, MockCapture};
use cu_core::record::attribution::RecordedActionClient;
use cu_core::record::event::{
    EventApp, EventKind, EventSource, EventWindow, RecordedEvent, RecordingEndReason,
    TargetIdentity,
};
use cu_core::record::journal::{ActionOutcome, DropReason, FILENAME, JournalCaps};
use cu_core::record::redact::Redactor;
use cu_core::record::secure_input::{MockSecureInputProbe, SecureInputProbe};
use cu_core::record::session::{
    CONSENT_SOURCE_ADMIN, END_REASON_INTERRUPTED, END_REASON_STOPPED, EVENTS_FILE,
    SESSION_LOCK_FILE, SESSION_META_FILE, SessionMeta,
};
use cu_core::record::source::{EventSink, MockRecordingSource, SourceError};
use cu_core::record::store::JSONLStore;
use cu_core::record::{ConsentDecision, RECORDINGS_DIR};
use cu_core::screenshot::{CaptureError, CaptureMode, CaptureResult, ScreenshotRequest};
use cu_core::uds::frame::MAX_BODY;
use cu_core::update::fake::FakeLeasePlatform;
use cu_core::update::fence::{ACTIVITY_LEASE_FILE, LEASE_DIR, LeaseError, RecordingActivityLease};
use serde_json::{Value, json};

use super::{
    DiscardReply, PREVIEW_MAX_FRAME_BYTES, PreviewTimer, RecordingCoordinator, RecordingHook,
    RecordingPipelineOptions, RecordingState, StartReply, StatusReply, StopReply,
    bounded_preview_frame, clock_ms, populate_session, preview_request, recording_lease_error,
    recording_limit, state_settings_path,
};
use crate::admin::{PreviewReply, PreviewState, PreviewStore};
use crate::lifecycle::LifecycleHook;

type PendingExpire = Box<dyn FnOnce() + Send>;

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

fn recording_lease_path(state_dir: &Path) -> PathBuf {
    state_dir.join(LEASE_DIR).join(ACTIVITY_LEASE_FILE)
}

fn maintenance_lease_path(state_dir: &Path) -> PathBuf {
    state_dir.join(LEASE_DIR).join(ACTIVITY_LEASE_FILE)
}

fn lease_platform(pid: u32) -> FakeLeasePlatform {
    FakeLeasePlatform::new(pid, cu_macos::lease::current_uid()).with_alive(pid)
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

fn capture_result(image_data: Vec<u8>) -> CaptureResult {
    CaptureResult {
        image_data,
        pixel_width: 1,
        pixel_height: 1,
        sampled_rect_in_window: None,
        is_blank: false,
        frame_readiness_failure: None,
    }
}

fn display_request() -> ScreenshotRequest {
    ScreenshotRequest {
        mode: CaptureMode::Display,
        ..ScreenshotRequest::default()
    }
}

fn pending_preview_timer() -> (PreviewTimer, Arc<Mutex<Option<PendingExpire>>>) {
    let pending: Arc<Mutex<Option<PendingExpire>>> = Arc::new(Mutex::new(None));
    let slot = Arc::clone(&pending);
    let timer: PreviewTimer = Arc::new(move |_duration, fire| {
        *slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(fire);
        Box::new(())
    });
    (timer, pending)
}

fn take_pending(
    pending: &Arc<Mutex<Option<PendingExpire>>>,
) -> Result<PendingExpire, Box<dyn std::error::Error>> {
    pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
        .ok_or_else(|| std::io::Error::other("the timer was not armed").into())
}

fn preview_coordinator(
    root: &Path,
    clock: MockClock,
    preview: &PreviewStore,
    capture: Arc<dyn Capture + Send + Sync>,
    timer: PreviewTimer,
) -> RecordingCoordinator {
    let options = RecordingPipelineOptions::new()
        .with_preview(preview.clone())
        .with_capture(capture);
    RecordingCoordinator::with_pipeline(root.to_path_buf(), Arc::new(clock), options)
        .with_preview_timer(timer)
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
            "startedAtMs": 1234,
            "eventsPath": "events.jsonl",
            "suppressedEventCount": 0,
            "suppressedEventCounts": {},
            "taskOnly": false,
            "consentSource": "admin",
        })
    );
    assert_eq!(
        fs::metadata(&meta_path)?.permissions().mode() & 0o777,
        FILE_MODE
    );
    assert!(directory.join(SESSION_LOCK_FILE).exists());
    assert!(directory.join(EVENTS_FILE).exists());
    assert_eq!(
        fs::metadata(directory.join(EVENTS_FILE))?
            .permissions()
            .mode()
            & 0o777,
        FILE_MODE
    );
    assert_eq!(fs::metadata(directory.join(EVENTS_FILE))?.len(), 0);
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
    assert_eq!(meta["taskOnly"], json!(true));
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
fn test_recording_start_creates_recording_lease_and_stop_releases()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(2, 1234));
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let lease_dir = temp.path().join(LEASE_DIR);
    let lease_path = recording_lease_path(temp.path());
    assert_eq!(
        fs::metadata(&lease_dir)?.permissions().mode() & 0o777,
        ROOT_MODE
    );
    assert_eq!(
        fs::metadata(&lease_path)?.permissions().mode() & 0o777,
        FILE_MODE
    );
    let owner: Value = serde_json::from_slice(&fs::read(&lease_path)?)?;
    assert_eq!(owner["pid"], json!(std::process::id()));
    assert_eq!(owner["uid"], json!(cu_macos::lease::current_uid()));
    assert!(owner["startedAt"].as_f64().is_some());
    coordinator.stop(&started.session_id)?;
    assert!(!lease_path.exists());
    drop(coordinator);
    Ok(())
}

#[test]
fn test_recording_discard_releases_recording_lease() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(1, 400));
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let lease_path = recording_lease_path(temp.path());
    assert!(lease_path.is_file());
    coordinator.discard(&started.session_id, true)?;
    assert!(!lease_path.exists());
    drop(coordinator);
    Ok(())
}

#[test]
fn test_recording_limit_expiry_releases_recording_lease() -> Result<(), Box<dyn std::error::Error>>
{
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let now_ms = Arc::new(AtomicU64::new(0));
    let coordinator = coordinator(&root, shared_clock(&now_ms, 2));
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let lease_path = recording_lease_path(temp.path());
    assert!(lease_path.is_file());
    now_ms.store(1_800_000, Ordering::SeqCst);
    let status = coordinator.status();
    assert_eq!(status.state, RecordingState::Idle);
    assert_eq!(status.session_id, None);
    assert!(!lease_path.exists());
    assert_eq!(
        coordinator.stop(&started.session_id),
        Err(RecordingError::InvalidSession)
    );
    drop(coordinator);
    Ok(())
}

#[test]
fn test_recording_shutdown_releases_recording_lease() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let coordinator = coordinator(&root, mock_clock(2, 700));
    let mut hook = RecordingHook::new(coordinator.clone());
    let _started = coordinator.start(ConsentDecision::Granted, false)?;
    let lease_path = recording_lease_path(temp.path());
    assert!(lease_path.is_file());
    hook.on_shutdown();
    assert_eq!(coordinator.status().state, RecordingState::Idle);
    assert!(!lease_path.exists());
    drop(coordinator);
    Ok(())
}

#[test]
fn test_recording_start_source_failure_releases_recording_lease()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let mut source = MockRecordingSource::new();
    source
        .expect_arm()
        .with(mockall::predicate::always())
        .times(1)
        .returning(|_sink| {});
    source
        .expect_start()
        .times(1)
        .returning(|| Err(SourceError::Unavailable));
    let options = RecordingPipelineOptions::new().with_source(Box::new(source));
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(1, 0)), options);
    let result = coordinator.start(ConsentDecision::Granted, false);
    assert_eq!(result, Err(RecordingError::WriteFailure));
    assert!(!recording_lease_path(temp.path()).exists());
    assert_eq!(coordinator.status().state, RecordingState::Idle);
    drop(coordinator);
    Ok(())
}

#[test]
fn test_recording_start_with_live_maintenance_lease_returns_session_busy()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let pid = std::process::id();
    let platform = lease_platform(pid);
    let maintenance = RecordingActivityLease::acquire_maintenance(temp.path(), &platform)?;
    let coordinator = coordinator(&root, mock_clock(0, 0));
    let result = coordinator.start(ConsentDecision::Granted, false);
    assert_eq!(result, Err(RecordingError::SessionBusy));
    assert_eq!(coordinator.status().state, RecordingState::Idle);
    assert!(!root.exists());
    assert!(maintenance_lease_path(temp.path()).is_file());
    maintenance.release();
    assert!(!maintenance_lease_path(temp.path()).exists());
    drop(coordinator);
    Ok(())
}

#[test]
fn test_recording_start_with_live_recording_lease_returns_session_busy()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let platform = lease_platform(std::process::id());
    let recording = RecordingActivityLease::acquire_recording(temp.path(), &platform)?;
    let coordinator = coordinator(&root, mock_clock(0, 0));
    let result = coordinator.start(ConsentDecision::Granted, false);
    assert_eq!(result, Err(RecordingError::SessionBusy));
    assert_eq!(coordinator.status().state, RecordingState::Idle);
    assert!(!root.exists());
    recording.release();
    assert!(!recording_lease_path(temp.path()).exists());
    drop(coordinator);
    Ok(())
}

#[test]
fn test_recording_start_with_blocked_lease_dir_returns_write_failure()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    fs::write(temp.path().join(LEASE_DIR), b"not a directory")?;
    let coordinator = coordinator(&root, mock_clock(0, 0));
    let result = coordinator.start(ConsentDecision::Granted, false);
    assert_eq!(result, Err(RecordingError::WriteFailure));
    assert_eq!(coordinator.status().state, RecordingState::Idle);
    assert!(!root.exists());
    drop(coordinator);
    Ok(())
}

#[test]
fn test_recording_lease_state_dir_uses_root_when_not_named_recordings()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("sessions");
    let coordinator = coordinator(&root, mock_clock(2, 100));
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let lease_path = recording_lease_path(&root);
    assert!(lease_path.is_file());
    coordinator.stop(&started.session_id)?;
    assert!(!lease_path.exists());
    drop(coordinator);
    Ok(())
}

fn assert_recording_lease_error_matrix() {
    let cases = [
        (LeaseError::RecordingActive, RecordingError::SessionBusy),
        (LeaseError::MaintenanceActive, RecordingError::SessionBusy),
        (LeaseError::BlockedByRecording, RecordingError::SessionBusy),
        (LeaseError::BlockedByOperation, RecordingError::SessionBusy),
        (LeaseError::InvalidDescriptor, RecordingError::WriteFailure),
        (LeaseError::Io, RecordingError::WriteFailure),
    ];
    for (lease_error, expected) in cases {
        assert_eq!(recording_lease_error(lease_error), expected);
    }
}

#[test]
fn test_recording_lease_error_maps_to_recording_error() {
    assert_recording_lease_error_matrix();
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
fn test_recording_status_limit_finalise_failure_keeps_live_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let now_ms = Arc::new(AtomicU64::new(0));
    let coordinator = coordinator(&root, shared_clock(&now_ms, 3));
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let directory = root.join(&started.session_id);
    fs::remove_file(directory.join(SESSION_META_FILE))?;

    // Act
    now_ms.store(1_800_000, Ordering::SeqCst);
    let expired = coordinator.status();
    let lock_kept = directory.join(SESSION_LOCK_FILE).exists();
    SessionMeta::started(&started.session_id, 0, false, CONSENT_SOURCE_ADMIN)
        .write_to(&directory.join(SESSION_META_FILE))?;
    let stopped = coordinator.stop(&started.session_id)?;
    let meta: SessionMeta = serde_json::from_slice(&fs::read(directory.join(SESSION_META_FILE))?)?;

    // Assert
    assert_eq!(expired.state, RecordingState::Recording);
    assert_eq!(expired.session_id, Some(started.session_id.clone()));
    assert_eq!(expired.end_reason, None);
    assert!(lock_kept);
    assert_eq!(stopped.session_id, started.session_id);
    assert_eq!(meta.end_reason.as_deref(), Some(END_REASON_STOPPED));
    assert!(!directory.join(SESSION_LOCK_FILE).exists());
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

fn source_with_sink_slot() -> (MockRecordingSource, Arc<Mutex<Option<EventSink>>>) {
    let slot = Arc::new(Mutex::new(None));
    let mut source = MockRecordingSource::new();
    let arm_slot = Arc::clone(&slot);
    source
        .expect_arm()
        .with(mockall::predicate::always())
        .times(1)
        .returning(move |sink| {
            *arm_slot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(sink);
        });
    source.expect_start().times(1).returning(|| Ok(()));
    let stop_slot = Arc::clone(&slot);
    source.expect_stop().times(1).returning(move || {
        let sink = stop_slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        drop(sink);
    });
    (source, slot)
}

fn take_sink(
    slot: &Arc<Mutex<Option<EventSink>>>,
) -> Result<EventSink, Box<dyn std::error::Error>> {
    slot.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
        .ok_or_else(|| std::io::Error::other("the source was not armed with the sink").into())
}

fn pipeline_event(kind: EventKind, timestamp_ms: i64, bundle: &str) -> RecordedEvent {
    let mut event = RecordedEvent::new(kind, EventSource::EventTap, timestamp_ms);
    event.app = Some(EventApp {
        bundle_identifier: Some(bundle.to_owned()),
        name: None,
    });
    event.target = Some(TargetIdentity {
        pid: Some(7),
        ..TargetIdentity::default()
    });
    event
}

fn read_events(directory: &Path) -> Result<Vec<RecordedEvent>, Box<dyn std::error::Error>> {
    Ok(JSONLStore::new(directory.join(EVENTS_FILE)).read_all()?)
}

#[test]
fn test_recording_pipeline_event_sent_through_sink_lands_in_events_jsonl()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let options = RecordingPipelineOptions::new().with_source(Box::new(source));
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(3, 1234)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;
    let event = pipeline_event(EventKind::MouseClick, 5, "com.example.app");

    // Act
    let sent = sink.send(event);
    drop(sink);
    let stopped = coordinator.stop(&started.session_id)?;
    let events = read_events(&root.join(&started.session_id))?;

    // Assert
    assert_eq!(sent, Ok(()));
    assert_eq!(stopped.session_id, started.session_id);
    assert_eq!(events.len(), 1);
    assert_eq!(
        (
            events[0].kind,
            events[0].timestamp_ms,
            events[0]
                .app
                .as_ref()
                .and_then(|app| app.bundle_identifier.as_deref()),
        ),
        (EventKind::MouseClick, 1234, Some("com.example.app"))
    );
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_stamps_tap_and_ax_events_from_clock()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let options = RecordingPipelineOptions::new().with_source(Box::new(source));
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(4, 4321)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;
    let tap_event = pipeline_event(EventKind::MouseClick, 5, "com.example.app");
    let ax_event = pipeline_event(EventKind::SelectionChanged, 6, "com.example.app");

    // Act
    let first = sink.send(tap_event);
    let second = sink.send(ax_event);
    drop(sink);
    coordinator.stop(&started.session_id)?;
    let events = read_events(&root.join(&started.session_id))?;

    // Assert
    assert_eq!((first, second), (Ok(()), Ok(())));
    assert_eq!(
        events
            .iter()
            .map(|event| (event.kind, event.source, event.timestamp_ms))
            .collect::<Vec<_>>(),
        vec![
            (EventKind::MouseClick, EventSource::EventTap, 4321),
            (
                EventKind::SelectionChanged,
                EventSource::Accessibility,
                4321
            ),
        ]
    );
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_filter_suppressed_event_is_not_written_and_counted()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let options = RecordingPipelineOptions::new().with_source(Box::new(source));
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(4, 777)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;
    let excluded = pipeline_event(EventKind::MouseClick, 5, "com.apple.WindowManager");
    let recorded = pipeline_event(EventKind::KeyboardTextInput, 6, "com.example.app");

    // Act
    let first = sink.send(excluded);
    let second = sink.send(recorded);
    drop(sink);
    coordinator.stop(&started.session_id)?;
    let directory = root.join(&started.session_id);
    let events = read_events(&directory)?;
    let meta: SessionMeta = serde_json::from_slice(&fs::read(directory.join(SESSION_META_FILE))?)?;

    // Assert
    assert_eq!((first, second), (Ok(()), Ok(())));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, EventKind::KeyboardTextInput);
    assert_eq!(meta.suppressed_event_count, 1);
    assert_eq!(
        meta.suppressed_event_counts.get("application_excluded"),
        Some(&1)
    );
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_normalizer_suppression_is_counted()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let options = RecordingPipelineOptions::new().with_source(Box::new(source));
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(4, 888)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;
    let mut first_key = pipeline_event(EventKind::KeyDown, 5, "com.example.app");
    first_key.key = Some("a".to_owned());
    let mut second_key = pipeline_event(EventKind::KeyDown, 6, "com.example.app");
    second_key.key = Some("a".to_owned());

    // Act
    let first = sink.send(first_key);
    let second = sink.send(second_key);
    drop(sink);
    coordinator.stop(&started.session_id)?;
    let directory = root.join(&started.session_id);
    let events = read_events(&directory)?;
    let meta: SessionMeta = serde_json::from_slice(&fs::read(directory.join(SESSION_META_FILE))?)?;

    // Assert
    assert_eq!((first, second), (Ok(()), Ok(())));
    assert_eq!(events.len(), 1);
    assert_eq!(meta.suppressed_event_count, 1);
    assert_eq!(meta.suppressed_event_counts.get("repeated_key"), Some(&1));
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_secure_input_event_written_without_text()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let mut probe = MockSecureInputProbe::new();
    probe.expect_owner_pid().times(1).return_const(Some(7));
    let probe: Arc<dyn SecureInputProbe> = Arc::new(probe);
    let options = RecordingPipelineOptions::new()
        .with_source(Box::new(source))
        .with_secure_input_probe(probe);
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(3, 1000)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;
    let mut event = pipeline_event(EventKind::KeyboardTextInput, 5, "com.example.app");
    event.value = Some("hunter2".to_owned());
    event.key = Some("h".to_owned());

    // Act
    let sent = sink.send(event);
    drop(sink);
    coordinator.stop(&started.session_id)?;
    let directory = root.join(&started.session_id);
    let events = read_events(&directory)?;
    let raw = fs::read_to_string(directory.join(EVENTS_FILE))?;

    // Assert
    assert_eq!(sent, Ok(()));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].secure_input, Some(true));
    assert_eq!(events[0].value, None);
    assert_eq!(events[0].key, None);
    assert!(!raw.contains("hunter2"));
    assert!(raw.contains("\"secureInput\":true"));
    assert!(!raw.contains("\"text\""));
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_secure_probe_mismatch_strips_keyboard_text()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the secure field is owned by pid 99 while the tap event source is
    // pid 7, which is the production case for a CGEvent source pid.
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let mut probe = MockSecureInputProbe::new();
    probe.expect_owner_pid().times(1).return_const(Some(99));
    let probe: Arc<dyn SecureInputProbe> = Arc::new(probe);
    let options = RecordingPipelineOptions::new()
        .with_source(Box::new(source))
        .with_secure_input_probe(probe);
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(3, 1000)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;
    let mut event = pipeline_event(EventKind::KeyboardTextInput, 5, "com.example.app");
    event.value = Some("hello".to_owned());
    event.key = Some("h".to_owned());

    // Act
    let sent = sink.send(event);
    drop(sink);
    coordinator.stop(&started.session_id)?;
    let directory = root.join(&started.session_id);
    let events = read_events(&directory)?;
    let raw = fs::read_to_string(directory.join(EVENTS_FILE))?;

    // Assert
    assert_eq!(sent, Ok(()));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].secure_input, Some(true));
    assert_eq!(events[0].value, None);
    assert_eq!(events[0].key, None);
    assert!(!raw.contains("hello"));
    assert!(raw.contains("\"secureInput\":true"));
    assert!(!raw.contains("\"text\""));
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_secure_input_key_down_strips_text()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let mut probe = MockSecureInputProbe::new();
    probe.expect_owner_pid().times(1).return_const(Some(99));
    let probe: Arc<dyn SecureInputProbe> = Arc::new(probe);
    let options = RecordingPipelineOptions::new()
        .with_source(Box::new(source))
        .with_secure_input_probe(probe);
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(3, 1000)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;
    let key_down = pipeline_key_down(5, "z", Some("z"));

    // Act
    let sent = sink.send(key_down);
    drop(sink);
    coordinator.stop(&started.session_id)?;
    let directory = root.join(&started.session_id);
    let events = read_events(&directory)?;
    let raw = fs::read_to_string(directory.join(EVENTS_FILE))?;

    // Assert
    assert_eq!(sent, Ok(()));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, EventKind::KeyboardTextInput);
    assert_eq!(events[0].secure_input, Some(true));
    assert_eq!(events[0].value, None);
    assert!(raw.contains("\"secureInput\":true"));
    assert!(!raw.contains("\"text\""));
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_secure_probe_owner_none_preserves_keyboard_text()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let mut probe = MockSecureInputProbe::new();
    probe.expect_owner_pid().times(1).return_const(None);
    let probe: Arc<dyn SecureInputProbe> = Arc::new(probe);
    let options = RecordingPipelineOptions::new()
        .with_source(Box::new(source))
        .with_secure_input_probe(probe);
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(3, 1000)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;
    let mut event = pipeline_event(EventKind::KeyboardTextInput, 5, "com.example.app");
    event.value = Some("hello".to_owned());
    event.key = Some("h".to_owned());

    // Act
    let sent = sink.send(event);
    drop(sink);
    coordinator.stop(&started.session_id)?;
    let events = read_events(&root.join(&started.session_id))?;

    // Assert
    assert_eq!(sent, Ok(()));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].secure_input, None);
    assert_eq!(events[0].value.as_deref(), Some("hello"));
    assert_eq!(events[0].key.as_deref(), Some("h"));
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_secure_probe_stamps_event_without_target_pid()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let mut probe = MockSecureInputProbe::new();
    probe.expect_owner_pid().times(1).return_const(Some(99));
    let probe: Arc<dyn SecureInputProbe> = Arc::new(probe);
    let options = RecordingPipelineOptions::new()
        .with_source(Box::new(source))
        .with_secure_input_probe(probe);
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(3, 1000)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;
    let mut event = pipeline_event(EventKind::MouseClick, 5, "com.example.app");
    event.target = None;

    // Act
    let sent = sink.send(event);
    drop(sink);
    coordinator.stop(&started.session_id)?;
    let events = read_events(&root.join(&started.session_id))?;

    // Assert
    assert_eq!(sent, Ok(()));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].secure_input, Some(true));
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_private_browsing_window_is_suppressed()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the event carries the resolved browser bundle id and private
    // window title that the capture context resolver attaches.
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let options = RecordingPipelineOptions::new().with_source(Box::new(source));
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(3, 1000)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;
    let mut event = pipeline_event(EventKind::MouseClick, 5, "com.apple.Safari");
    event.window = Some(EventWindow {
        title: Some("Private Browsing".to_owned()),
        url: None,
    });

    // Act
    let sent = sink.send(event);
    drop(sink);
    coordinator.stop(&started.session_id)?;
    let directory = root.join(&started.session_id);
    let events = read_events(&directory)?;
    let meta: SessionMeta = serde_json::from_slice(&fs::read(directory.join(SESSION_META_FILE))?)?;

    // Assert
    assert_eq!(sent, Ok(()));
    assert_eq!(events.len(), 0);
    assert_eq!(meta.suppressed_event_count, 1);
    assert_eq!(
        meta.suppressed_event_counts
            .get("private_browsing_excluded"),
        Some(&1)
    );
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_redactor_redacts_text_on_write() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let options = RecordingPipelineOptions::new()
        .with_source(Box::new(source))
        .with_redactor(Redactor::new());
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(3, 1000)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;
    let mut event = pipeline_event(EventKind::KeyboardTextInput, 5, "com.example.app");
    event.value = Some("password=hunter2".to_owned());

    // Act
    let sent = sink.send(event);
    drop(sink);
    coordinator.stop(&started.session_id)?;
    let events = read_events(&root.join(&started.session_id))?;

    // Assert
    assert_eq!(sent, Ok(()));
    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].value.as_deref(),
        Some("password=[REDACTED_SECRET]")
    );
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_write_failure_keeps_running_and_counts()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let options = RecordingPipelineOptions::new().with_source(Box::new(source));
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(4, 1000)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let events_path = root.join(&started.session_id).join(EVENTS_FILE);
    fs::remove_file(&events_path)?;
    fs::create_dir(&events_path)?;
    let sink = take_sink(&slot)?;
    let first_event = pipeline_event(EventKind::MouseClick, 5, "com.example.app");
    let mut second_event = pipeline_event(EventKind::KeyDown, 6, "com.example.app");
    second_event.key = Some("a".to_owned());

    // Act
    let first = sink.send(first_event);
    let second = sink.send(second_event);
    drop(sink);
    let stopped = coordinator.stop(&started.session_id)?;
    let errors = coordinator.pipeline_error_count();

    // Assert
    assert_eq!((first, second), (Ok(()), Ok(())));
    assert_eq!(stopped.session_id, started.session_id);
    assert_eq!(errors, 2);
    assert!(events_path.is_dir());
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_source_start_failure_returns_write_failure()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let mut source = MockRecordingSource::new();
    source
        .expect_arm()
        .with(mockall::predicate::always())
        .times(1)
        .returning(|_sink| {});
    source
        .expect_start()
        .times(1)
        .returning(|| Err(SourceError::Unavailable));
    let options = RecordingPipelineOptions::new().with_source(Box::new(source));
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(1, 0)), options);

    // Act
    let result = coordinator.start(ConsentDecision::Granted, false);
    let status = coordinator.status();
    let entries = fs::read_dir(&root)?.count();

    // Assert
    assert_eq!(result, Err(RecordingError::WriteFailure));
    assert_eq!(status.state, RecordingState::Idle);
    assert_eq!(entries, 0);
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_status_limit_journal_failure_keeps_live_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let now_ms = Arc::new(AtomicU64::new(0));
    let coordinator = coordinator(&root, shared_clock(&now_ms, 2));
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let directory = root.join(&started.session_id);
    fs::create_dir(directory.join(".actions.jsonl.tmp"))?;

    // Act
    now_ms.store(1_800_000, Ordering::SeqCst);
    let expired = coordinator.status();
    let meta: SessionMeta = serde_json::from_slice(&fs::read(directory.join(SESSION_META_FILE))?)?;

    // Assert
    assert_eq!(expired.state, RecordingState::Recording);
    assert_eq!(expired.session_id, Some(started.session_id));
    assert_eq!(expired.end_reason, None);
    assert!(!meta.is_complete());
    assert!(directory.join(SESSION_LOCK_FILE).exists());
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_thread_panic_is_counted_and_stop_finalises()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let mut probe = MockSecureInputProbe::new();
    probe
        .expect_owner_pid()
        .times(1)
        .returning(|| panic!("probe panic"));
    let probe: Arc<dyn SecureInputProbe> = Arc::new(probe);
    let options = RecordingPipelineOptions::new()
        .with_source(Box::new(source))
        .with_secure_input_probe(probe);
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(3, 1000)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;
    let event = pipeline_event(EventKind::MouseClick, 5, "com.example.app");

    // Act
    let sent = sink.send(event);
    drop(sink);
    let stopped = coordinator.stop(&started.session_id)?;
    let errors = coordinator.pipeline_error_count();
    let meta: SessionMeta = serde_json::from_slice(&fs::read(
        root.join(&started.session_id).join(SESSION_META_FILE),
    )?)?;

    // Assert
    assert_eq!(sent, Ok(()));
    assert_eq!(stopped.session_id, started.session_id);
    assert_eq!(errors, 1);
    assert_eq!(meta.end_reason.as_deref(), Some(END_REASON_STOPPED));
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_timestamp_saturates_i64() {
    // Arrange
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_secs(u64::MAX));

    // Act
    let timestamp = super::pipeline_timestamp_ms(&clock);

    // Assert
    assert_eq!(timestamp, i64::MAX);
}

#[test]
fn test_recording_pipeline_options_debug_reports_fields() {
    // Arrange
    let options = RecordingPipelineOptions::new();

    // Act
    let debug = format!("{options:?}");

    // Assert
    assert_eq!(
        debug,
        "RecordingPipelineOptions { has_source: false, redactor: Redactor, has_secure_input_probe: false, has_capture: false }"
    );
}

fn send_event(sink: &EventSink, event: RecordedEvent) -> Result<(), Box<dyn std::error::Error>> {
    sink.send(event)
        .map_err(|_| std::io::Error::other("sink closed"))?;
    Ok(())
}

fn pipeline_key_down(timestamp_ms: i64, key: &str, value: Option<&str>) -> RecordedEvent {
    let mut event = pipeline_event(EventKind::KeyDown, timestamp_ms, "com.example.app");
    event.key = Some(key.to_owned());
    event.value = value.map(str::to_owned);
    event
}

fn read_session_meta(directory: &Path) -> Result<SessionMeta, Box<dyn std::error::Error>> {
    Ok(serde_json::from_slice(&fs::read(
        directory.join(SESSION_META_FILE),
    )?)?)
}

#[test]
fn test_recording_pipeline_coalesces_keyboard_text_and_flushes_at_stop()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let options = RecordingPipelineOptions::new().with_source(Box::new(source));
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(4, 1000)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;
    let first = pipeline_key_down(1000, "a", Some("a"));
    let second = pipeline_key_down(1010, "b", Some("b"));

    // Act
    send_event(&sink, first)?;
    send_event(&sink, second)?;
    drop(sink);
    coordinator.stop(&started.session_id)?;
    let events = read_events(&root.join(&started.session_id))?;

    // Assert
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, EventKind::KeyboardTextInput);
    assert_eq!(events[0].value.as_deref(), Some("ab"));
    assert_eq!(events[0].timestamp_ms, 1000);
    assert_eq!(
        events[0]
            .app
            .as_ref()
            .and_then(|app| app.bundle_identifier.as_deref()),
        Some("com.example.app")
    );
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_printable_key_run_flushes_at_stop()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let options = RecordingPipelineOptions::new().with_source(Box::new(source));
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(3, 500)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;

    // Act
    send_event(&sink, pipeline_key_down(500, "a", Some("a")))?;
    drop(sink);
    coordinator.stop(&started.session_id)?;
    let events = read_events(&root.join(&started.session_id))?;

    // Assert
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, EventKind::KeyboardTextInput);
    assert_eq!(events[0].value.as_deref(), Some("a"));
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_non_printable_key_flushes_pending_text()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let options = RecordingPipelineOptions::new().with_source(Box::new(source));
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(4, 1000)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;
    let text = pipeline_key_down(1000, "a", Some("a"));
    let submit = pipeline_key_down(1010, "Return", None);

    // Act
    send_event(&sink, text)?;
    send_event(&sink, submit)?;
    drop(sink);
    coordinator.stop(&started.session_id)?;
    let events = read_events(&root.join(&started.session_id))?;

    // Assert
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].kind, EventKind::KeyboardTextInput);
    assert_eq!(events[0].value.as_deref(), Some("a"));
    assert_eq!(events[1].kind, EventKind::KeyboardSubmit);
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_non_keyboard_event_flushes_pending_text()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let options = RecordingPipelineOptions::new().with_source(Box::new(source));
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(4, 1000)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;
    let text = pipeline_key_down(1000, "a", Some("a"));
    let click = pipeline_event(EventKind::MouseClick, 1010, "com.example.app");

    // Act
    send_event(&sink, text)?;
    send_event(&sink, click)?;
    drop(sink);
    coordinator.stop(&started.session_id)?;
    let events = read_events(&root.join(&started.session_id))?;

    // Assert
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].kind, EventKind::KeyboardTextInput);
    assert_eq!(events[0].value.as_deref(), Some("a"));
    assert_eq!(events[1].kind, EventKind::MouseClick);
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_key_up_does_not_flush_pending_text()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let options = RecordingPipelineOptions::new().with_source(Box::new(source));
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(5, 1000)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;

    // Act
    send_event(&sink, pipeline_key_down(1000, "a", Some("a")))?;
    send_event(&sink, pipeline_key_down(1001, "b", Some("b")))?;
    let mut key_up = pipeline_event(EventKind::KeyUp, 1002, "com.example.app");
    key_up.key = Some("b".to_owned());
    send_event(&sink, key_up)?;
    drop(sink);
    coordinator.stop(&started.session_id)?;
    let events = read_events(&root.join(&started.session_id))?;

    // Assert
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].kind, EventKind::KeyUp);
    assert_eq!(events[1].kind, EventKind::KeyboardTextInput);
    assert_eq!(events[1].value.as_deref(), Some("ab"));
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_pipeline_own_pid_event_is_suppressed_in_production()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let (source, slot) = source_with_sink_slot();
    let options = RecordingPipelineOptions::new().with_source(Box::new(source));
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(3, 1000)), options);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let sink = take_sink(&slot)?;
    let mut event = pipeline_event(EventKind::MouseClick, 1000, "com.example.app");
    event.target = Some(TargetIdentity {
        pid: Some(i32::try_from(std::process::id()).unwrap_or(i32::MAX)),
        ..TargetIdentity::default()
    });

    // Act
    send_event(&sink, event)?;
    drop(sink);
    coordinator.stop(&started.session_id)?;
    let directory = root.join(&started.session_id);
    let events = read_events(&directory)?;
    let meta = read_session_meta(&directory)?;

    // Assert
    assert_eq!(events.len(), 0);
    assert_eq!(meta.suppressed_event_count, 1);
    assert_eq!(
        meta.suppressed_event_counts.get("application_excluded"),
        Some(&1)
    );
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_limit_timer_fires_without_status_poll() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let now_ms = Arc::new(AtomicU64::new(0));
    let pending: Arc<Mutex<Option<PendingExpire>>> = Arc::new(Mutex::new(None));
    let slot = Arc::clone(&pending);
    let timer: super::LimitTimer = Arc::new(move |_duration, expire| {
        *slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(expire);
        Box::new(())
    });
    let coordinator = coordinator(&root, shared_clock(&now_ms, 2)).with_limit_timer(timer);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let directory = root.join(&started.session_id);

    // Act: advance the injected clock and run the armed wakeup with no status poll.
    now_ms.store(1_800_000, Ordering::SeqCst);
    let expire = pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
        .ok_or_else(|| std::io::Error::other("the limit timer was not armed"))?;
    expire();
    let meta = read_session_meta(&directory)?;
    let status = coordinator.status();

    // Assert
    assert_eq!(meta.ended_at_ms, Some(1_800_000));
    assert_eq!(
        meta.end_reason.as_deref(),
        Some(RecordingEndReason::MaxDuration.as_str())
    );
    assert!(meta.is_complete());
    assert!(!directory.join(SESSION_LOCK_FILE).exists());
    assert!(!recording_lease_path(temp.path()).exists());
    assert_eq!(status.state, RecordingState::Idle);
    assert_eq!(status.end_reason, None);
    drop(coordinator);
    Ok(())
}

#[test]
fn test_recording_limit_timer_stale_callback_ignores_newer_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let pending: Arc<Mutex<Vec<PendingExpire>>> = Arc::new(Mutex::new(Vec::new()));
    let slot = Arc::clone(&pending);
    let timer: super::LimitTimer = Arc::new(move |_duration, expire| {
        slot.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(expire);
        Box::new(())
    });
    let coordinator = coordinator(&root, mock_clock(4, 500)).with_limit_timer(Arc::clone(&timer));
    let first = coordinator.start(ConsentDecision::Granted, false)?;
    coordinator.stop(&first.session_id)?;
    let second = coordinator.start(ConsentDecision::Granted, false)?;
    let stale = pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(0);

    // Act
    stale();
    let directory = root.join(&second.session_id);
    let meta = read_session_meta(&directory)?;

    // Assert
    assert!(!meta.is_complete());
    assert!(directory.join(SESSION_LOCK_FILE).exists());
    coordinator.stop(&second.session_id)?;
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_limit_timer_stale_callback_ignores_idle_coordinator()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let pending: Arc<Mutex<Option<PendingExpire>>> = Arc::new(Mutex::new(None));
    let slot = Arc::clone(&pending);
    let timer: super::LimitTimer = Arc::new(move |_duration, expire| {
        *slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(expire);
        Box::new(())
    });
    let coordinator = coordinator(&root, mock_clock(2, 100)).with_limit_timer(timer);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    coordinator.stop(&started.session_id)?;
    let stale = pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
        .ok_or_else(|| std::io::Error::other("the timer was not armed"))?;

    // Act
    stale();
    let status = coordinator.status();

    // Assert
    assert_eq!(status.state, RecordingState::Idle);
    assert_eq!(status.end_reason, None);
    drop(coordinator);
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_recording_wait_for_limit_timer_timeout_calls_expire() {
    // Arrange
    let (sender, receiver) = std::sync::mpsc::channel::<()>();
    let called = Arc::new(AtomicU64::new(0));
    let counter = Arc::clone(&called);

    // Act
    super::wait_for_limit_timer(receiver, Duration::ZERO, move || {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    drop(sender);

    // Assert
    assert_eq!(called.load(Ordering::SeqCst), 1);
}

#[test]
fn test_recording_wait_for_limit_timer_disconnected_skips_expire() {
    // Arrange
    let (sender, receiver) = std::sync::mpsc::channel::<()>();
    drop(sender);
    let called = Arc::new(AtomicU64::new(0));
    let counter = Arc::clone(&called);

    // Act
    super::wait_for_limit_timer(receiver, Duration::from_secs(1800), move || {
        counter.fetch_add(1, Ordering::SeqCst);
    });

    // Assert
    assert_eq!(called.load(Ordering::SeqCst), 0);
}

#[test]
fn test_recording_preview_request_uses_display_mode() {
    // Act
    let request = preview_request();

    // Assert
    assert_eq!(
        request,
        ScreenshotRequest {
            mode: CaptureMode::Display,
            ..ScreenshotRequest::default()
        }
    );
}

#[test]
fn test_recording_preview_bounded_frame_checks_magic_and_cap() {
    // Arrange
    let mut at_cap = vec![0xFF, 0xD8];
    at_cap.resize(PREVIEW_MAX_FRAME_BYTES, 0);
    let mut over_cap = vec![0xFF, 0xD8];
    over_cap.resize(PREVIEW_MAX_FRAME_BYTES + 1, 0);

    // Act
    let accepted = bounded_preview_frame(at_cap);
    let rejected_over = bounded_preview_frame(over_cap);
    let rejected_empty = bounded_preview_frame(Vec::new());
    let rejected_one = bounded_preview_frame(vec![0xFF]);
    let rejected_magic = bounded_preview_frame(vec![0x00, 0xD8]);

    // Assert
    assert_eq!(
        accepted.as_ref().map(Vec::len),
        Some(PREVIEW_MAX_FRAME_BYTES)
    );
    assert_eq!(rejected_over.map(|frame| frame.len()), None);
    assert_eq!(rejected_empty.map(|frame| frame.len()), None);
    assert_eq!(rejected_one.map(|frame| frame.len()), None);
    assert_eq!(rejected_magic.map(|frame| frame.len()), None);
}

#[test]
fn test_recording_preview_cap_keeps_preview_envelope_under_max_body() {
    // Arrange: base64 expands 3 bytes to 4 and the reply envelope adds 88
    // bytes plus the request id; the cap reserves 1_024 bytes for both.
    let base64_len = PREVIEW_MAX_FRAME_BYTES.div_ceil(3) * 4;
    let base64_over = (PREVIEW_MAX_FRAME_BYTES + 1).div_ceil(3) * 4;

    // Assert
    assert_eq!(PREVIEW_MAX_FRAME_BYTES, (MAX_BODY - 1_024) / 4 * 3);
    assert_eq!(base64_len, 8_387_584);
    assert!(base64_len + 88 + 36 <= MAX_BODY);
    assert!(base64_len + 1_024 <= MAX_BODY);
    assert!(base64_over + 1_024 > MAX_BODY);
}

#[test]
fn test_recording_preview_store_accessor_returns_coordinator_store()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let preview = PreviewStore::new();
    let options = RecordingPipelineOptions::new().with_preview(preview.clone());
    let coordinator =
        RecordingCoordinator::with_pipeline(root_path(&temp), Arc::new(mock_clock(0, 0)), options);

    // Act
    let store = coordinator.preview_store();
    store.start_session("s1");

    // Assert
    assert_eq!(preview.live_session_count(), 1);
    assert_eq!(
        preview.preview_get(Some("s1"), &|| true),
        Ok(PreviewReply {
            state: PreviewState::Waiting,
            frame_jpeg: None,
        })
    );
    Ok(())
}

#[test]
fn test_recording_preview_start_captures_display_frame_and_stop_clears()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let preview = PreviewStore::new();
    let (timer, _pending) = pending_preview_timer();
    let mut capture = MockCapture::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(1)
        .returning(|_| Ok(capture_result(vec![0xFF, 0xD8, 1])));
    let coordinator = preview_coordinator(
        &root_path(&temp),
        mock_clock(2, 100),
        &preview,
        Arc::new(capture),
        timer,
    );

    // Act
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let live = preview.preview_get(Some(&started.session_id), &|| true);
    coordinator.stop(&started.session_id)?;
    let ended = preview.preview_get(Some(&started.session_id), &|| true);

    // Assert
    assert_eq!(
        live,
        Ok(PreviewReply {
            state: PreviewState::Live,
            frame_jpeg: Some(vec![0xFF, 0xD8, 1]),
        })
    );
    assert_eq!(
        ended,
        Ok(PreviewReply {
            state: PreviewState::Unavailable,
            frame_jpeg: None,
        })
    );
    Ok(())
}

#[test]
fn test_recording_preview_tick_recaptures_and_rearms_while_live()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let preview = PreviewStore::new();
    let (timer, pending) = pending_preview_timer();
    let mut capture = MockCapture::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(3)
        .returning(|_| Ok(capture_result(vec![0xFF, 0xD8, 2])));
    let coordinator = preview_coordinator(
        &root_path(&temp),
        mock_clock(2, 100),
        &preview,
        Arc::new(capture),
        timer,
    );
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act: fire the 1 Hz wakeup twice.
    take_pending(&pending)?();
    take_pending(&pending)?();
    let live = preview.preview_get(Some(&started.session_id), &|| true);
    coordinator.stop(&started.session_id)?;

    // Assert
    assert_eq!(
        live,
        Ok(PreviewReply {
            state: PreviewState::Live,
            frame_jpeg: Some(vec![0xFF, 0xD8, 2]),
        })
    );
    Ok(())
}

#[test]
fn test_recording_preview_tick_after_stop_does_not_capture()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let preview = PreviewStore::new();
    let (timer, pending) = pending_preview_timer();
    let mut capture = MockCapture::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(1)
        .returning(|_| Ok(capture_result(vec![0xFF, 0xD8, 1])));
    let coordinator = preview_coordinator(
        &root_path(&temp),
        mock_clock(2, 100),
        &preview,
        Arc::new(capture),
        timer,
    );
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let stale = take_pending(&pending)?;
    coordinator.stop(&started.session_id)?;

    // Act
    stale();
    let ended = preview.preview_get(Some(&started.session_id), &|| true);

    // Assert
    assert_eq!(
        ended,
        Ok(PreviewReply {
            state: PreviewState::Unavailable,
            frame_jpeg: None,
        })
    );
    Ok(())
}

#[test]
fn test_recording_preview_stale_tick_ignores_newer_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let preview = PreviewStore::new();
    let (timer, pending) = pending_preview_timer();
    let mut capture = MockCapture::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(2)
        .returning(|_| Ok(capture_result(vec![0xFF, 0xD8, 3])));
    let coordinator = preview_coordinator(
        &root_path(&temp),
        mock_clock(4, 100),
        &preview,
        Arc::new(capture),
        timer,
    );
    let first = coordinator.start(ConsentDecision::Granted, false)?;
    let stale = take_pending(&pending)?;
    coordinator.stop(&first.session_id)?;
    let second = coordinator.start(ConsentDecision::Granted, false)?;

    // Act
    stale();
    let second_live = preview.preview_get(Some(&second.session_id), &|| true);
    coordinator.stop(&second.session_id)?;

    // Assert
    assert_eq!(
        second_live,
        Ok(PreviewReply {
            state: PreviewState::Live,
            frame_jpeg: Some(vec![0xFF, 0xD8, 3]),
        })
    );
    Ok(())
}

#[test]
fn test_recording_preview_capture_error_without_frame_stays_waiting()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let preview = PreviewStore::new();
    let (timer, _pending) = pending_preview_timer();
    let mut capture = MockCapture::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(1)
        .returning(|_| Err(CaptureError::PermissionDenied));
    let coordinator = preview_coordinator(
        &root_path(&temp),
        mock_clock(2, 100),
        &preview,
        Arc::new(capture),
        timer,
    );

    // Act
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let reply = preview.preview_get(Some(&started.session_id), &|| true);
    coordinator.stop(&started.session_id)?;

    // Assert
    assert_eq!(
        reply,
        Ok(PreviewReply {
            state: PreviewState::Waiting,
            frame_jpeg: None,
        })
    );
    Ok(())
}

#[test]
fn test_recording_preview_capture_error_keeps_prior_frame() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let preview = PreviewStore::new();
    let (timer, pending) = pending_preview_timer();
    let mut capture = MockCapture::new();
    let mut sequence = mockall::Sequence::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(capture_result(vec![0xFF, 0xD8, 1])));
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Err(CaptureError::PermissionDenied));
    let coordinator = preview_coordinator(
        &root_path(&temp),
        mock_clock(2, 100),
        &preview,
        Arc::new(capture),
        timer,
    );
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act
    take_pending(&pending)?();
    let reply = preview.preview_get(Some(&started.session_id), &|| true);
    coordinator.stop(&started.session_id)?;

    // Assert
    assert_eq!(
        reply,
        Ok(PreviewReply {
            state: PreviewState::Live,
            frame_jpeg: Some(vec![0xFF, 0xD8, 1]),
        })
    );
    Ok(())
}

#[test]
fn test_recording_preview_non_jpeg_frame_is_dropped() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let preview = PreviewStore::new();
    let (timer, _pending) = pending_preview_timer();
    let mut capture = MockCapture::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(1)
        .returning(|_| Ok(capture_result(vec![0x00, 0xD8])));
    let coordinator = preview_coordinator(
        &root_path(&temp),
        mock_clock(2, 100),
        &preview,
        Arc::new(capture),
        timer,
    );

    // Act
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let reply = preview.preview_get(Some(&started.session_id), &|| true);
    coordinator.stop(&started.session_id)?;

    // Assert
    assert_eq!(
        reply,
        Ok(PreviewReply {
            state: PreviewState::Waiting,
            frame_jpeg: None,
        })
    );
    Ok(())
}

#[test]
fn test_recording_preview_over_cap_frame_is_dropped() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let preview = PreviewStore::new();
    let (timer, _pending) = pending_preview_timer();
    let mut frame = vec![0xFF, 0xD8];
    frame.resize(PREVIEW_MAX_FRAME_BYTES + 1, 0);
    let mut capture = MockCapture::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(1)
        .returning(move |_| Ok(capture_result(frame.clone())));
    let coordinator = preview_coordinator(
        &root_path(&temp),
        mock_clock(2, 100),
        &preview,
        Arc::new(capture),
        timer,
    );

    // Act
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let reply = preview.preview_get(Some(&started.session_id), &|| true);
    coordinator.stop(&started.session_id)?;

    // Assert
    assert_eq!(
        reply,
        Ok(PreviewReply {
            state: PreviewState::Waiting,
            frame_jpeg: None,
        })
    );
    Ok(())
}

#[test]
fn test_recording_preview_tick_stopped_during_capture_does_not_rearm()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let preview = PreviewStore::new();
    let (timer, pending) = pending_preview_timer();
    let stop_target: Arc<Mutex<Option<(RecordingCoordinator, String)>>> =
        Arc::new(Mutex::new(None));
    let target = Arc::clone(&stop_target);
    let mut capture = MockCapture::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(2)
        .returning(move |_| {
            let _ = target
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take()
                .map(|(coordinator, session_id)| {
                    let _ = coordinator.stop(&session_id);
                });
            Ok(capture_result(vec![0xFF, 0xD8, 2]))
        });
    let coordinator = preview_coordinator(
        &root_path(&temp),
        mock_clock(2, 100),
        &preview,
        Arc::new(capture),
        timer,
    );
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    *stop_target
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some((coordinator.clone(), started.session_id.clone()));
    let tick = take_pending(&pending)?;

    // Act
    tick();
    let reply = preview.preview_get(Some(&started.session_id), &|| true);
    let rearmed = pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some();

    // Assert
    assert_eq!(
        reply,
        Ok(PreviewReply {
            state: PreviewState::Unavailable,
            frame_jpeg: None,
        })
    );
    assert_eq!(preview.live_session_count(), 0);
    assert!(!rearmed);
    Ok(())
}

#[test]
fn test_recording_preview_discard_clears_session() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let preview = PreviewStore::new();
    let (timer, _pending) = pending_preview_timer();
    let mut capture = MockCapture::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(1)
        .returning(|_| Ok(capture_result(vec![0xFF, 0xD8, 1])));
    let coordinator = preview_coordinator(
        &root_path(&temp),
        mock_clock(1, 100),
        &preview,
        Arc::new(capture),
        timer,
    );
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act
    coordinator.discard(&started.session_id, true)?;
    let reply = preview.preview_get(Some(&started.session_id), &|| true);

    // Assert
    assert_eq!(
        reply,
        Ok(PreviewReply {
            state: PreviewState::Unavailable,
            frame_jpeg: None,
        })
    );
    Ok(())
}

#[test]
fn test_recording_preview_limit_expiry_clears_session() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    let preview = PreviewStore::new();
    let (preview_timer, _pending_preview) = pending_preview_timer();
    let now_ms = Arc::new(AtomicU64::new(0));
    let pending_limit: Arc<Mutex<Option<PendingExpire>>> = Arc::new(Mutex::new(None));
    let slot = Arc::clone(&pending_limit);
    let limit_timer: super::LimitTimer = Arc::new(move |_duration, expire| {
        *slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(expire);
        Box::new(())
    });
    let mut capture = MockCapture::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(1)
        .returning(|_| Ok(capture_result(vec![0xFF, 0xD8, 1])));
    let coordinator = preview_coordinator(
        &root,
        shared_clock(&now_ms, 2),
        &preview,
        Arc::new(capture),
        preview_timer,
    )
    .with_limit_timer(limit_timer);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let live = preview.preview_get(Some(&started.session_id), &|| true);

    // Act
    now_ms.store(1_800_000, Ordering::SeqCst);
    let expire = pending_limit
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
        .ok_or_else(|| std::io::Error::other("the limit timer was not armed"))?;
    expire();
    let ended = preview.preview_get(Some(&started.session_id), &|| true);

    // Assert
    assert_eq!(
        live,
        Ok(PreviewReply {
            state: PreviewState::Live,
            frame_jpeg: Some(vec![0xFF, 0xD8, 1]),
        })
    );
    assert_eq!(
        ended,
        Ok(PreviewReply {
            state: PreviewState::Unavailable,
            frame_jpeg: None,
        })
    );
    Ok(())
}

#[test]
fn test_recording_preview_shutdown_finalise_clears_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let preview = PreviewStore::new();
    let (timer, _pending) = pending_preview_timer();
    let mut capture = MockCapture::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(1)
        .returning(|_| Ok(capture_result(vec![0xFF, 0xD8, 1])));
    let coordinator = preview_coordinator(
        &root_path(&temp),
        mock_clock(2, 50),
        &preview,
        Arc::new(capture),
        timer,
    );
    let mut hook = RecordingHook::new(coordinator.clone());
    let started = coordinator.start(ConsentDecision::Granted, false)?;

    // Act
    hook.on_shutdown();
    let ended = preview.preview_get(Some(&started.session_id), &|| true);

    // Assert
    assert_eq!(
        ended,
        Ok(PreviewReply {
            state: PreviewState::Unavailable,
            frame_jpeg: None,
        })
    );
    Ok(())
}

#[test]
fn test_recording_preview_recovery_clears_recovered_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = root_path(&temp);
    seed_unfinished(&root, "recovered")?;
    let preview = PreviewStore::new();
    preview.start_session("recovered");
    assert!(preview.put_frame("recovered", vec![0xFF, 0xD8, 1]));
    let options = RecordingPipelineOptions::new().with_preview(preview.clone());
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(0, 0)), options);

    // Act
    let recovered = coordinator.recover_interrupted_sessions(false)?;
    let reply = preview.preview_get(Some("recovered"), &|| true);

    // Assert
    assert_eq!(
        recovered.first().map(|meta| meta.id.as_str()),
        Some("recovered")
    );
    assert_eq!(
        reply,
        Ok(PreviewReply {
            state: PreviewState::Unavailable,
            frame_jpeg: None,
        })
    );
    assert_eq!(preview.live_session_count(), 0);
    Ok(())
}

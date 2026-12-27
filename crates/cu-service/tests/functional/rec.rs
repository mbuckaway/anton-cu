// SPDX-License-Identifier: LicenseRef-Proprietary

//! `rec16_service_consent`: service-enforced consent on `recording.start`,
//! the single live session and the `recording.*` admin ops (RT75).
//! `rec17_action_journal_filename`: the port-defined `actions.jsonl` sidecar,
//! the journal phase order and the journal caps (RT84).

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::attachment::encode_base64;
use cu_core::clock::{Clock, MockClock};
use cu_core::paths::FILE_MODE;
use cu_core::platform::{Capture, MockCapture};
use cu_core::record::ConsentDecision;
use cu_core::record::attribution::RecordedActionClient;
use cu_core::record::journal::{ActionJournal, ActionOutcome, DropReason, FILENAME, JournalCaps};
use cu_core::record::session::{CONSENT_SOURCE_ADMIN, SESSION_META_FILE, SessionMeta};
use cu_core::screenshot::{CaptureError, CaptureMode, CaptureResult, ScreenshotRequest};
use cu_core::test_platform::TestPlatform;
use cu_service::admin::{AdminContext, PreviewStore, route_op};
use cu_service::lifecycle::LifecycleHook;
use cu_service::recording::{
    PREVIEW_MAX_FRAME_BYTES, PreviewTimer, RecordingCoordinator, RecordingHook,
    RecordingPipelineOptions, RecordingState,
};
use serde_json::{Map, Value, json};

use crate::support::{Service, hello_request, read_value, send_value};

fn mock_clock(times: usize, millis: u64) -> MockClock {
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(times)
        .returning(move || Duration::from_millis(millis));
    clock
}

fn admin_object(args: Value) -> Map<String, Value> {
    let mut object = Map::new();
    object.insert("args".to_owned(), args);
    object
}

fn route_ok(
    op: &str,
    args: Value,
    context: &AdminContext<'_>,
) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(route_op(op, &admin_object(args), context)?)
}

fn entry_names(directory: &Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut names: Vec<String> = fs::read_dir(directory)?
        .map(|entry| entry.map(|item| item.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<_>, _>>()?;
    names.sort();
    Ok(names)
}

fn started_session_id(reply: &Value) -> Result<String, Box<dyn std::error::Error>> {
    reply["session_id"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| io::Error::other("the start reply has no session_id").into())
}

fn assert_consented_start_lifecycle() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("recordings");
    let clock = Arc::new(mock_clock(4, 1_700_000_000_000));
    let coordinator = RecordingCoordinator::new(root.clone(), clock);
    let preview = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &preview,
        watchdog_status: None,
        state_root: None,
        safari: None,
        recording: Some(coordinator.clone()),
        update: None,
    };

    // Act: idle before any start.
    let idle = route_ok("recording.status", json!({}), &context)?;

    // Assert
    assert_eq!(idle, json!({"ok": true, "state": "idle"}));

    // Act: a consented start.
    let started = route_ok("recording.start", json!({"consent": true}), &context)?;

    // Assert
    assert_eq!(started["ok"], json!(true));
    let session_id = started_session_id(&started)?;
    assert!(cu_core::uds::is_uuid(&session_id));
    assert_eq!(started["started_at_ms"], json!(1_700_000_000_000_u64));
    let meta_bytes = fs::read(root.join(&session_id).join("session.json"))?;
    let meta: Value = serde_json::from_slice(&meta_bytes)?;
    assert_eq!(meta["id"], json!(session_id));
    assert_eq!(meta["startedAtMs"], json!(1_700_000_000_000_u64));
    assert_eq!(meta["taskOnly"], json!(false));

    // Act: recording status after start.
    let recording = route_ok("recording.status", json!({}), &context)?;

    // Assert
    assert_eq!(
        recording,
        json!({
            "ok": true,
            "state": "recording",
            "session_id": session_id,
            "started_at_ms": 1_700_000_000_000_u64,
        })
    );

    // Act: a second start while the first session is live.
    let busy = route_ok("recording.start", json!({"consent": true}), &context)?;

    // Assert
    assert_eq!(busy["ok"], json!(false));
    assert_eq!(busy["error_code"], json!("session_busy"));
    assert_eq!(entry_names(&root)?, vec![session_id.clone()]);
    let still = route_ok("recording.status", json!({}), &context)?;
    assert_eq!(still["state"], json!("recording"));
    assert_eq!(still["session_id"], json!(session_id));

    // Act: stop the live session, then read status again.
    let stopped = route_ok(
        "recording.stop",
        json!({"session_id": session_id}),
        &context,
    )?;
    let idle_again = route_ok("recording.status", json!({}), &context)?;

    // Assert
    assert_eq!(stopped["ok"], json!(true));
    assert_eq!(stopped["session_id"], json!(session_id));
    assert_eq!(stopped["started_at_ms"], json!(1_700_000_000_000_u64));
    assert_eq!(stopped["ended_at_ms"], json!(1_700_000_000_000_u64));
    assert_eq!(idle_again, json!({"ok": true, "state": "idle"}));
    Ok(())
}

fn assert_task_only_recorded() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("recordings");
    let clock = Arc::new(mock_clock(1, 1234));
    let coordinator = RecordingCoordinator::new(root.clone(), clock);
    let preview = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &preview,
        watchdog_status: None,
        state_root: None,
        safari: None,
        recording: Some(coordinator),
        update: None,
    };

    // Act
    let started = route_ok(
        "recording.start",
        json!({"consent": true, "task_only": true}),
        &context,
    )?;

    // Assert
    assert_eq!(started["ok"], json!(true));
    let session_id = started_session_id(&started)?;
    let meta_bytes = fs::read(root.join(session_id).join("session.json"))?;
    let meta: Value = serde_json::from_slice(&meta_bytes)?;
    assert_eq!(meta["taskOnly"], json!(true));
    Ok(())
}

fn assert_consent_required() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("recordings");
    fs::create_dir_all(&root)?;
    let clock = Arc::new(mock_clock(0, 0));
    let coordinator = RecordingCoordinator::new(root.clone(), clock);
    let preview = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &preview,
        watchdog_status: None,
        state_root: None,
        safari: None,
        recording: Some(coordinator),
        update: None,
    };

    // Act
    let missing = route_ok("recording.start", json!({}), &context)?;
    let denied = route_ok("recording.start", json!({"consent": false}), &context)?;
    let status = route_ok("recording.status", json!({}), &context)?;

    // Assert
    assert_eq!(missing["ok"], json!(false));
    assert_eq!(missing["error_code"], json!("consent_required"));
    assert_eq!(denied["ok"], json!(false));
    assert_eq!(denied["error_code"], json!("consent_required"));
    assert_eq!(entry_names(&root)?, Vec::<String>::new());
    assert_eq!(status, json!({"ok": true, "state": "idle"}));
    Ok(())
}

fn assert_unknown_op_invalid_request() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let preview = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &preview,
        watchdog_status: None,
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };

    // Act
    let error = route_op("recording.bogus", &Map::new(), &context)
        .err()
        .ok_or_else(|| io::Error::other("an unknown op must be refused"))?;

    // Assert
    assert_eq!(error.code(), "invalid_request");
    assert_eq!(error.message(), "unsupported admin op");
    Ok(())
}

fn assert_tool_tier_refused() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let service = Service::start()?;
    let token = service.token()?;
    let mut stream = service.connect()?;
    send_value(&mut stream, &hello_request("rec16-hello", &token))?;
    let hello = read_value(&mut stream)?;
    let session_id = hello["session_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("hello has no session_id"))?
        .to_owned();
    let start = json!({
        "type": "admin",
        "id": "rec16-start",
        "admin_version": 1,
        "op": "recording.start",
        "session_id": session_id,
        "args": {"consent": true},
    });
    let status = json!({
        "type": "admin",
        "id": "rec16-status",
        "admin_version": 1,
        "op": "recording.status",
        "session_id": session_id,
        "args": {},
    });

    // Act
    send_value(&mut stream, &start)?;
    let start_reply = read_value(&mut stream)?;
    send_value(&mut stream, &status)?;
    let status_reply = read_value(&mut stream)?;

    // Assert
    assert_eq!(start_reply["ok"], json!(false));
    assert_eq!(start_reply["error_code"], json!("unauthorized"));
    assert_eq!(
        start_reply["error"],
        json!("admin requests require an admin-tier peer")
    );
    assert_eq!(status_reply["ok"], json!(false));
    assert_eq!(status_reply["error_code"], json!("unauthorized"));
    Ok(())
}

#[test]
fn rec16_service_consent() -> Result<(), Box<dyn std::error::Error>> {
    assert_consented_start_lifecycle()?;
    assert_task_only_recorded()?;
    assert_consent_required()?;
    assert_unknown_op_invalid_request()?;
    assert_tool_tier_refused()?;
    Ok(())
}

const JOURNAL_SESSION_ID: &str = "33333333-3333-4333-8333-333333333333";
const JOURNAL_TASK_ID: &str = "44444444-4444-4444-8444-444444444444";

fn read_journal_lines(path: &Path) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    let text = fs::read_to_string(path)?;
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| -> Result<Value, Box<dyn std::error::Error>> {
            Ok(serde_json::from_str(line)?)
        })
        .collect()
}

fn assert_action_journal_filename_and_directory() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("recordings");
    let clock = Arc::new(mock_clock(2, 1_700_000_000_000));
    let coordinator = RecordingCoordinator::new(root.clone(), clock);
    let preview = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &preview,
        watchdog_status: None,
        state_root: None,
        safari: None,
        recording: Some(coordinator),
        update: None,
    };

    // Act
    let started = route_ok("recording.start", json!({"consent": true}), &context)?;
    let session_id = started_session_id(&started)?;
    let session_directory = root.join(&session_id);
    let actions_path = session_directory.join(FILENAME);
    let names = entry_names(&session_directory)?;
    let mode = fs::metadata(&actions_path)?.permissions().mode() & 0o777;
    let lines = read_journal_lines(&actions_path)?;
    let stopped = route_ok(
        "recording.stop",
        json!({"session_id": session_id}),
        &context,
    )?;

    // Assert
    assert_eq!(FILENAME, "actions.jsonl");
    assert_eq!(actions_path.file_name(), Some(OsStr::new("actions.jsonl")));
    assert!(names.contains(&"actions.jsonl".to_owned()));
    assert_eq!(mode, FILE_MODE);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["phase"], json!("session_begin"));
    assert_eq!(lines[0]["session_id"], json!(session_id));
    assert_eq!(stopped["ok"], json!(true));
    Ok(())
}

fn assert_action_journal_phases_in_order() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("recordings");
    let coordinator = RecordingCoordinator::new(root.clone(), Arc::new(mock_clock(2, 42)));
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let session_id = started.session_id;
    let client = RecordedActionClient::new(Some(JOURNAL_TASK_ID.to_owned()));

    // Act
    let ticket = coordinator
        .record_action_begin("action-1", &client, "list_apps", None)?
        .ok_or_else(|| io::Error::other("the first action must be accepted"))?;
    coordinator.record_action_started(&ticket)?;
    coordinator.record_action_finish(&ticket, ActionOutcome::Ok)?;
    let stopped = coordinator.stop(&session_id)?;
    let lines = read_journal_lines(&root.join(&session_id).join(FILENAME))?;
    let phases: Vec<&str> = lines
        .iter()
        .filter_map(|line| line["phase"].as_str())
        .collect();

    // Assert
    assert_eq!(stopped.session_id, session_id);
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
    assert_eq!(lines[1]["action_id"], json!("action-1"));
    assert_eq!(lines[1]["tool"], json!("list_apps"));
    assert_eq!(lines[1]["task_id"], json!(JOURNAL_TASK_ID));
    assert_eq!(lines[1]["client_task_id"], json!(JOURNAL_TASK_ID));
    assert_eq!(lines[3]["outcome"], json!("ok"));
    assert_eq!(lines[4]["discard"], json!(false));
    Ok(())
}

fn assert_action_journal_queued_item_cap() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let directory = temp.path().join(JOURNAL_SESSION_ID);
    fs::create_dir_all(&directory)?;
    let caps = JournalCaps {
        max_queued_items: 1,
        max_queued_bytes: 1_000_000,
        max_pending_actions: 4,
    };
    let mut journal = ActionJournal::new(caps);
    let client = RecordedActionClient::new(None);

    // Act: the session_begin row fills the one queue slot; the action call still gets a ticket.
    journal.begin_session(JOURNAL_SESSION_ID, &directory, None)?;
    let ticket = journal
        .begin("action-1", &client, "list_apps", None)?
        .ok_or_else(|| io::Error::other("the action must be accepted"))?;
    journal.started(&ticket)?;
    journal.finish(&ticket, ActionOutcome::Ok)?;
    let written = journal.drain()?;
    let lines = read_journal_lines(&directory.join(FILENAME))?;

    // Assert
    assert_eq!(written, 1);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["phase"], json!("session_begin"));
    assert_eq!(journal.dropped_count(DropReason::QueuedItems), 3);
    assert_eq!(journal.dropped_count(DropReason::QueuedBytes), 0);
    Ok(())
}

fn assert_action_journal_queued_bytes_cap() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: measure the exact byte length of one session_begin row.
    let reference = tempfile::TempDir::new()?;
    let reference_directory = reference.path().join(JOURNAL_SESSION_ID);
    fs::create_dir_all(&reference_directory)?;
    let mut reference_journal = ActionJournal::default();
    reference_journal.begin_session(JOURNAL_SESSION_ID, &reference_directory, None)?;
    reference_journal.drain()?;
    let session_line_bytes = fs::read(reference_directory.join(FILENAME))?.len();
    let temp = tempfile::TempDir::new()?;
    let directory = temp.path().join(JOURNAL_SESSION_ID);
    fs::create_dir_all(&directory)?;
    let caps = JournalCaps {
        max_queued_items: 10,
        max_queued_bytes: session_line_bytes,
        max_pending_actions: 4,
    };
    let mut journal = ActionJournal::new(caps);
    let client = RecordedActionClient::new(None);

    // Act: the first row fills the byte cap exactly; the next record drops.
    journal.begin_session(JOURNAL_SESSION_ID, &directory, None)?;
    let dropped_at_cap = journal.dropped_count(DropReason::QueuedBytes);
    let ticket = journal
        .begin("action-1", &client, "list_apps", None)?
        .ok_or_else(|| io::Error::other("the action must be accepted"))?;
    journal.started(&ticket)?;
    let written = journal.drain()?;

    // Assert
    assert_eq!(dropped_at_cap, 0);
    assert_eq!(written, 1);
    assert_eq!(journal.dropped_count(DropReason::QueuedBytes), 2);
    assert_eq!(journal.dropped_count(DropReason::QueuedItems), 0);
    Ok(())
}

fn assert_action_journal_pending_actions_cap() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let directory = temp.path().join(JOURNAL_SESSION_ID);
    fs::create_dir_all(&directory)?;
    let caps = JournalCaps {
        max_queued_items: 10,
        max_queued_bytes: 1_000_000,
        max_pending_actions: 1,
    };
    let mut journal = ActionJournal::new(caps);
    let client = RecordedActionClient::new(Some(JOURNAL_TASK_ID.to_owned()));

    // Act: the cap blocks the second pending action, and finishing the first frees it.
    journal.begin_session(JOURNAL_SESSION_ID, &directory, None)?;
    let first = journal
        .begin("action-1", &client, "list_apps", None)?
        .ok_or_else(|| io::Error::other("the first action must be accepted"))?;
    let over_cap = journal.begin("action-2", &client, "list_apps", None)?;
    journal.finish(&first, ActionOutcome::Ok)?;
    let after_finish = journal.begin("action-2", &client, "list_apps", None)?;
    let written = journal.drain()?;

    // Assert
    assert_eq!(over_cap, None);
    assert_eq!(journal.dropped_count(DropReason::PendingActions), 1);
    assert_ne!(after_finish, None);
    assert_eq!(written, 4);
    Ok(())
}

fn assert_coordinator_journal_cap_does_not_block() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("recordings");
    let caps = JournalCaps {
        max_queued_items: 100,
        max_queued_bytes: 1_000_000,
        max_pending_actions: 1,
    };
    let coordinator =
        RecordingCoordinator::with_journal_caps(root.clone(), Arc::new(mock_clock(3, 7)), caps);
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let client = RecordedActionClient::new(Some(JOURNAL_TASK_ID.to_owned()));

    // Act
    let first = coordinator.record_action_begin("action-1", &client, "list_apps", None)?;
    let dropped = coordinator.record_action_begin("action-2", &client, "list_apps", None)?;
    let dropped_count = coordinator.journal_dropped_count(DropReason::PendingActions);
    let status = coordinator.status();
    let stopped = coordinator.stop(&started.session_id)?;

    // Assert: the over-cap action is dropped and counted; the session stays responsive.
    assert_ne!(first, None);
    assert_eq!(dropped, None);
    assert_eq!(dropped_count, 1);
    assert_eq!(status.state, RecordingState::Recording);
    assert_eq!(stopped.session_id, started.session_id);
    Ok(())
}

#[test]
fn rec17_action_journal_filename() -> Result<(), Box<dyn std::error::Error>> {
    assert_action_journal_filename_and_directory()?;
    assert_action_journal_phases_in_order()?;
    assert_action_journal_queued_item_cap()?;
    assert_action_journal_queued_bytes_cap()?;
    assert_action_journal_pending_actions_cap()?;
    assert_coordinator_journal_cap_does_not_block()?;
    Ok(())
}

type PendingPreview = Box<dyn FnOnce() + Send>;

fn preview_timer_slot() -> (PreviewTimer, Arc<Mutex<Option<PendingPreview>>>) {
    let pending: Arc<Mutex<Option<PendingPreview>>> = Arc::new(Mutex::new(None));
    let slot = Arc::clone(&pending);
    let timer: PreviewTimer = Arc::new(move |_duration, fire| {
        *slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(fire);
        Box::new(())
    });
    (timer, pending)
}

fn take_pending_preview(
    pending: &Arc<Mutex<Option<PendingPreview>>>,
) -> Result<PendingPreview, Box<dyn std::error::Error>> {
    pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
        .ok_or_else(|| io::Error::other("the preview timer was not armed").into())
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

fn preview_context<'a>(
    preview: &'a PreviewStore,
    coordinator: &RecordingCoordinator,
) -> AdminContext<'a> {
    AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview,
        watchdog_status: None,
        state_root: None,
        safari: None,
        recording: Some(coordinator.clone()),
        update: None,
    }
}

fn preview_coordinator(
    root: PathBuf,
    clock: Arc<dyn Clock + Send + Sync>,
    preview: &PreviewStore,
    capture: Arc<dyn Capture + Send + Sync>,
    timer: PreviewTimer,
) -> RecordingCoordinator {
    let options = RecordingPipelineOptions::new()
        .with_preview(preview.clone())
        .with_capture(capture);
    RecordingCoordinator::with_pipeline(root, clock, options).with_preview_timer(timer)
}

fn assert_start_serves_live_jpeg_and_stop_clears() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("recordings");
    let preview = PreviewStore::new();
    let (timer, _pending) = preview_timer_slot();
    let coordinator = preview_coordinator(
        root,
        Arc::new(mock_clock(2, 1_700_000_000_000)),
        &preview,
        Arc::new(TestPlatform::new()),
        timer,
    );
    let context = preview_context(&preview, &coordinator);

    // Act
    let started = route_ok("recording.start", json!({"consent": true}), &context)?;
    let session_id = started_session_id(&started)?;
    let live = route_ok("preview.get", json!({}), &context)?;
    let stopped = route_ok(
        "recording.stop",
        json!({"session_id": session_id}),
        &context,
    )?;
    let ended = route_ok("preview.get", json!({"session_id": session_id}), &context)?;
    let idle = route_ok("preview.get", json!({}), &context)?;

    // Assert: the TestPlatform frame bytes FF D8 encode to the base64 "/9g=".
    assert_eq!(live["ok"], json!(true));
    assert_eq!(live["state"], json!("live"));
    assert_eq!(live["frame_base64"], json!("/9g="));
    assert_eq!(stopped["ok"], json!(true));
    assert_eq!(ended, json!({"ok": true, "state": "unavailable"}));
    assert_eq!(idle, json!({"ok": true, "state": "waiting"}));
    Ok(())
}

fn assert_periodic_tick_recaptures() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("recordings");
    let preview = PreviewStore::new();
    let (timer, pending) = preview_timer_slot();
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
        .returning(|_| Ok(capture_result(vec![0xFF, 0xD8, 2])));
    let coordinator = preview_coordinator(
        root,
        Arc::new(mock_clock(2, 100)),
        &preview,
        Arc::new(capture),
        timer,
    );
    let context = preview_context(&preview, &coordinator);
    let started = route_ok("recording.start", json!({"consent": true}), &context)?;
    let session_id = started_session_id(&started)?;

    // Act: fire one 1 Hz preview wakeup.
    let live_before = route_ok("preview.get", json!({"session_id": session_id}), &context)?;
    take_pending_preview(&pending)?();
    let live_after = route_ok("preview.get", json!({"session_id": session_id}), &context)?;
    let stopped = route_ok(
        "recording.stop",
        json!({"session_id": session_id}),
        &context,
    )?;

    // Assert
    assert_eq!(
        live_before["frame_base64"],
        json!(encode_base64(&[0xFF, 0xD8, 1]))
    );
    assert_eq!(
        live_after["frame_base64"],
        json!(encode_base64(&[0xFF, 0xD8, 2]))
    );
    assert_eq!(stopped["ok"], json!(true));
    Ok(())
}

fn assert_limit_expiry_clears_frame() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("recordings");
    let preview = PreviewStore::new();
    let (preview_timer, _pending_preview) = preview_timer_slot();
    let now_ms = Arc::new(AtomicU64::new(0));
    let pending_limit: Arc<Mutex<Option<PendingPreview>>> = Arc::new(Mutex::new(None));
    let slot = Arc::clone(&pending_limit);
    let limit_timer: cu_service::recording::LimitTimer = Arc::new(move |_duration, expire| {
        *slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(expire);
        Box::new(())
    });
    let coordinator = preview_coordinator(
        root,
        Arc::new(shared_clock(&now_ms, 2)),
        &preview,
        Arc::new(TestPlatform::new()),
        preview_timer,
    )
    .with_limit_timer(limit_timer);
    let context = preview_context(&preview, &coordinator);
    let started = route_ok("recording.start", json!({"consent": true}), &context)?;
    let session_id = started_session_id(&started)?;
    let live = route_ok("preview.get", json!({"session_id": session_id}), &context)?;

    // Act: advance to the default 1800 s limit and fire the armed wakeup.
    now_ms.store(1_800_000, Ordering::SeqCst);
    let expire = pending_limit
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
        .ok_or_else(|| io::Error::other("the limit timer was not armed"))?;
    expire();
    let ended = route_ok("preview.get", json!({"session_id": session_id}), &context)?;

    // Assert
    assert_eq!(live["state"], json!("live"));
    assert_eq!(ended, json!({"ok": true, "state": "unavailable"}));
    Ok(())
}

fn assert_shutdown_finalise_clears_frame() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("recordings");
    let preview = PreviewStore::new();
    let (timer, _pending) = preview_timer_slot();
    let coordinator = preview_coordinator(
        root,
        Arc::new(mock_clock(2, 100)),
        &preview,
        Arc::new(TestPlatform::new()),
        timer,
    );
    let context = preview_context(&preview, &coordinator);
    let started = route_ok("recording.start", json!({"consent": true}), &context)?;
    let session_id = started_session_id(&started)?;
    let mut hook = RecordingHook::new(coordinator.clone());

    // Act
    hook.on_shutdown();
    let ended = route_ok("preview.get", json!({"session_id": session_id}), &context)?;

    // Assert
    assert_eq!(ended, json!({"ok": true, "state": "unavailable"}));
    Ok(())
}

fn assert_recovery_clears_frame() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("recordings");
    let session_id = "11111111-1111-4111-8111-111111111111";
    let directory = root.join(session_id);
    fs::create_dir_all(&directory)?;
    SessionMeta::started(session_id, 10, false, CONSENT_SOURCE_ADMIN)
        .write_to(&directory.join(SESSION_META_FILE))?;
    let preview = PreviewStore::new();
    preview.start_session(session_id);
    assert!(preview.put_frame(session_id, vec![0xFF, 0xD8, 1]));
    let options = RecordingPipelineOptions::new().with_preview(preview.clone());
    let coordinator =
        RecordingCoordinator::with_pipeline(root.clone(), Arc::new(mock_clock(0, 0)), options);
    let context = preview_context(&preview, &coordinator);
    let live = route_ok("preview.get", json!({"session_id": session_id}), &context)?;

    // Act
    let recovered = coordinator.recover_interrupted_sessions(false)?;
    let ended = route_ok("preview.get", json!({"session_id": session_id}), &context)?;

    // Assert
    assert_eq!(live["frame_base64"], json!(encode_base64(&[0xFF, 0xD8, 1])));
    assert_eq!(
        recovered.first().map(|meta| meta.id.as_str()),
        Some(session_id)
    );
    assert_eq!(ended, json!({"ok": true, "state": "unavailable"}));
    Ok(())
}

fn assert_capture_error_without_frame_stays_waiting() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("recordings");
    let preview = PreviewStore::new();
    let (timer, _pending) = preview_timer_slot();
    let mut capture = MockCapture::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(1)
        .returning(|_| Err(CaptureError::PermissionDenied));
    let coordinator = preview_coordinator(
        root,
        Arc::new(mock_clock(2, 100)),
        &preview,
        Arc::new(capture),
        timer,
    );
    let context = preview_context(&preview, &coordinator);

    // Act
    let started = route_ok("recording.start", json!({"consent": true}), &context)?;
    let session_id = started_session_id(&started)?;
    let waiting = route_ok("preview.get", json!({"session_id": session_id}), &context)?;
    let stopped = route_ok(
        "recording.stop",
        json!({"session_id": session_id}),
        &context,
    )?;

    // Assert
    assert_eq!(waiting, json!({"ok": true, "state": "waiting"}));
    assert_eq!(stopped["ok"], json!(true));
    Ok(())
}

fn assert_capture_error_keeps_prior_frame() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("recordings");
    let preview = PreviewStore::new();
    let (timer, pending) = preview_timer_slot();
    let mut capture = MockCapture::new();
    let mut sequence = mockall::Sequence::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Ok(capture_result(vec![0xFF, 0xD8, 5])));
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_| Err(CaptureError::PermissionDenied));
    let coordinator = preview_coordinator(
        root,
        Arc::new(mock_clock(2, 100)),
        &preview,
        Arc::new(capture),
        timer,
    );
    let context = preview_context(&preview, &coordinator);
    let started = route_ok("recording.start", json!({"consent": true}), &context)?;
    let session_id = started_session_id(&started)?;

    // Act: the tick capture fails with PermissionDenied.
    take_pending_preview(&pending)?();
    let live = route_ok("preview.get", json!({"session_id": session_id}), &context)?;
    let stopped = route_ok(
        "recording.stop",
        json!({"session_id": session_id}),
        &context,
    )?;

    // Assert
    assert_eq!(live["state"], json!("live"));
    assert_eq!(live["frame_base64"], json!(encode_base64(&[0xFF, 0xD8, 5])));
    assert_eq!(stopped["ok"], json!(true));
    Ok(())
}

fn assert_preview_get_never_captures_without_start() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("recordings");
    let preview = PreviewStore::new();
    let (timer, _pending) = preview_timer_slot();
    let mut capture = MockCapture::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(0);
    let coordinator = preview_coordinator(
        root,
        Arc::new(mock_clock(0, 0)),
        &preview,
        Arc::new(capture),
        timer,
    );
    let context = preview_context(&preview, &coordinator);

    // Act
    let waiting = route_ok("preview.get", json!({}), &context)?;
    let missing = route_ok("preview.get", json!({"session_id": "missing"}), &context)?;

    // Assert: MockCapture times(0) verifies both calls issue no capture.
    assert_eq!(waiting, json!({"ok": true, "state": "waiting"}));
    assert_eq!(missing, json!({"ok": true, "state": "unavailable"}));
    Ok(())
}

fn assert_preview_get_never_captures_while_live() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("recordings");
    let preview = PreviewStore::new();
    let (timer, _pending) = preview_timer_slot();
    let mut capture = MockCapture::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(1)
        .returning(|_| Ok(capture_result(vec![0xFF, 0xD8, 7])));
    let coordinator = preview_coordinator(
        root,
        Arc::new(mock_clock(2, 100)),
        &preview,
        Arc::new(capture),
        timer,
    );
    let context = preview_context(&preview, &coordinator);
    let started = route_ok("recording.start", json!({"consent": true}), &context)?;
    let session_id = started_session_id(&started)?;

    // Act: read preview.get several times; MockCapture allows only the one start capture.
    let first = route_ok("preview.get", json!({}), &context)?;
    let second = route_ok("preview.get", json!({"session_id": session_id}), &context)?;
    let stopped = route_ok(
        "recording.stop",
        json!({"session_id": session_id}),
        &context,
    )?;

    // Assert
    assert_eq!(
        first["frame_base64"],
        json!(encode_base64(&[0xFF, 0xD8, 7]))
    );
    assert_eq!(
        second["frame_base64"],
        json!(encode_base64(&[0xFF, 0xD8, 7]))
    );
    assert_eq!(stopped["ok"], json!(true));
    Ok(())
}

fn assert_over_cap_frame_not_stored() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("recordings");
    let preview = PreviewStore::new();
    let (timer, _pending) = preview_timer_slot();
    let mut frame = vec![0xFF, 0xD8];
    frame.resize(PREVIEW_MAX_FRAME_BYTES + 1, 0);
    let mut capture = MockCapture::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(display_request()))
        .times(1)
        .returning(move |_| Ok(capture_result(frame.clone())));
    let coordinator = preview_coordinator(
        root,
        Arc::new(mock_clock(2, 100)),
        &preview,
        Arc::new(capture),
        timer,
    );
    let context = preview_context(&preview, &coordinator);

    // Act
    let started = route_ok("recording.start", json!({"consent": true}), &context)?;
    let session_id = started_session_id(&started)?;
    let waiting = route_ok("preview.get", json!({"session_id": session_id}), &context)?;
    let stopped = route_ok(
        "recording.stop",
        json!({"session_id": session_id}),
        &context,
    )?;

    // Assert
    assert_eq!(waiting, json!({"ok": true, "state": "waiting"}));
    assert_eq!(stopped["ok"], json!(true));
    Ok(())
}

#[test]
fn rec19_preview_frame_producer() -> Result<(), Box<dyn std::error::Error>> {
    assert_start_serves_live_jpeg_and_stop_clears()?;
    assert_periodic_tick_recaptures()?;
    assert_limit_expiry_clears_frame()?;
    assert_shutdown_finalise_clears_frame()?;
    assert_recovery_clears_frame()?;
    assert_capture_error_without_frame_stays_waiting()?;
    assert_capture_error_keeps_prior_frame()?;
    assert_preview_get_never_captures_without_start()?;
    assert_preview_get_never_captures_while_live()?;
    assert_over_cap_frame_not_stored()?;
    Ok(())
}

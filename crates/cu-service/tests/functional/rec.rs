// SPDX-License-Identifier: LicenseRef-Proprietary

//! `rec16_service_consent`: service-enforced consent on `recording.start`,
//! the single live session and the `recording.*` admin ops (RT75).

use std::fs;
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use cu_core::clock::MockClock;
use cu_service::admin::{AdminContext, PreviewStore, route_op};
use cu_service::recording::RecordingCoordinator;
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
        recording: Some(coordinator.clone()),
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
    assert_eq!(meta["started_at_ms"], json!(1_700_000_000_000_u64));
    assert_eq!(meta["task_only"], json!(false));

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
    assert_eq!(meta["task_only"], json!(true));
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

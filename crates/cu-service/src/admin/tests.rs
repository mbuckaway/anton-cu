// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the preview frame store states, the admin op table and `status.get`.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::access::{
    AccessError, DESKTOP_ACCESS_FILE, DESKTOP_ACCESS_VERSION, DesktopAccessFile, SETTINGS_FILE,
    SETTINGS_VERSION, SettingsFile, atomic_write_json, read_json_versioned,
};
use cu_core::agentconfig::{
    AdapterError, AdapterKind, AgentDetection, AgentId, ApplyResult, Conflict, DetectionReport,
    Outcome, Ownership,
};
use cu_core::attachment::encode_base64;
use cu_core::clock::MockClock;
use cu_core::error::RecordingError;
use cu_core::platform::{MockPermissions, PermissionStatus};
use cu_core::uds::dispatch::ProtocolError;
use cu_core::update::check::{asset_url, signature_url};
use cu_core::update::env::UpdateEnv;
use cu_core::update::fake::FakeUpdatePlatform;
use cu_core::update::state::{RecoveryPhase, read_recovery_journal};
use cu_macos::permissions::{
    DEFAULT_TIMEOUT_MS, FullDiskAccessError, FullDiskAccessState, PermissionRuntime,
    PermissionSeams,
};
use cu_macos::safari_automation::ProbeState;
use cu_macos::webdriver::{WriteOutcome, WriteState};
use mockall::predicate::eq;
use serde_json::{Map, Value, json};

use crate::recording::{RecordingCoordinator, RecordingState, StatusReply};
use crate::update::UpdateManager;
use crate::watchdog::WatchdogStatus;

use super::{
    ADMIN_OPS, ADMIN_VERSION, AdminContext, AdminOp, DetectionCache, ERROR_ARGS_AGENTS,
    ERROR_ARGS_CONFIRM, ERROR_ARGS_ENABLED, ERROR_ARGS_GUIDE_KIND, ERROR_ARGS_LAUNCH_AT_LOGIN,
    ERROR_ARGS_MENU_BAR_ICON, ERROR_ARGS_NEEDS_AX, ERROR_ARGS_NEEDS_FDA, ERROR_ARGS_NEEDS_SCREEN,
    ERROR_ARGS_OBJECT, ERROR_ARGS_REFRESH, ERROR_ARGS_REFRESH_AGENTS, ERROR_ARGS_SESSION_ID,
    ERROR_ARGS_SESSION_ID_REQUIRED, ERROR_ARGS_SETTINGS_EMPTY, ERROR_ARGS_TASK_ONLY,
    ERROR_ARGS_TIMEOUT_MS, ERROR_ARGS_UPDATE_ASSET_URL, ERROR_ARGS_UPDATE_SHA256,
    ERROR_ARGS_UPDATE_SIGNATURE_URL, ERROR_ARGS_UPDATE_VERSION, ERROR_SAFARI_RESTART_REQUIRED,
    ERROR_UNSUPPORTED_OP, ERROR_WEBDRIVER_PLIST_DENIED, FROZEN_ADMIN_OPS, FULL_DISK_ACCESS_PANE,
    INPUT_MONITORING_NOT_REQUIRED, LATER_ADMIN_OPS, MockSafariAdmin, PreviewError, PreviewReply,
    PreviewState, PreviewStore, REASON_NOT_IMPLEMENTED, REASON_SAFARI_UNAVAILABLE,
    RESTART_DIALOG_BUTTONS, RESTART_DIALOG_TITLE, RuntimeStatus, SAFARI_PANE_REMOTE_AUTOMATION,
    SAFARI_PANE_WEB_DEVELOPER, SubsystemState, TCC_SERVICE_ALL_FILES, recording_status_map,
    route_op, safari_status_line, status_get,
};

fn allowed() -> bool {
    true
}

fn denied() -> bool {
    false
}

#[test]
fn test_admin_preview_get_explicit_sessions_for_each_state() {
    let store = PreviewStore::new();
    let missing = store
        .preview_get(Some("missing"), &allowed)
        .expect("allowed");
    assert_eq!(missing.state, PreviewState::Unavailable);
    assert_eq!(missing.frame_jpeg, None);

    store.start_session("live");
    assert_eq!(
        store
            .preview_get(Some("live"), &allowed)
            .expect("allowed")
            .state,
        PreviewState::Waiting
    );
    assert!(store.put_frame("live", vec![0xFF, 0xD8, 1]));
    assert_eq!(
        store.preview_get(Some("live"), &allowed).expect("allowed"),
        super::PreviewReply {
            state: PreviewState::Live,
            frame_jpeg: Some(vec![0xFF, 0xD8, 1]),
        }
    );
    assert!(store.put_frame("live", vec![0xFF]));
    assert_eq!(
        store
            .preview_get(Some("live"), &allowed)
            .expect("allowed")
            .state,
        PreviewState::Unavailable
    );
    assert!(store.put_frame("live", vec![0xFF, 0x00]));
    assert_eq!(
        store
            .preview_get(Some("live"), &allowed)
            .expect("allowed")
            .state,
        PreviewState::Unavailable
    );
    store.end_session("live");
    assert_eq!(
        store
            .preview_get(Some("live"), &allowed)
            .expect("allowed")
            .state,
        PreviewState::Unavailable
    );
    store.end_session("never-started");
    store.end_session("restarted");
    store.start_session("restarted");
    assert_eq!(store.live_session_count(), 1);
    assert_eq!(
        store
            .preview_get(Some("restarted"), &allowed)
            .expect("allowed")
            .state,
        PreviewState::Waiting
    );
}

#[test]
fn test_admin_preview_get_none_session_with_and_without_frame() {
    let store = PreviewStore::new();
    store.start_session("a-session");
    store.start_session("b-session");
    assert!(store.put_frame("a-session", vec![0xFF, 0xD8, 1]));
    assert!(store.put_frame("b-session", vec![0xFF, 0xD8, 2]));
    // The most recently started live session wins, not the lexicographically first.
    let live = store.preview_get(None, &allowed).expect("allowed");
    assert_eq!(live.state, PreviewState::Live);
    assert_eq!(live.frame_jpeg, Some(vec![0xFF, 0xD8, 2]));

    // Restarting a session makes it the most recently started live session.
    store.start_session("a-session");
    let restarted = store.preview_get(None, &allowed).expect("allowed");
    assert_eq!(restarted.frame_jpeg, Some(vec![0xFF, 0xD8, 1]));

    assert!(store.put_frame("b-session", vec![0xFF]));
    assert_eq!(
        store.preview_get(None, &allowed).expect("allowed").state,
        PreviewState::Live
    );
    store.end_session("a-session");
    let undecodable = store.preview_get(None, &allowed).expect("allowed");
    assert_eq!(undecodable.state, PreviewState::Unavailable);
    assert_eq!(undecodable.frame_jpeg, None);

    let waiting = PreviewStore::new();
    waiting.start_session("waiting");
    assert_eq!(
        waiting.preview_get(None, &allowed).expect("allowed").state,
        PreviewState::Waiting
    );
}

#[test]
fn test_admin_preview_put_frame_non_live_and_gate_refusal() {
    let store = PreviewStore::new();
    assert!(!store.put_frame("missing", vec![0xFF, 0xD8]));
    assert_eq!(
        store.preview_get(Some("missing"), &denied),
        Err(PreviewError::Refused)
    );
    assert_eq!(store.preview_get(None, &denied), Err(PreviewError::Refused));
}

#[test]
fn test_admin_preview_get_value_ok_frame_state_and_refusal() {
    let store = PreviewStore::new();
    store.start_session("live");
    let frame = vec![0xFF, 0xD8, 3];
    assert!(store.put_frame("live", frame.clone()));
    let live = store.preview_get_value(Some("live"), &allowed);
    assert_eq!(live["ok"], json!(true));
    assert_eq!(live["state"], json!("live"));
    assert_eq!(live["frame_base64"], json!(encode_base64(&frame)));

    store.start_session("waiting");
    let waiting = store.preview_get_value(Some("waiting"), &allowed);
    assert_eq!(waiting["ok"], json!(true));
    assert_eq!(waiting["state"], json!("waiting"));
    assert!(waiting.get("frame_base64").is_none());

    let unavailable = store.preview_get_value(Some("missing"), &allowed);
    assert_eq!(unavailable["state"], json!("unavailable"));
    assert!(unavailable.get("frame_base64").is_none());

    let refused = store.preview_get_value(Some("live"), &denied);
    assert_eq!(
        refused,
        json!({
            "ok": false,
            "error_code": "unauthorized",
            "error": "preview.get requires an admin-tier peer",
        })
    );
    assert_eq!(PreviewState::Live.as_str(), "live");
    assert_eq!(PreviewState::Waiting.as_str(), "waiting");
    assert_eq!(PreviewState::Unavailable.as_str(), "unavailable");
}

#[test]
fn test_admin_preview_shared_store_clones_share_one_instance()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let store = PreviewStore::shared();
    let writer = store.clone();
    let reader = store.clone();
    let separate = PreviewStore::default();

    // Act
    writer.start_session("shared");
    assert!(writer.put_frame("shared", vec![0xFF, 0xD8, 7]));
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        let reader_ref = &reader;
        scope.spawn(move || {
            let _ = sender.send(reader_ref.preview_get(Some("shared"), &allowed));
        });
    });
    let reply = receiver.recv()?;

    // Assert
    assert_eq!(
        reply,
        Ok(super::PreviewReply {
            state: PreviewState::Live,
            frame_jpeg: Some(vec![0xFF, 0xD8, 7]),
        })
    );
    assert_eq!(reader.live_session_count(), 1);
    assert_eq!(separate.live_session_count(), 0);
    Ok(())
}

fn assert_memory_only(root: &Path) {
    assert_eq!(
        std::fs::read_dir(root)
            .expect("read temp state root")
            .count(),
        0
    );
}

fn reply(state: PreviewState, frame: Option<Vec<u8>>) -> PreviewReply {
    PreviewReply {
        state,
        frame_jpeg: frame,
    }
}

fn allowed_preview(store: &PreviewStore, session: Option<&str>) -> PreviewReply {
    store
        .preview_get(session, &allowed)
        .expect("allowed preview get")
}

fn check_states_without_frames(store: &PreviewStore, root: &Path) {
    // Empty store with no live session reads waiting.
    assert_eq!(
        allowed_preview(store, None),
        reply(PreviewState::Waiting, None)
    );
    assert_memory_only(root);

    // An absent session reads unavailable.
    assert_eq!(
        allowed_preview(store, Some("absent")),
        reply(PreviewState::Unavailable, None)
    );
    assert_memory_only(root);

    // A tool-tier peer is refused.
    assert_eq!(
        store.preview_get(Some("absent"), &denied),
        Err(PreviewError::Refused)
    );
    assert_memory_only(root);
    assert_eq!(store.preview_get(None, &denied), Err(PreviewError::Refused));
    assert_memory_only(root);

    // A live session with no frame reads waiting.
    store.start_session("session-a");
    assert_memory_only(root);
    assert_eq!(
        allowed_preview(store, Some("session-a")),
        reply(PreviewState::Waiting, None)
    );
    assert_memory_only(root);
}

fn check_frames_and_sessions(store: &PreviewStore, root: &Path) {
    // The first frame reads live.
    let first = vec![0xFF, 0xD8, 0x01];
    assert!(store.put_frame("session-a", first.clone()));
    assert_memory_only(root);
    assert_eq!(
        allowed_preview(store, Some("session-a")),
        reply(PreviewState::Live, Some(first))
    );
    assert_memory_only(root);

    // A second frame for the same session replaces the first.
    let latest = vec![0xFF, 0xD8, 0x02];
    assert!(store.put_frame("session-a", latest.clone()));
    assert_memory_only(root);
    assert_eq!(
        allowed_preview(store, Some("session-a")),
        reply(PreviewState::Live, Some(latest.clone()))
    );
    assert_memory_only(root);

    // Two live sessions do not overwrite each other.
    store.start_session("session-b");
    assert_memory_only(root);
    let frame_b = vec![0xFF, 0xD8, 0x03];
    assert!(store.put_frame("session-b", frame_b.clone()));
    assert_memory_only(root);
    assert_eq!(
        allowed_preview(store, Some("session-a")),
        reply(PreviewState::Live, Some(latest))
    );
    assert_memory_only(root);
    assert_eq!(
        allowed_preview(store, Some("session-b")),
        reply(PreviewState::Live, Some(frame_b))
    );
    assert_memory_only(root);
    assert_eq!(store.live_session_count(), 2);

    // An undecodable frame reads unavailable.
    assert!(store.put_frame("session-a", vec![0xFF]));
    assert_memory_only(root);
    assert_eq!(
        allowed_preview(store, Some("session-a")),
        reply(PreviewState::Unavailable, None)
    );
    assert_memory_only(root);
}

fn check_clear_on_end(store: &PreviewStore, root: &Path) {
    // Restore a valid frame so the end clears real frame content.
    let frame_a = vec![0xFF, 0xD8, 0x04];
    assert!(store.put_frame("session-a", frame_a.clone()));
    assert_memory_only(root);
    assert_eq!(
        allowed_preview(store, Some("session-a")),
        reply(PreviewState::Live, Some(frame_a))
    );
    assert_memory_only(root);

    // An ended session reads unavailable, never a stale frame.
    store.end_session("session-a");
    assert_memory_only(root);
    assert_eq!(
        allowed_preview(store, Some("session-a")),
        reply(PreviewState::Unavailable, None)
    );
    assert_memory_only(root);
    assert!(!store.put_frame("session-a", vec![0xFF, 0xD8, 0x05]));
    assert_memory_only(root);
    assert_eq!(
        allowed_preview(store, Some("session-a")),
        reply(PreviewState::Unavailable, None)
    );
    assert_eq!(store.live_session_count(), 1);
    assert_eq!(
        allowed_preview(store, None),
        reply(PreviewState::Live, Some(vec![0xFF, 0xD8, 0x03]))
    );
    assert_memory_only(root);

    // Ending the last live session returns the store to waiting.
    store.end_session("session-b");
    assert_memory_only(root);
    assert_eq!(
        allowed_preview(store, Some("session-b")),
        reply(PreviewState::Unavailable, None)
    );
    assert_memory_only(root);
    assert_eq!(
        allowed_preview(store, None),
        reply(PreviewState::Waiting, None)
    );
    assert_eq!(store.live_session_count(), 0);
    assert_memory_only(root);
}

#[test]
fn rt34_preview_frame_store() {
    // Arrange: a memory-only store beside a temporary state root it never writes.
    let state_root = tempfile::tempdir().expect("temp state root");
    let root = state_root.path();
    let store = PreviewStore::new();

    // Act and assert: walk the full lifecycle and inspect the state root each step.
    check_states_without_frames(&store, root);
    check_frames_and_sessions(&store, root);
    check_clear_on_end(&store, root);
}

#[test]
fn test_admin_decodable_jpeg_checks_magic_and_length() {
    // Arrange / Act
    let empty = super::decodable_jpeg(&[]);
    let one = super::decodable_jpeg(&[0xFF]);
    let wrong = super::decodable_jpeg(&[0x00, 0xD8]);
    let valid = super::decodable_jpeg(&[0xFF, 0xD8, 0x00]);

    // Assert
    assert_eq!((empty, one, wrong, valid), (false, false, false, true));
}

fn unlanded_value(op: &str) -> Value {
    json!({
        "ok": false,
        "op": op,
        "state": SubsystemState::Unavailable.as_str(),
        "reason": REASON_NOT_IMPLEMENTED,
        "error": format!("{op} is not implemented in this runtime"),
    })
}

fn route_value(op: &str, object: &Map<String, Value>, context: &AdminContext<'_>) -> Value {
    route_op(op, object, context).expect("the admin op routes")
}

fn assert_ops_unlanded(context: &AdminContext<'_>, ops: &[&str]) {
    let empty = Map::new();
    for op in ops {
        assert_eq!(route_value(op, &empty, context), unlanded_value(op));
    }
}

fn status_with_permissions(accessibility: bool, screen_recording: bool) -> Value {
    let store = PreviewStore::new();
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .return_const(PermissionStatus {
            accessibility,
            screen_recording,
        });
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: Some(&permissions),
        permission_runtime: None,
        preview: &store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };
    status_get(&context, &Map::new()).expect("status get")
}

fn assert_frozen_ops_parse_and_round_trip() {
    let mut seen = BTreeSet::new();
    for name in FROZEN_ADMIN_OPS {
        let parsed = AdminOp::parse(name);
        assert_eq!(parsed.map(AdminOp::as_str), Some(*name));
        seen.insert(*name);
    }
    assert_eq!(seen.len(), FROZEN_ADMIN_OPS.len());
    assert_eq!(seen.len(), 17);
}

fn assert_preview_invalid_session_id(session_id: Value) {
    let store = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };
    let mut object = Map::new();
    object.insert("args".to_owned(), json!({"session_id": session_id}));
    assert_eq!(
        route_op("preview.get", &object, &context),
        Err(ProtocolError::invalid_request(ERROR_ARGS_SESSION_ID))
    );
}

#[test]
fn test_admin_op_tables_are_the_frozen_11_and_17() {
    assert_eq!(
        ADMIN_OPS,
        &[
            "status.get",
            "permissions.ensure",
            "permissions.guide",
            "desktop_access.set",
            "preview.get",
            "recording.start",
            "recording.stop",
            "recording.discard",
            "recording.status",
            "update.check",
            "update.prepare",
        ][..]
    );
    assert_eq!(
        LATER_ADMIN_OPS,
        &[
            "settings.get",
            "settings.set",
            "mcp.safari.get",
            "mcp.safari.set",
            "mcp.safari.check",
            "mcp.safari.enable",
        ][..]
    );
    assert_eq!(
        FROZEN_ADMIN_OPS,
        &[
            "status.get",
            "settings.get",
            "settings.set",
            "permissions.ensure",
            "permissions.guide",
            "desktop_access.set",
            "preview.get",
            "mcp.safari.get",
            "mcp.safari.set",
            "mcp.safari.check",
            "mcp.safari.enable",
            "recording.start",
            "recording.stop",
            "recording.discard",
            "recording.status",
            "update.check",
            "update.prepare",
        ][..]
    );
    assert_eq!(ADMIN_OPS.len(), 11);
    assert_eq!(LATER_ADMIN_OPS.len(), 6);
    assert_eq!(FROZEN_ADMIN_OPS.len(), 17);
    assert_eq!(ADMIN_VERSION, 1);
}

#[test]
fn test_admin_op_as_str_returns_each_wire_name() {
    assert_eq!(AdminOp::StatusGet.as_str(), "status.get");
    assert_eq!(AdminOp::PermissionsEnsure.as_str(), "permissions.ensure");
    assert_eq!(AdminOp::PermissionsGuide.as_str(), "permissions.guide");
    assert_eq!(AdminOp::DesktopAccessSet.as_str(), "desktop_access.set");
    assert_eq!(AdminOp::PreviewGet.as_str(), "preview.get");
    assert_eq!(AdminOp::RecordingStart.as_str(), "recording.start");
    assert_eq!(AdminOp::RecordingStop.as_str(), "recording.stop");
    assert_eq!(AdminOp::RecordingDiscard.as_str(), "recording.discard");
    assert_eq!(AdminOp::RecordingStatus.as_str(), "recording.status");
    assert_eq!(AdminOp::UpdateCheck.as_str(), "update.check");
    assert_eq!(AdminOp::UpdatePrepare.as_str(), "update.prepare");
    assert_eq!(AdminOp::SettingsGet.as_str(), "settings.get");
    assert_eq!(AdminOp::SettingsSet.as_str(), "settings.set");
    assert_eq!(AdminOp::McpSafariGet.as_str(), "mcp.safari.get");
    assert_eq!(AdminOp::McpSafariSet.as_str(), "mcp.safari.set");
    assert_eq!(AdminOp::McpSafariCheck.as_str(), "mcp.safari.check");
    assert_eq!(AdminOp::McpSafariEnable.as_str(), "mcp.safari.enable");
}

#[test]
fn test_admin_op_parse_round_trips_every_frozen_name() {
    assert_frozen_ops_parse_and_round_trip();
}

#[test]
fn test_admin_op_parse_rejects_names_outside_the_frozen_set() {
    assert_eq!(AdminOp::parse("bogus"), None);
    assert_eq!(AdminOp::parse(""), None);
    assert_eq!(AdminOp::parse("status"), None);
    assert_eq!(AdminOp::parse("status.get "), None);
    assert_eq!(AdminOp::parse("Status.get"), None);
    assert_eq!(AdminOp::parse("mcp.safari.remove"), None);
}

#[test]
fn test_admin_route_op_unknown_op_returns_invalid_request() {
    let store = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };
    let empty = Map::new();
    assert_eq!(
        route_op("bogus", &empty, &context),
        Err(ProtocolError::invalid_request(ERROR_UNSUPPORTED_OP))
    );
    assert_eq!(ERROR_UNSUPPORTED_OP, "unsupported admin op");
}

#[test]
fn test_admin_status_get_reports_runtime_permissions_and_honest_states() {
    let store = PreviewStore::new();
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .return_const(PermissionStatus {
            accessibility: true,
            screen_recording: false,
        });
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: Some(&permissions),
        permission_runtime: None,
        preview: &store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };

    let value = status_get(&context, &Map::new()).expect("status get");

    assert_eq!(
        value,
        json!({
            "ok": true,
            "runtime_version": "0.1.0",
            "status": "listening",
            "permissions": {
                "state": "available",
                "accessibility": true,
                "screen_recording": false,
                "input_monitoring": INPUT_MONITORING_NOT_REQUIRED,
                "full_disk_access": "unknown",
            },
            "desktop_access": {"state": "unknown"},
            "agents": {"state": "unknown"},
            "recording": {"state": "idle"},
            "update": {"state": "unknown"},
        })
    );
}

#[test]
fn test_admin_status_get_permissions_both_granted() {
    let value = status_with_permissions(true, true);
    assert_eq!(
        value["permissions"],
        json!({
            "state": "available",
            "accessibility": true,
            "screen_recording": true,
            "input_monitoring": INPUT_MONITORING_NOT_REQUIRED,
            "full_disk_access": "unknown",
        })
    );
}

#[test]
fn test_admin_status_get_permissions_accessibility_only() {
    let value = status_with_permissions(true, false);
    assert_eq!(
        value["permissions"],
        json!({
            "state": "available",
            "accessibility": true,
            "screen_recording": false,
            "input_monitoring": INPUT_MONITORING_NOT_REQUIRED,
            "full_disk_access": "unknown",
        })
    );
}

#[test]
fn test_admin_status_get_permissions_screen_recording_only() {
    let value = status_with_permissions(false, true);
    assert_eq!(
        value["permissions"],
        json!({
            "state": "available",
            "accessibility": false,
            "screen_recording": true,
            "input_monitoring": INPUT_MONITORING_NOT_REQUIRED,
            "full_disk_access": "unknown",
        })
    );
}

#[test]
fn test_admin_status_get_permissions_both_denied() {
    let value = status_with_permissions(false, false);
    assert_eq!(
        value["permissions"],
        json!({
            "state": "available",
            "accessibility": false,
            "screen_recording": false,
            "input_monitoring": INPUT_MONITORING_NOT_REQUIRED,
            "full_disk_access": "unknown",
        })
    );
}

#[test]
fn test_admin_status_get_permissions_seam_reports_full_disk_access_unknown() {
    let value = status_with_permissions(true, true);
    assert_eq!(value["permissions"]["full_disk_access"], json!("unknown"));
}

#[test]
fn test_admin_status_get_without_permission_seam_reports_unavailable() {
    let store = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };

    let value = status_get(&context, &Map::new()).expect("status get");

    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["runtime_version"], json!("0.1.0"));
    assert_eq!(value["permissions"], json!({"state": "unavailable"}));
}

#[test]
fn test_admin_subsystem_state_as_str_covers_every_variant() {
    assert_eq!(SubsystemState::Available.as_str(), "available");
    assert_eq!(SubsystemState::Unknown.as_str(), "unknown");
    assert_eq!(SubsystemState::Idle.as_str(), "idle");
    assert_eq!(SubsystemState::Unavailable.as_str(), "unavailable");
}

#[test]
fn test_admin_runtime_status_as_str_is_listening() {
    assert_eq!(RuntimeStatus::Listening.as_str(), "listening");
}

#[test]
fn test_admin_route_op_re5_unlanded_ops_return_typed_unavailable() {
    let store = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };
    let unlanded = [
        "permissions.ensure",
        "permissions.guide",
        "desktop_access.set",
        "recording.start",
        "recording.stop",
        "recording.discard",
        "recording.status",
        "update.check",
        "update.prepare",
    ];

    assert_ops_unlanded(&context, &unlanded);
}

#[test]
fn test_admin_route_op_settings_without_state_root_and_safari_ops_return_typed_unavailable() {
    let store = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };
    let settings_without_root = ["settings.get", "settings.set"];
    assert_ops_unlanded(&context, &settings_without_root);
    for op in [
        "mcp.safari.get",
        "mcp.safari.set",
        "mcp.safari.check",
        "mcp.safari.enable",
    ] {
        let value = route_value(op, &Map::new(), &context);
        assert_eq!(value["ok"], json!(false));
        assert_eq!(value["reason"], json!(REASON_SAFARI_UNAVAILABLE));
    }
}

#[test]
fn test_admin_route_op_preview_get_without_args_returns_waiting() {
    let store = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };
    let empty = Map::new();

    assert_eq!(
        route_value("preview.get", &empty, &context),
        json!({"ok": true, "state": "waiting"})
    );
}

#[test]
fn test_admin_route_op_preview_get_non_object_args_ignores_session_id() {
    let store = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };
    let mut object = Map::new();
    object.insert("args".to_owned(), json!("not-an-object"));

    assert_eq!(
        route_value("preview.get", &object, &context),
        json!({"ok": true, "state": "waiting"})
    );
}

#[test]
fn test_admin_route_op_preview_get_explicit_live_returns_frame() {
    let store = PreviewStore::new();
    store.start_session("s1");
    assert!(store.put_frame("s1", vec![0xFF, 0xD8, 1]));
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };
    let mut object = Map::new();
    object.insert("args".to_owned(), json!({"session_id": "s1"}));

    assert_eq!(
        route_value("preview.get", &object, &context),
        json!({
            "ok": true,
            "state": "live",
            "frame_base64": encode_base64(&[0xFF, 0xD8, 1]),
        })
    );
}

#[test]
fn test_admin_route_op_preview_get_explicit_absent_returns_unavailable() {
    let store = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };
    let mut object = Map::new();
    object.insert("args".to_owned(), json!({"session_id": "missing"}));

    assert_eq!(
        route_value("preview.get", &object, &context),
        json!({"ok": true, "state": "unavailable"})
    );
}

#[test]
fn test_admin_route_op_preview_get_numeric_session_id_returns_invalid_request() {
    assert_preview_invalid_session_id(json!(7));
}

#[test]
fn test_admin_route_op_preview_get_null_session_id_returns_invalid_request() {
    assert_preview_invalid_session_id(Value::Null);
}

#[test]
fn test_admin_runtime_status_covers_every_variant() {
    assert_eq!(RuntimeStatus::Listening.as_str(), "listening");
    assert_eq!(RuntimeStatus::Stopped.as_str(), "stopped");
    assert_eq!(RuntimeStatus::Rebinding.as_str(), "rebinding");
    assert_eq!(RuntimeStatus::Disabled.as_str(), "disabled");
    assert_eq!(
        RuntimeStatus::from_watchdog(Some(WatchdogStatus::Listening)),
        RuntimeStatus::Listening
    );
    assert_eq!(
        RuntimeStatus::from_watchdog(Some(WatchdogStatus::Stopped)),
        RuntimeStatus::Stopped
    );
    assert_eq!(
        RuntimeStatus::from_watchdog(Some(WatchdogStatus::Rebinding)),
        RuntimeStatus::Rebinding
    );
    assert_eq!(RuntimeStatus::from_watchdog(None), RuntimeStatus::Disabled);
}

fn status_for_watchdog(watchdog_status: Option<WatchdogStatus>) -> Value {
    let store = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &store,
        watchdog_status,
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };
    status_get(&context, &Map::new()).expect("status get")["status"].clone()
}

#[test]
fn test_admin_status_get_reports_each_watchdog_status() {
    assert_eq!(
        status_for_watchdog(Some(WatchdogStatus::Listening)),
        json!("listening")
    );
    assert_eq!(
        status_for_watchdog(Some(WatchdogStatus::Stopped)),
        json!("stopped")
    );
    assert_eq!(
        status_for_watchdog(Some(WatchdogStatus::Rebinding)),
        json!("rebinding")
    );
    assert_eq!(status_for_watchdog(None), json!("disabled"));
}

fn safari_context<'a>(store: &'a PreviewStore, safari: &'a MockSafariAdmin) -> AdminContext<'a> {
    AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: Some(safari),
        recording: None,
        update: None,
    }
}

fn detection(agent: AgentId, ownership: Ownership, diff: Option<&str>) -> AgentDetection {
    AgentDetection {
        agent,
        host_path: Path::new("/tmp/host").to_path_buf(),
        adapter: agent.adapter(),
        ownership,
        owned: ownership == Ownership::Equivalent,
        enabled: ownership == Ownership::Equivalent,
        diff: diff.map(str::to_owned),
        copy_only: false,
        error: None,
    }
}

fn apply_written(agent: AgentId, journal: &str) -> ApplyResult {
    ApplyResult {
        agent,
        path: Path::new("/tmp/host").to_path_buf(),
        outcome: Outcome::Written,
        journal_id: Some(journal.to_owned()),
    }
}

#[test]
fn mcp_safari_get_reports_ownership() {
    // Arrange
    let store = PreviewStore::new();
    let report = DetectionReport {
        agents: vec![
            detection(AgentId::Codex, Ownership::Equivalent, None),
            detection(AgentId::Gemini, Ownership::Conflict, Some("- old\n+ new")),
        ],
    };
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_detect()
        .times(1)
        .returning(move || report.clone());
    let context = safari_context(&store, &safari);

    // Act
    let value = route_value("mcp.safari.get", &Map::new(), &context);

    // Assert
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["enabled"], json!(true));
    let agents = value["agents"].as_array().expect("agents array");
    assert_eq!(agents.len(), 2);
    assert_eq!(agents[0]["agent"], json!("codex"));
    assert_eq!(agents[0]["ownership"], json!("equivalent"));
    assert_eq!(agents[0]["owned"], json!(true));
    assert_eq!(agents[0]["adapter"], json!(AdapterKind::CodexToml.as_str()));
    assert_eq!(agents[1]["ownership"], json!("conflict"));
    assert_eq!(agents[1]["diff"], json!("- old\n+ new"));
    let status = value["status"].as_str().expect("status string");
    assert!(status.contains(SAFARI_PANE_WEB_DEVELOPER));
    assert!(status.contains(SAFARI_PANE_REMOTE_AUTOMATION));
    assert!(status.contains("Codex"));
    assert_eq!(
        value["panes"]["remote_automation"],
        json!(SAFARI_PANE_REMOTE_AUTOMATION)
    );
}

#[test]
fn mcp_safari_set_writes_detected_agents_only() {
    // Arrange
    let store = PreviewStore::new();
    let report = DetectionReport {
        agents: vec![
            detection(AgentId::Codex, Ownership::Absent, None),
            detection(AgentId::KimiCode, Ownership::Absent, None),
        ],
    };
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_refresh_detection()
        .times(1)
        .returning(move || report.clone());
    safari
        .expect_apply_agent()
        .with(eq(AgentId::Codex), eq(true))
        .times(1)
        .returning(|agent, _| Ok(apply_written(agent, "agent-setup-1")));
    safari
        .expect_apply_agent()
        .with(eq(AgentId::KimiCode), eq(true))
        .times(1)
        .returning(|agent, _| Ok(apply_written(agent, "agent-setup-2")));
    let context = safari_context(&store, &safari);
    let mut object = Map::new();
    object.insert("args".to_owned(), json!({"enabled": true}));

    // Act
    let value = route_value("mcp.safari.set", &object, &context);

    // Assert
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["enabled"], json!(true));
    assert_eq!(value["journal_id"], json!("agent-setup-1"));
    let agents = value["agents"].as_array().expect("agents array");
    assert_eq!(agents.len(), 2);
    assert_eq!(agents[0]["outcome"], json!("written"));
    assert_eq!(agents[1]["outcome"], json!("written"));
}

#[test]
fn mcp_safari_set_refuses_conflict_with_diff() {
    // Arrange
    let store = PreviewStore::new();
    let report = DetectionReport {
        agents: vec![
            detection(AgentId::Codex, Ownership::Conflict, Some("- old\n+ new")),
            detection(AgentId::KimiCode, Ownership::Absent, None),
        ],
    };
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_refresh_detection()
        .times(1)
        .returning(move || report.clone());
    safari
        .expect_apply_agent()
        .with(eq(AgentId::Codex), eq(true))
        .times(1)
        .returning(|agent, _| {
            Err(AdapterError::Conflict(Conflict::new(
                agent,
                "- old\n+ new".to_owned(),
            )))
        });
    safari
        .expect_apply_agent()
        .with(eq(AgentId::KimiCode), eq(true))
        .times(1)
        .returning(|agent, _| Ok(apply_written(agent, "agent-setup-2")));
    let context = safari_context(&store, &safari);
    let mut object = Map::new();
    object.insert("args".to_owned(), json!({"enabled": true}));

    // Act
    let value = route_value("mcp.safari.set", &object, &context);

    // Assert
    let agents = value["agents"].as_array().expect("agents array");
    assert_eq!(agents[0]["outcome"], json!("conflict"));
    assert_eq!(agents[0]["refused"], json!(true));
    assert_eq!(agents[0]["diff"], json!("- old\n+ new"));
    assert_eq!(agents[1]["outcome"], json!("written"));
}

#[test]
fn mcp_safari_set_agents_filter_skips_absent_and_reports_refusals() {
    // Arrange
    let store = PreviewStore::new();
    let report = DetectionReport {
        agents: vec![detection(AgentId::Codex, Ownership::Absent, None)],
    };
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_refresh_detection()
        .times(1)
        .returning(move || report.clone());
    safari
        .expect_apply_agent()
        .with(eq(AgentId::Codex), eq(false))
        .times(1)
        .returning(|agent, _| {
            Ok(ApplyResult {
                agent,
                path: Path::new("/tmp/host").to_path_buf(),
                outcome: Outcome::Removed,
                journal_id: None,
            })
        });
    let context = safari_context(&store, &safari);
    let mut object = Map::new();
    object.insert(
        "args".to_owned(),
        json!({"enabled": false, "agents": ["codex", "gemini"]}),
    );

    // Act
    let value = route_value("mcp.safari.set", &object, &context);

    // Assert
    let agents = value["agents"].as_array().expect("agents array");
    assert_eq!(agents.len(), 2);
    assert_eq!(agents[0]["outcome"], json!("removed"));
    assert_eq!(agents[1]["agent"], json!("gemini"));
    assert_eq!(agents[1]["outcome"], json!("skipped_absent"));
}

#[test]
fn mcp_safari_set_reports_other_adapter_refusal() {
    // Arrange
    let store = PreviewStore::new();
    let report = DetectionReport {
        agents: vec![detection(AgentId::ClaudeCode, Ownership::Absent, None)],
    };
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_refresh_detection()
        .times(1)
        .returning(move || report.clone());
    safari
        .expect_apply_agent()
        .with(eq(AgentId::ClaudeCode), eq(true))
        .times(1)
        .returning(|_, _| Err(AdapterError::MissingCli));
    let context = safari_context(&store, &safari);
    let mut object = Map::new();
    object.insert("args".to_owned(), json!({"enabled": true}));

    // Act
    let value = route_value("mcp.safari.set", &object, &context);

    // Assert
    assert_eq!(value["agents"][0]["outcome"], json!("refused"));
    assert_eq!(
        value["agents"][0]["error"],
        json!("the agent CLI is not on PATH")
    );
}

#[test]
fn mcp_safari_check_is_user_initiated() {
    // Arrange
    let store = PreviewStore::new();
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_probe()
        .times(1)
        .return_const(ProbeState::Disabled);
    let context = safari_context(&store, &safari);

    // Act
    let value = route_value("mcp.safari.check", &Map::new(), &context);

    // Assert
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["state"], json!("disabled"));
    assert_eq!(value["label"], json!("Disabled"));
    assert_eq!(value["user_initiated"], json!(true));
}

#[test]
fn mcp_safari_enable_running_safari_gets_dialog_not_probe() {
    // Arrange
    let store = PreviewStore::new();
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_write_webdriver()
        .with(eq(true))
        .times(1)
        .return_const(WriteOutcome {
            state: WriteState::Written,
            journal_id: Some("journal-1".to_owned()),
            restart_required: true,
            recovery: None,
        });
    let context = safari_context(&store, &safari);
    let mut object = Map::new();
    object.insert("args".to_owned(), json!({"enabled": true}));

    // Act
    let value = route_value("mcp.safari.enable", &object, &context);

    // Assert
    assert_eq!(value["ok"], json!(false));
    assert_eq!(value["error_code"], json!(ERROR_SAFARI_RESTART_REQUIRED));
    assert_eq!(value["state"], json!("written"));
    assert_eq!(value["safari_restart_required"], json!(true));
    assert_eq!(value["journal_id"], json!("journal-1"));
    assert_eq!(value["dialog"]["title"], json!(RESTART_DIALOG_TITLE));
    assert_eq!(
        value["dialog"]["buttons"],
        json!(RESTART_DIALOG_BUTTONS.to_vec())
    );
}

#[test]
fn mcp_safari_enable_restart_dialog_and_forbidden_command_scan() {
    // Arrange
    let store = PreviewStore::new();
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_write_webdriver()
        .with(eq(true))
        .times(1)
        .return_const(WriteOutcome {
            state: WriteState::Written,
            journal_id: Some("journal-1".to_owned()),
            restart_required: true,
            recovery: None,
        });
    let context = safari_context(&store, &safari);
    let mut object = Map::new();
    object.insert("args".to_owned(), json!({"enabled": true}));

    // Act
    let value = route_value("mcp.safari.enable", &object, &context);
    let webdriver_source = include_str!("../../../cu-macos/src/webdriver.rs");
    let admin_source = include_str!("../admin.rs");

    // Assert: the response offers Open Safari and carries no quit action.
    assert_eq!(value.get("quit"), None);
    assert_eq!(
        value["dialog"]["buttons"],
        json!(RESTART_DIALOG_BUTTONS.to_vec())
    );
    assert_eq!(
        value["dialog"]["buttons"][2],
        json!("Open Safari"),
        "the user opens Safari from the dialog"
    );
    assert!(!webdriver_source.contains("terminate"));
    assert!(!admin_source.contains("terminate"));
    assert!(!webdriver_source.contains(concat!("--", "enable")));
    assert!(!admin_source.contains(concat!("--", "enable")));
    assert!(!webdriver_source.contains(concat!("su", "do")));
    assert!(!admin_source.contains(concat!("su", "do")));
    assert!(!webdriver_source.contains(concat!("container", " preferences")));
    assert!(!admin_source.contains(concat!("container", " preferences")));
}

#[test]
fn mcp_safari_enable_maps_denied_and_refused_outcomes() {
    // Arrange
    let store = PreviewStore::new();
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_write_webdriver()
        .with(eq(true))
        .times(1)
        .return_const(WriteOutcome {
            state: WriteState::Denied,
            journal_id: Some("journal-2".to_owned()),
            restart_required: false,
            recovery: Some(ERROR_WEBDRIVER_PLIST_DENIED.to_owned()),
        });
    safari
        .expect_write_webdriver()
        .with(eq(false))
        .times(1)
        .return_const(WriteOutcome {
            state: WriteState::Refused,
            journal_id: None,
            restart_required: false,
            recovery: None,
        });
    let context = safari_context(&store, &safari);
    let mut enabled = Map::new();
    enabled.insert("args".to_owned(), json!({"enabled": true}));
    let mut disabled = Map::new();
    disabled.insert("args".to_owned(), json!({"enabled": false}));

    // Act
    let denied = route_value("mcp.safari.enable", &enabled, &context);
    let refused = route_value("mcp.safari.enable", &disabled, &context);

    // Assert
    assert_eq!(denied["ok"], json!(false));
    assert_eq!(denied["error_code"], json!(ERROR_WEBDRIVER_PLIST_DENIED));
    assert_eq!(denied["state"], json!("denied"));
    assert_eq!(
        denied["recovery"]["error_code"],
        json!(ERROR_WEBDRIVER_PLIST_DENIED)
    );
    assert_eq!(denied["recovery"]["pane"], json!(FULL_DISK_ACCESS_PANE));
    assert_eq!(refused["ok"], json!(false));
    assert_eq!(refused["state"], json!("refused"));
    assert!(refused.get("error_code").is_none());
}

#[test]
fn mcp_safari_enable_success_without_restart_is_ok() {
    // Arrange
    let store = PreviewStore::new();
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_write_webdriver()
        .with(eq(false))
        .times(1)
        .return_const(WriteOutcome {
            state: WriteState::Removed,
            journal_id: Some("journal-3".to_owned()),
            restart_required: false,
            recovery: None,
        });
    let context = safari_context(&store, &safari);
    let mut object = Map::new();
    object.insert("args".to_owned(), json!({"enabled": false}));

    // Act
    let value = route_value("mcp.safari.enable", &object, &context);

    // Assert
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["state"], json!("removed"));
    assert_eq!(value["safari_restart_required"], json!(false));
    assert_eq!(value["journal_id"], json!("journal-3"));
}

#[test]
fn mcp_safari_args_validation_rejects_malformed_values() {
    // Arrange
    let store = PreviewStore::new();
    let safari = MockSafariAdmin::new();
    let context = safari_context(&store, &safari);

    // Act
    let missing = route_op("mcp.safari.set", &Map::new(), &context);
    let mut non_bool = Map::new();
    non_bool.insert("args".to_owned(), json!({"enabled": "yes"}));
    let wrong_type = route_op("mcp.safari.enable", &non_bool, &context);
    let mut bad_agents = Map::new();
    bad_agents.insert(
        "args".to_owned(),
        json!({"enabled": true, "agents": "codex"}),
    );
    let agents_type = route_op("mcp.safari.set", &bad_agents, &context);
    let mut unknown_agent = Map::new();
    unknown_agent.insert(
        "args".to_owned(),
        json!({"enabled": true, "agents": ["unknown"]}),
    );
    let agent_name = route_op("mcp.safari.set", &unknown_agent, &context);

    // Assert
    assert_eq!(
        missing,
        Err(ProtocolError::invalid_request(ERROR_ARGS_ENABLED))
    );
    assert_eq!(
        wrong_type,
        Err(ProtocolError::invalid_request(ERROR_ARGS_ENABLED))
    );
    assert_eq!(
        agents_type,
        Err(ProtocolError::invalid_request(ERROR_ARGS_AGENTS))
    );
    assert_eq!(
        agent_name,
        Err(ProtocolError::invalid_request(ERROR_ARGS_AGENTS))
    );
}

#[test]
fn mcp_safari_set_accepts_null_agents_filter() {
    // Arrange
    let store = PreviewStore::new();
    let report = DetectionReport {
        agents: vec![detection(AgentId::Codex, Ownership::Absent, None)],
    };
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_refresh_detection()
        .times(1)
        .returning(move || report.clone());
    safari
        .expect_apply_agent()
        .with(eq(AgentId::Codex), eq(true))
        .times(1)
        .returning(|agent, _| Ok(apply_written(agent, "j")));
    let context = safari_context(&store, &safari);
    let mut object = Map::new();
    object.insert("args".to_owned(), json!({"enabled": true, "agents": null}));

    // Act
    let value = route_value("mcp.safari.set", &object, &context);

    // Assert
    assert_eq!(value["agents"][0]["outcome"], json!("written"));
}

#[test]
fn status_get_agents_from_detection_without_probe() {
    // Arrange
    let store = PreviewStore::new();
    let report = DetectionReport {
        agents: vec![detection(AgentId::Codex, Ownership::Equivalent, None)],
    };
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_detect()
        .times(1)
        .returning(move || report.clone());
    let context = safari_context(&store, &safari);

    // Act
    let value = status_get(&context, &Map::new()).expect("status get");

    // Assert
    assert_eq!(value["agents"]["state"], json!("available"));
    assert_eq!(value["agents"]["detected"][0]["agent"], json!("codex"));
    assert_eq!(
        value["agents"]["detected"][0]["ownership"],
        json!("equivalent")
    );
}

#[test]
fn safari_status_line_names_panes_and_configured_agents() {
    let empty = safari_status_line(&[]);
    assert!(empty.contains("Configured agents: none"));
    assert!(empty.contains(SAFARI_PANE_WEB_DEVELOPER));
    assert!(empty.contains(SAFARI_PANE_REMOTE_AUTOMATION));
    let configured = safari_status_line(&["Claude Code", "Codex"]);
    assert!(configured.contains("Claude Code, Codex"));
}

#[test]
fn system_safari_admin_synthetic_covers_detect_apply_probe_and_write()
-> Result<(), Box<dyn std::error::Error>> {
    use super::{SafariAdmin as _, SystemSafariAdmin};
    use std::collections::BTreeMap;
    use std::os::unix::fs::MetadataExt;
    use std::sync::Arc;

    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let state_root = temp.path().join("AntonCU");
    std::fs::create_dir_all(&home)?;
    let uid = std::fs::metadata(&home)?.uid();
    let host = cu_macos::agentconfig::AgentHost::synthetic(
        &home,
        &state_root,
        BTreeMap::from([("PATH".to_owned(), String::new())]),
        uid,
        Arc::new(cu_macos::agentconfig::detect::SystemRunner::default()),
    );
    let admin = SystemSafariAdmin::synthetic(host, home, state_root, 77);
    let report = admin.detect();
    let apply = admin.apply_agent(AgentId::KimiCode, true)?;
    let probe = admin.probe();
    let write = admin.write_webdriver(true);
    assert!(report.is_empty());
    assert_eq!(apply.outcome, Outcome::Written);
    assert_eq!(probe, ProbeState::NotVerified);
    assert_eq!(write.state, WriteState::Absent);
    Ok(())
}

#[test]
fn system_safari_admin_for_home_with_explicit_state_root_is_hermetic()
-> Result<(), Box<dyn std::error::Error>> {
    use super::{SafariAdmin as _, SystemSafariAdmin};
    use std::os::unix::fs::PermissionsExt;

    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let state_root = temp.path().join("AntonCU");
    std::fs::create_dir_all(&home)?;
    let root_string = state_root.display().to_string();
    let admin = SystemSafariAdmin::for_home_with(&home, |key| {
        (key == cu_core::paths::DATA_DIR_ENV).then(|| root_string.clone())
    });
    let probe = admin.probe();
    let write = admin.write_webdriver(false);
    assert_eq!(probe, ProbeState::NotVerified);
    assert_eq!(write.state, WriteState::Absent);
    let journal_path = cu_macos::agentconfig::journal::journal_path(&state_root);
    assert_eq!(
        std::fs::metadata(&journal_path)?.permissions().mode() & 0o777,
        0o600
    );
    Ok(())
}

#[test]
fn mcp_safari_get_disabled_when_all_agents_conflict_or_absent() {
    // Arrange
    let store = PreviewStore::new();
    let report = DetectionReport {
        agents: vec![
            detection(AgentId::Codex, Ownership::Conflict, Some("- old\n+ new")),
            detection(AgentId::Gemini, Ownership::Absent, None),
        ],
    };
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_detect()
        .times(1)
        .returning(move || report.clone());
    let context = safari_context(&store, &safari);

    // Act
    let value = route_value("mcp.safari.get", &Map::new(), &context);

    // Assert
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["enabled"], json!(false));
    let status = value["status"].as_str().expect("status string");
    assert!(status.contains("Configured agents: none"));
    assert!(status.contains(SAFARI_PANE_WEB_DEVELOPER));
    assert!(status.contains(SAFARI_PANE_REMOTE_AUTOMATION));
    assert_eq!(value["agents"][0]["ownership"], json!("conflict"));
    assert_eq!(value["agents"][1]["ownership"], json!("absent"));
}

#[test]
fn mcp_safari_get_soft_off_codex_reports_enabled_false() {
    // Arrange
    let store = PreviewStore::new();
    let mut codex = detection(AgentId::Codex, Ownership::Equivalent, None);
    codex.enabled = false;
    let report = DetectionReport {
        agents: vec![codex],
    };
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_detect()
        .times(1)
        .returning(move || report.clone());
    let context = safari_context(&store, &safari);

    // Act
    let value = route_value("mcp.safari.get", &Map::new(), &context);

    // Assert
    assert_eq!(value["enabled"], json!(false));
    assert_eq!(value["agents"][0]["ownership"], json!("equivalent"));
    assert_eq!(value["agents"][0]["enabled"], json!(false));
    assert!(
        value["status"]
            .as_str()
            .is_some_and(|status| status.contains("Configured agents: none"))
    );
}

#[test]
fn mcp_safari_enable_absent_returns_typed_refusal() {
    // Arrange
    let store = PreviewStore::new();
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_write_webdriver()
        .with(eq(true))
        .times(1)
        .return_const(WriteOutcome {
            state: WriteState::Absent,
            journal_id: Some("journal-absent".to_owned()),
            restart_required: false,
            recovery: None,
        });
    let context = safari_context(&store, &safari);
    let mut object = Map::new();
    object.insert("args".to_owned(), json!({"enabled": true}));

    // Act
    let value = route_value("mcp.safari.enable", &object, &context);

    // Assert
    assert_eq!(value["ok"], json!(false));
    assert_eq!(value["state"], json!("absent"));
    assert_eq!(value["reason"], json!("webdriver_plist_absent"));
    assert_eq!(value["journal_id"], json!("journal-absent"));
    let error = value["error"].as_str().expect("error string");
    assert!(error.contains("~/Library/WebDriver"));
    assert!(error.contains("does not exist yet; nothing was written"));
    assert_eq!(
        value["recovery"]["path"],
        json!("~/Library/WebDriver/com.apple.Safari.plist")
    );
}

#[test]
fn detection_cache_hits_refreshes_and_invalidates() {
    let cache = DetectionCache::new();
    let key = PathBuf::from("/tmp/anton-cu-cache-home");
    let calls = Cell::new(0_u32);
    let report = DetectionReport {
        agents: vec![detection(AgentId::Codex, Ownership::Absent, None)],
    };
    let first = cache.detect(&key, || {
        calls.set(calls.get().saturating_add(1));
        report.clone()
    });
    let second = cache.detect(&key, || {
        calls.set(calls.get().saturating_add(1));
        DetectionReport::default()
    });
    assert_eq!(calls.get(), 1);
    assert_eq!(first, second);
    let refreshed = cache.refresh(&key, || {
        calls.set(calls.get().saturating_add(1));
        DetectionReport::default()
    });
    assert_eq!(calls.get(), 2);
    assert_eq!(refreshed, DetectionReport::default());
    cache.invalidate(&key);
    let recomputed = cache.detect(&key, || {
        calls.set(calls.get().saturating_add(1));
        DetectionReport::default()
    });
    assert_eq!(calls.get(), 3);
    assert_eq!(recomputed, DetectionReport::default());
}

#[test]
fn detection_cache_separates_homes() {
    let cache = DetectionCache::new();
    let home_a = PathBuf::from("/tmp/anton-cu-home-a");
    let home_b = PathBuf::from("/tmp/anton-cu-home-b");
    let calls = Cell::new(0_u32);
    let report_a = DetectionReport {
        agents: vec![detection(AgentId::Codex, Ownership::Absent, None)],
    };
    let report_b = DetectionReport {
        agents: vec![detection(AgentId::Gemini, Ownership::Absent, None)],
    };
    let first = cache.detect(&home_a, || {
        calls.set(calls.get().saturating_add(1));
        report_a.clone()
    });
    let second = cache.detect(&home_b, || {
        calls.set(calls.get().saturating_add(1));
        report_b.clone()
    });
    let third = cache.detect(&home_a, || {
        calls.set(calls.get().saturating_add(1));
        DetectionReport::default()
    });
    assert_eq!(calls.get(), 2);
    assert_eq!(first, report_a);
    assert_eq!(second, report_b);
    assert_eq!(third, report_a);
}

fn concurrent_cache_detects(
    cache: &DetectionCache,
    key: &Path,
    calls: &AtomicUsize,
) -> Vec<DetectionReport> {
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for _ in 0..4 {
            handles.push(scope.spawn(|| {
                cache.detect(key, || {
                    calls.fetch_add(1, Ordering::SeqCst);
                    DetectionReport::default()
                })
            }));
        }
        handles
            .into_iter()
            .filter_map(|handle| handle.join().ok())
            .collect()
    })
}

#[test]
fn detection_cache_concurrent_detect_computes_once() {
    let cache = DetectionCache::new();
    let key = PathBuf::from("/tmp/anton-cu-concurrent-home");
    let calls = AtomicUsize::new(0);
    let reports = concurrent_cache_detects(&cache, &key, &calls);
    assert_eq!(reports.len(), 4);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(reports.iter().filter(|report| report.is_empty()).count(), 4);
}

#[test]
fn status_get_refresh_agents_true_uses_refresh_detection() {
    let store = PreviewStore::new();
    let report = DetectionReport {
        agents: vec![detection(AgentId::Codex, Ownership::Equivalent, None)],
    };
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_refresh_detection()
        .times(1)
        .returning(move || report.clone());
    let context = safari_context(&store, &safari);
    let mut object = Map::new();
    object.insert("args".to_owned(), json!({"refresh_agents": true}));

    let value = route_value("status.get", &object, &context);

    assert_eq!(value["agents"]["state"], json!("available"));
    assert_eq!(value["agents"]["detected"][0]["agent"], json!("codex"));
}

#[test]
fn status_get_refresh_agents_false_uses_cached_detection() {
    let store = PreviewStore::new();
    let report = DetectionReport {
        agents: vec![detection(AgentId::Codex, Ownership::Equivalent, None)],
    };
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_detect()
        .times(1)
        .returning(move || report.clone());
    let context = safari_context(&store, &safari);
    let mut object = Map::new();
    object.insert("args".to_owned(), json!({"refresh_agents": false}));

    let value = route_value("status.get", &object, &context);

    assert_eq!(value["agents"]["state"], json!("available"));
}

#[test]
fn status_get_refresh_agents_non_bool_is_invalid_request() {
    let store = PreviewStore::new();
    let safari = MockSafariAdmin::new();
    let context = safari_context(&store, &safari);
    let mut object = Map::new();
    object.insert("args".to_owned(), json!({"refresh_agents": "yes"}));

    let result = route_op("status.get", &object, &context);

    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_ARGS_REFRESH_AGENTS))
    );
}

#[test]
fn mcp_safari_get_refresh_true_uses_refresh_detection() {
    let store = PreviewStore::new();
    let report = DetectionReport {
        agents: vec![detection(AgentId::Codex, Ownership::Equivalent, None)],
    };
    let mut safari = MockSafariAdmin::new();
    safari
        .expect_refresh_detection()
        .times(1)
        .returning(move || report.clone());
    let context = safari_context(&store, &safari);
    let mut object = Map::new();
    object.insert("args".to_owned(), json!({"refresh": true}));

    let value = route_value("mcp.safari.get", &object, &context);

    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["agents"][0]["agent"], json!("codex"));
}

#[test]
fn mcp_safari_get_refresh_non_bool_is_invalid_request() {
    let store = PreviewStore::new();
    let safari = MockSafariAdmin::new();
    let context = safari_context(&store, &safari);
    let mut object = Map::new();
    object.insert("args".to_owned(), json!({"refresh": 1}));

    let result = route_op("mcp.safari.get", &object, &context);

    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_ARGS_REFRESH))
    );
}

#[test]
fn system_safari_admin_cache_respects_refresh_and_invalidation()
-> Result<(), Box<dyn std::error::Error>> {
    use super::{SafariAdmin as _, SystemSafariAdmin};
    use std::collections::BTreeMap;
    use std::os::unix::fs::MetadataExt;

    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let state_root = temp.path().join("AntonCU");
    std::fs::create_dir_all(&home)?;
    let uid = std::fs::metadata(&home)?.uid();
    let host = cu_macos::agentconfig::AgentHost::synthetic(
        &home,
        &state_root,
        BTreeMap::from([("PATH".to_owned(), String::new())]),
        uid,
        Arc::new(cu_macos::agentconfig::detect::SystemRunner::default()),
    );
    let admin = SystemSafariAdmin::synthetic(host, home.clone(), state_root, 78);
    let cached_empty = admin.detect();
    std::fs::create_dir_all(home.join(".codex"))?;
    std::fs::write(
        home.join(".codex/config.toml"),
        "[mcp_servers.safari-mcp]\ncommand = \"/usr/bin/safaridriver\"\nargs = [\"--mcp\"]\n",
    )?;
    let still_cached = admin.detect();
    let refreshed = admin.refresh_detection();
    let disabled = admin.apply_agent(AgentId::Codex, false)?;
    let after_disable = admin.detect();
    assert!(cached_empty.is_empty());
    assert!(still_cached.is_empty());
    assert_eq!(
        refreshed.get(AgentId::Codex).map(|entry| entry.ownership),
        Some(Ownership::Equivalent)
    );
    assert_eq!(
        refreshed.get(AgentId::Codex).map(|entry| entry.enabled),
        Some(true)
    );
    assert_eq!(disabled.outcome, Outcome::Removed);
    assert_eq!(
        after_disable.get(AgentId::Codex).map(|entry| entry.enabled),
        Some(false)
    );
    Ok(())
}

fn default_permission_seams() -> PermissionSeams {
    let mut clock = MockClock::new();
    clock.expect_now().times(0).returning(|| Duration::ZERO);
    PermissionSeams {
        probe_ax: Arc::new(|| false),
        probe_screen: Arc::new(|| false),
        probe_fda: Arc::new(|| Ok(FullDiskAccessState::Absent)),
        clock: Arc::new(clock),
        sleeper: Arc::new(|_| {}),
        os_version: Arc::new(|| (27, 3)),
        stop: Arc::new(|| false),
        override_pane_verified: false,
    }
}

type SharedDuration = Arc<Mutex<Duration>>;
type RecordedSleeps = Arc<Mutex<Vec<Duration>>>;

fn advancing_permission_seams(
    now_calls: usize,
) -> (PermissionSeams, SharedDuration, RecordedSleeps) {
    let time = Arc::new(Mutex::new(Duration::ZERO));
    let clock_time = Arc::clone(&time);
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(now_calls)
        .returning(move || *clock_time.lock().expect("clock time lock"));
    let sleeps: RecordedSleeps = Arc::new(Mutex::new(Vec::new()));
    let sleeper_time = Arc::clone(&time);
    let sleeper_sleeps = Arc::clone(&sleeps);
    let sleeper: Arc<dyn Fn(Duration) + Send + Sync> = Arc::new(move |duration| {
        sleeper_sleeps.lock().expect("sleep lock").push(duration);
        let mut guard = sleeper_time.lock().expect("clock time lock");
        *guard += duration;
    });
    let mut seams = default_permission_seams();
    seams.clock = Arc::new(clock);
    seams.sleeper = sleeper;
    (seams, time, sleeps)
}

fn runtime_context<'a>(
    runtime: &'a PermissionRuntime,
    store: &'a PreviewStore,
) -> AdminContext<'a> {
    AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: Some(runtime),
        preview: store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    }
}

fn args_object(args: Value) -> Map<String, Value> {
    let mut object = Map::new();
    object.insert("args".to_owned(), args);
    object
}

fn ensure_error(args: Value) -> Option<ProtocolError> {
    let runtime = PermissionRuntime::with_seams(default_permission_seams());
    let store = PreviewStore::new();
    let context = runtime_context(&runtime, &store);
    let object = args_object(args);
    route_op("permissions.ensure", &object, &context).err()
}

fn ensure_value(args: Value, seams: PermissionSeams) -> Value {
    let runtime = PermissionRuntime::with_seams(seams);
    let store = PreviewStore::new();
    let context = runtime_context(&runtime, &store);
    let object = args_object(args);
    route_op("permissions.ensure", &object, &context).expect("permissions.ensure routes")
}

fn guide_error(args: Value) -> Option<ProtocolError> {
    let runtime = PermissionRuntime::with_seams(default_permission_seams());
    let store = PreviewStore::new();
    let context = runtime_context(&runtime, &store);
    let object = args_object(args);
    route_op("permissions.guide", &object, &context).err()
}

fn guide_value(args: Value, seams: PermissionSeams) -> Value {
    let runtime = PermissionRuntime::with_seams(seams);
    let store = PreviewStore::new();
    let context = runtime_context(&runtime, &store);
    let object = args_object(args);
    route_op("permissions.guide", &object, &context).expect("permissions.guide routes")
}

fn status_with_permission_runtime(
    accessibility: bool,
    screen_recording: bool,
    fda: Result<FullDiskAccessState, FullDiskAccessError>,
) -> Value {
    let mut seams = default_permission_seams();
    seams.probe_ax = Arc::new(move || accessibility);
    seams.probe_screen = Arc::new(move || screen_recording);
    seams.probe_fda = Arc::new(move || fda);
    let runtime = PermissionRuntime::with_seams(seams);
    let store = PreviewStore::new();
    let context = runtime_context(&runtime, &store);
    status_get(&context, &Map::new()).expect("status get")
}

#[test]
fn test_admin_permissions_ensure_missing_needs_ax_returns_invalid_request() {
    assert_eq!(
        ensure_error(json!({})),
        Some(ProtocolError::invalid_request(ERROR_ARGS_NEEDS_AX))
    );
}

#[test]
fn test_admin_permissions_ensure_non_bool_needs_ax_returns_invalid_request() {
    assert_eq!(
        ensure_error(json!({"needs_ax": "yes", "needs_screen": true})),
        Some(ProtocolError::invalid_request(ERROR_ARGS_NEEDS_AX))
    );
}

#[test]
fn test_admin_permissions_ensure_missing_needs_screen_returns_invalid_request() {
    assert_eq!(
        ensure_error(json!({"needs_ax": true})),
        Some(ProtocolError::invalid_request(ERROR_ARGS_NEEDS_SCREEN))
    );
}

#[test]
fn test_admin_permissions_ensure_non_bool_needs_screen_returns_invalid_request() {
    assert_eq!(
        ensure_error(json!({"needs_ax": true, "needs_screen": 1})),
        Some(ProtocolError::invalid_request(ERROR_ARGS_NEEDS_SCREEN))
    );
}

#[test]
fn test_admin_permissions_ensure_non_bool_needs_fda_returns_invalid_request() {
    assert_eq!(
        ensure_error(json!({"needs_ax": true, "needs_screen": true, "needs_fda": "true"})),
        Some(ProtocolError::invalid_request(ERROR_ARGS_NEEDS_FDA))
    );
}

#[test]
fn test_admin_permissions_ensure_zero_timeout_returns_invalid_request() {
    assert_eq!(
        ensure_error(json!({"needs_ax": true, "needs_screen": true, "timeout_ms": 0})),
        Some(ProtocolError::invalid_request(ERROR_ARGS_TIMEOUT_MS))
    );
}

#[test]
fn test_admin_permissions_ensure_negative_timeout_returns_invalid_request() {
    assert_eq!(
        ensure_error(json!({"needs_ax": true, "needs_screen": true, "timeout_ms": -1})),
        Some(ProtocolError::invalid_request(ERROR_ARGS_TIMEOUT_MS))
    );
}

#[test]
fn test_admin_permissions_ensure_float_timeout_returns_invalid_request() {
    assert_eq!(
        ensure_error(json!({"needs_ax": true, "needs_screen": true, "timeout_ms": 1.5})),
        Some(ProtocolError::invalid_request(ERROR_ARGS_TIMEOUT_MS))
    );
}

#[test]
fn test_admin_permissions_ensure_string_timeout_returns_invalid_request() {
    assert_eq!(
        ensure_error(json!({"needs_ax": true, "needs_screen": true, "timeout_ms": "500"})),
        Some(ProtocolError::invalid_request(ERROR_ARGS_TIMEOUT_MS))
    );
}

#[test]
fn test_admin_permissions_ensure_missing_args_object_returns_invalid_request() {
    // Arrange
    let runtime = PermissionRuntime::with_seams(default_permission_seams());
    let store = PreviewStore::new();
    let context = runtime_context(&runtime, &store);

    // Act
    let result = route_op("permissions.ensure", &Map::new(), &context);

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_ARGS_NEEDS_AX))
    );
}

#[test]
fn test_admin_permissions_ensure_without_runtime_returns_not_implemented() {
    let store = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };
    assert_eq!(
        route_op("permissions.ensure", &Map::new(), &context),
        Ok(unlanded_value("permissions.ensure"))
    );
}

#[test]
fn test_admin_permissions_ensure_satisfied_returns_current_values() {
    // Arrange
    let mut seams = default_permission_seams();
    seams.probe_ax = Arc::new(|| true);
    seams.probe_screen = Arc::new(|| false);

    // Act
    let value = ensure_value(json!({"needs_ax": true, "needs_screen": false}), seams);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "accessibility": true,
            "screen_recording": false,
            "input_monitoring": INPUT_MONITORING_NOT_REQUIRED,
        })
    );
}

#[test]
fn test_admin_permissions_ensure_needs_fda_granted_adds_full_disk_access() {
    // Arrange
    let mut seams = default_permission_seams();
    seams.probe_ax = Arc::new(|| true);
    seams.probe_screen = Arc::new(|| true);
    seams.probe_fda = Arc::new(|| Ok(FullDiskAccessState::Granted));

    // Act
    let value = ensure_value(
        json!({"needs_ax": true, "needs_screen": true, "needs_fda": true}),
        seams,
    );

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "accessibility": true,
            "screen_recording": true,
            "input_monitoring": INPUT_MONITORING_NOT_REQUIRED,
            "full_disk_access": "granted",
        })
    );
    assert_eq!(value.get("recovery"), None);
}

#[test]
fn test_admin_permissions_ensure_needs_fda_denied_adds_full_disk_access() {
    // Arrange
    let mut seams = default_permission_seams();
    seams.probe_ax = Arc::new(|| true);
    seams.probe_screen = Arc::new(|| true);
    seams.probe_fda = Arc::new(|| Ok(FullDiskAccessState::Denied));

    // Act
    let value = ensure_value(
        json!({"needs_ax": true, "needs_screen": true, "needs_fda": true}),
        seams,
    );

    // Assert
    assert_eq!(value["full_disk_access"], json!("denied"));
    assert_eq!(value["ok"], json!(true));
}

#[test]
fn test_admin_permissions_ensure_needs_fda_denied_includes_recovery_without_retry_after() {
    // Arrange
    let mut seams = default_permission_seams();
    seams.probe_ax = Arc::new(|| true);
    seams.probe_screen = Arc::new(|| true);
    seams.probe_fda = Arc::new(|| Ok(FullDiskAccessState::Denied));

    // Act
    let value = ensure_value(
        json!({"needs_ax": true, "needs_screen": true, "needs_fda": true}),
        seams,
    );

    // Assert
    assert_eq!(
        value["recovery"],
        json!({
            "error_code": ERROR_WEBDRIVER_PLIST_DENIED,
            "tcc_service": TCC_SERVICE_ALL_FILES,
            "pane": FULL_DISK_ACCESS_PANE,
        })
    );
    assert_eq!(value["recovery"].get("retry_after"), None);
}

#[test]
fn test_admin_tcc_service_all_files_matches_the_wire_name() {
    assert_eq!(TCC_SERVICE_ALL_FILES, "SystemPolicyAllFiles");
}

#[test]
fn test_admin_permissions_ensure_needs_fda_absent_adds_full_disk_access() {
    // Arrange
    let mut seams = default_permission_seams();
    seams.probe_ax = Arc::new(|| true);
    seams.probe_screen = Arc::new(|| true);
    seams.probe_fda = Arc::new(|| Ok(FullDiskAccessState::Absent));

    // Act
    let value = ensure_value(
        json!({"needs_ax": true, "needs_screen": true, "needs_fda": true}),
        seams,
    );

    // Assert
    assert_eq!(value["full_disk_access"], json!("absent"));
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value.get("recovery"), None);
}

#[test]
fn test_admin_permissions_ensure_needs_fda_probe_error_reports_unknown() {
    // Arrange
    let mut seams = default_permission_seams();
    seams.probe_ax = Arc::new(|| true);
    seams.probe_screen = Arc::new(|| true);
    seams.probe_fda = Arc::new(|| Err(FullDiskAccessError::Platform(2)));

    // Act
    let value = ensure_value(
        json!({"needs_ax": true, "needs_screen": true, "needs_fda": true}),
        seams,
    );

    // Assert
    assert_eq!(value["full_disk_access"], json!("unknown"));
    assert_eq!(value["ok"], json!(true));
}

#[test]
fn test_admin_permissions_ensure_timeout_returns_current_values_with_ok() {
    // Arrange
    let (mut seams, _time, sleeps) = advancing_permission_seams(3);
    seams.probe_screen = Arc::new(|| true);
    let runtime = PermissionRuntime::with_seams(seams);
    let store = PreviewStore::new();
    let context = runtime_context(&runtime, &store);
    let object = args_object(json!({
        "needs_ax": true,
        "needs_screen": true,
        "timeout_ms": 250,
    }));

    // Act
    let value =
        route_op("permissions.ensure", &object, &context).expect("permissions.ensure routes");

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "accessibility": false,
            "screen_recording": true,
            "input_monitoring": INPUT_MONITORING_NOT_REQUIRED,
        })
    );
    assert_eq!(
        sleeps.lock().expect("sleep lock").as_slice().to_vec(),
        vec![Duration::from_millis(250)]
    );
}

#[test]
fn test_admin_permissions_ensure_omitted_timeout_waits_240_seconds() {
    // Arrange
    let (seams, _time, sleeps) = advancing_permission_seams(482);
    let runtime = PermissionRuntime::with_seams(seams);
    let store = PreviewStore::new();
    let context = runtime_context(&runtime, &store);
    let object = args_object(json!({"needs_ax": true, "needs_screen": true}));

    // Act
    let value =
        route_op("permissions.ensure", &object, &context).expect("permissions.ensure routes");

    // Assert
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["accessibility"], json!(false));
    assert_eq!(value["screen_recording"], json!(false));
    let recorded = sleeps.lock().expect("sleep lock");
    assert_eq!(recorded.len(), 480);
    assert_eq!(
        recorded.iter().copied().sum::<Duration>(),
        Duration::from_millis(DEFAULT_TIMEOUT_MS)
    );
}

#[test]
fn test_admin_permissions_ensure_large_timeout_clamps_to_240_seconds() {
    // Arrange
    let (seams, _time, sleeps) = advancing_permission_seams(482);
    let runtime = PermissionRuntime::with_seams(seams);
    let store = PreviewStore::new();
    let context = runtime_context(&runtime, &store);
    let object = args_object(json!({
        "needs_ax": true,
        "needs_screen": true,
        "timeout_ms": 999_999,
    }));

    // Act
    let value =
        route_op("permissions.ensure", &object, &context).expect("permissions.ensure routes");

    // Assert
    assert_eq!(value["ok"], json!(true));
    let recorded = sleeps.lock().expect("sleep lock");
    assert_eq!(recorded.len(), 480);
    assert_eq!(
        recorded.iter().copied().sum::<Duration>(),
        Duration::from_millis(DEFAULT_TIMEOUT_MS)
    );
}

#[test]
fn test_admin_permissions_guide_missing_kind_returns_invalid_request() {
    assert_eq!(
        guide_error(json!({})),
        Some(ProtocolError::invalid_request(ERROR_ARGS_GUIDE_KIND))
    );
}

#[test]
fn test_admin_permissions_guide_non_string_kind_returns_invalid_request() {
    assert_eq!(
        guide_error(json!({"kind": 7})),
        Some(ProtocolError::invalid_request(ERROR_ARGS_GUIDE_KIND))
    );
}

#[test]
fn test_admin_permissions_guide_unknown_kind_returns_invalid_request() {
    assert_eq!(
        guide_error(json!({"kind": "screen_recording"})),
        Some(ProtocolError::invalid_request(ERROR_ARGS_GUIDE_KIND))
    );
}

#[test]
fn test_admin_permissions_guide_without_runtime_returns_not_implemented() {
    let store = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };
    assert_eq!(
        route_op("permissions.guide", &Map::new(), &context),
        Ok(unlanded_value("permissions.guide"))
    );
}

#[test]
fn test_admin_permissions_guide_legacy_returns_variant_pane_and_permissions() {
    // Arrange
    let mut seams = default_permission_seams();
    seams.probe_ax = Arc::new(|| true);
    seams.probe_screen = Arc::new(|| false);
    seams.probe_fda = Arc::new(|| Ok(FullDiskAccessState::Absent));
    seams.os_version = Arc::new(|| (26, 0));

    // Act
    let value = guide_value(json!({"kind": "accessibility"}), seams);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "variant": "legacy_accessibility",
            "pane": "accessibility",
            "permissions": {
                "accessibility": true,
                "screen_recording": false,
                "input_monitoring": INPUT_MONITORING_NOT_REQUIRED,
                "full_disk_access": "absent",
            },
        })
    );
}

#[test]
fn test_admin_permissions_guide_27_3_unverified_returns_root_fallback() {
    // Arrange
    let mut seams = default_permission_seams();
    seams.probe_ax = Arc::new(|| true);
    seams.probe_screen = Arc::new(|| true);
    seams.probe_fda = Arc::new(|| Ok(FullDiskAccessState::Granted));
    seams.os_version = Arc::new(|| (27, 3));

    // Act
    let value = guide_value(json!({"kind": "accessibility"}), seams);

    // Assert
    assert_eq!(value["variant"], json!("system_app_protection_override"));
    assert_eq!(value["pane"], json!("privacy_and_security_root"));
    assert_eq!(value["permissions"]["full_disk_access"], json!("granted"));
    assert_eq!(value["permissions"]["accessibility"], json!(true));
    assert_eq!(
        value["permissions"]["input_monitoring"],
        json!(INPUT_MONITORING_NOT_REQUIRED)
    );
}

#[test]
fn test_admin_permissions_guide_27_4_verified_returns_override_pane() {
    // Arrange
    let mut seams = default_permission_seams();
    seams.probe_fda = Arc::new(|| Ok(FullDiskAccessState::Denied));
    seams.os_version = Arc::new(|| (27, 4));
    seams.override_pane_verified = true;

    // Act
    let value = guide_value(json!({"kind": "accessibility"}), seams);

    // Assert
    assert_eq!(value["variant"], json!("system_app_protection_override"));
    assert_eq!(value["pane"], json!("system_app_protection_override"));
    assert_eq!(value["permissions"]["full_disk_access"], json!("denied"));
}

#[test]
fn test_admin_permissions_guide_fda_probe_error_reports_unknown() {
    // Arrange
    let mut seams = default_permission_seams();
    seams.probe_fda = Arc::new(|| Err(FullDiskAccessError::Platform(2)));

    // Act
    let value = guide_value(json!({"kind": "accessibility"}), seams);

    // Assert
    assert_eq!(value["permissions"]["full_disk_access"], json!("unknown"));
}

#[test]
fn test_admin_permissions_guide_result_text_avoids_bypass_wording() {
    // Arrange
    let mut legacy_seams = default_permission_seams();
    legacy_seams.os_version = Arc::new(|| (26, 0));
    let mut modern_seams = default_permission_seams();
    modern_seams.os_version = Arc::new(|| (27, 3));

    // Act
    let legacy = guide_value(json!({"kind": "accessibility"}), legacy_seams);
    let modern = guide_value(json!({"kind": "accessibility"}), modern_seams);

    // Assert
    assert!(!legacy.to_string().contains("Bypass"));
    assert!(!modern.to_string().contains("Bypass"));
}

#[test]
fn test_admin_status_get_permission_runtime_reports_four_fields() {
    // Act
    let value = status_with_permission_runtime(true, false, Ok(FullDiskAccessState::Granted));

    // Assert
    assert_eq!(
        value["permissions"],
        json!({
            "state": "available",
            "accessibility": true,
            "screen_recording": false,
            "input_monitoring": INPUT_MONITORING_NOT_REQUIRED,
            "full_disk_access": "granted",
        })
    );
}

#[test]
fn test_admin_status_get_permission_runtime_reports_fda_denied() {
    // Act
    let value = status_with_permission_runtime(true, true, Ok(FullDiskAccessState::Denied));

    // Assert
    assert_eq!(value["permissions"]["full_disk_access"], json!("denied"));
}

#[test]
fn test_admin_status_get_permission_runtime_reports_fda_absent() {
    // Act
    let value = status_with_permission_runtime(false, false, Ok(FullDiskAccessState::Absent));

    // Assert
    assert_eq!(value["permissions"]["full_disk_access"], json!("absent"));
}

#[test]
fn test_admin_status_get_permission_runtime_reports_fda_probe_error_unknown() {
    // Act
    let value = status_with_permission_runtime(false, false, Err(FullDiskAccessError::Platform(2)));

    // Assert
    assert_eq!(value["permissions"]["full_disk_access"], json!("unknown"));
}

#[test]
fn test_admin_status_get_prefers_permission_runtime_over_permissions_seam() {
    // Arrange
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(0)
        .return_const(PermissionStatus {
            accessibility: false,
            screen_recording: false,
        });
    let mut seams = default_permission_seams();
    seams.probe_ax = Arc::new(|| true);
    seams.probe_screen = Arc::new(|| true);
    seams.probe_fda = Arc::new(|| Ok(FullDiskAccessState::Granted));
    let runtime = PermissionRuntime::with_seams(seams);
    let store = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: Some(&permissions),
        permission_runtime: Some(&runtime),
        preview: &store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };

    // Act
    let value = status_get(&context, &Map::new()).expect("status get");

    // Assert
    assert_eq!(
        value["permissions"],
        json!({
            "state": "available",
            "accessibility": true,
            "screen_recording": true,
            "input_monitoring": INPUT_MONITORING_NOT_REQUIRED,
            "full_disk_access": "granted",
        })
    );
}

fn desktop_access_context<'a>(store: &'a PreviewStore, root: &'a Path) -> AdminContext<'a> {
    AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: Some(root),
        safari: None,
        recording: None,
        update: None,
    }
}

fn desktop_access_path(root: &Path) -> PathBuf {
    root.join(DESKTOP_ACCESS_FILE)
}

#[test]
fn test_admin_desktop_access_set_writes_versioned_0600_file()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = desktop_access_context(&store, root.path());

    // Act
    let value = route_value(
        "desktop_access.set",
        &args_object(json!({"enabled": false})),
        &context,
    );

    // Assert
    assert_eq!(value, json!({"ok": true, "enabled": false}));
    let path = desktop_access_path(root.path());
    let metadata = fs::metadata(&path)?;
    assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
    let bytes = fs::read(&path)?;
    let raw: Value = serde_json::from_slice(&bytes)?;
    let keys: BTreeSet<&str> = raw
        .as_object()
        .map(|object| object.keys().map(String::as_str).collect())
        .unwrap_or_default();
    assert_eq!(keys, BTreeSet::from(["enabled", "updated_at", "version"]));
    assert_eq!(raw["version"], json!(DESKTOP_ACCESS_VERSION));
    assert_eq!(raw["enabled"], json!(false));
    assert!(matches!(
        raw["updated_at"].as_u64(),
        Some(updated_at) if updated_at > 0
    ));
    let envelope: DesktopAccessFile = serde_json::from_slice(&bytes)?;
    assert_eq!(envelope.version, DESKTOP_ACCESS_VERSION);
    assert!(!envelope.enabled);
    Ok(())
}

#[test]
fn test_admin_desktop_access_set_then_status_get_reports_disabled()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = desktop_access_context(&store, root.path());
    route_op(
        "desktop_access.set",
        &args_object(json!({"enabled": false})),
        &context,
    )?;

    // Act
    let value = status_get(&context, &Map::new())?;

    // Assert
    assert_eq!(
        value["desktop_access"],
        json!({"state": "available", "enabled": false})
    );
    Ok(())
}

#[test]
fn test_admin_desktop_access_set_enabled_true_reports_available_enabled()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = desktop_access_context(&store, root.path());

    // Act
    let value = route_value(
        "desktop_access.set",
        &args_object(json!({"enabled": true})),
        &context,
    );
    let status = status_get(&context, &Map::new())?;

    // Assert
    assert_eq!(value, json!({"ok": true, "enabled": true}));
    assert_eq!(
        status["desktop_access"],
        json!({"state": "available", "enabled": true})
    );
    Ok(())
}

#[test]
fn test_admin_status_get_desktop_access_absent_file_reports_enabled_default()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = desktop_access_context(&store, root.path());

    // Act
    let value = status_get(&context, &Map::new())?;

    // Assert
    assert_eq!(
        value["desktop_access"],
        json!({"state": "available", "enabled": true})
    );
    assert!(!desktop_access_path(root.path()).exists());
    Ok(())
}

#[test]
fn test_admin_status_get_desktop_access_malformed_file_reports_unknown_without_rewrite()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = desktop_access_context(&store, root.path());
    let path = desktop_access_path(root.path());
    let malformed = b"{not json".to_vec();
    fs::write(&path, &malformed)?;

    // Act
    let value = status_get(&context, &Map::new())?;

    // Assert
    assert_eq!(value["desktop_access"], json!({"state": "unknown"}));
    assert_eq!(fs::read(&path)?, malformed);
    Ok(())
}

#[test]
fn test_admin_status_get_desktop_access_version_mismatch_reports_unknown()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = desktop_access_context(&store, root.path());
    let path = desktop_access_path(root.path());
    fs::write(&path, br#"{"version":2,"enabled":false,"updated_at":5}"#)?;

    // Act
    let value = status_get(&context, &Map::new())?;

    // Assert
    assert_eq!(value["desktop_access"], json!({"state": "unknown"}));
    Ok(())
}

#[test]
fn test_admin_desktop_access_set_version_mismatch_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = desktop_access_context(&store, root.path());
    let path = desktop_access_path(root.path());
    let existing = br#"{"version":2,"enabled":false,"updated_at":5}"#.to_vec();
    fs::write(&path, &existing)?;

    // Act
    let result = route_op(
        "desktop_access.set",
        &args_object(json!({"enabled": true})),
        &context,
    );

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(
            AccessError::VersionMismatch { found: 2 }.to_string()
        ))
    );
    assert_eq!(fs::read(&path)?, existing);
    Ok(())
}

#[test]
fn test_admin_desktop_access_set_malformed_file_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = desktop_access_context(&store, root.path());
    let path = desktop_access_path(root.path());
    fs::write(&path, b"{not json")?;

    // Act
    let result = route_op(
        "desktop_access.set",
        &args_object(json!({"enabled": true})),
        &context,
    );

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(
            AccessError::Json.to_string()
        ))
    );
    Ok(())
}

#[test]
fn test_admin_desktop_access_set_missing_enabled_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = desktop_access_context(&store, root.path());

    // Act
    let result = route_op("desktop_access.set", &args_object(json!({})), &context);

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_ARGS_ENABLED))
    );
    Ok(())
}

#[test]
fn test_admin_desktop_access_set_non_boolean_enabled_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = desktop_access_context(&store, root.path());

    // Act
    let result = route_op(
        "desktop_access.set",
        &args_object(json!({"enabled": "true"})),
        &context,
    );

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_ARGS_ENABLED))
    );
    Ok(())
}

#[test]
fn test_admin_desktop_access_set_non_object_args_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = desktop_access_context(&store, root.path());
    let mut object = Map::new();
    object.insert("args".to_owned(), json!("not-an-object"));

    // Act
    let result = route_op("desktop_access.set", &object, &context);

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_ARGS_ENABLED))
    );
    Ok(())
}

#[test]
fn test_admin_desktop_access_set_without_state_root_returns_not_implemented() {
    // Arrange
    let store = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };

    // Act
    let result = route_op(
        "desktop_access.set",
        &args_object(json!({"enabled": true})),
        &context,
    );

    // Assert
    assert_eq!(result, Ok(unlanded_value("desktop_access.set")));
}

fn recording_clock(times: usize, millis: u64) -> MockClock {
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(times)
        .returning(move || Duration::from_millis(millis));
    clock
}

fn recording_context<'a>(
    store: &'a PreviewStore,
    coordinator: &RecordingCoordinator,
) -> AdminContext<'a> {
    AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: Some(coordinator.clone()),
        update: None,
    }
}

#[test]
fn test_admin_recording_start_consent_true_returns_session_and_status()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let recordings = root.path().join("recordings");
    let coordinator =
        RecordingCoordinator::new(recordings.clone(), Arc::new(recording_clock(3, 5000)));
    let store = PreviewStore::new();
    let context = recording_context(&store, &coordinator);

    // Act
    let idle = route_op("recording.status", &args_object(json!({})), &context)?;
    let started = route_op(
        "recording.start",
        &args_object(json!({"consent": true})),
        &context,
    )?;
    let status = route_op("recording.status", &args_object(json!({})), &context)?;
    let combined = status_get(&context, &Map::new())?;

    // Assert
    assert_eq!(idle, json!({"ok": true, "state": "idle"}));
    assert_eq!(started["ok"], json!(true));
    assert_eq!(started["started_at_ms"], json!(5000));
    let session_id = started["session_id"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("no session_id"))?
        .to_owned();
    let meta: Value = serde_json::from_slice(&fs::read(
        recordings.join(&session_id).join("session.json"),
    )?)?;
    assert_eq!(meta["id"], json!(session_id));
    assert_eq!(meta["startedAtMs"], json!(5000));
    assert_eq!(meta["taskOnly"], json!(false));
    assert_eq!(
        status,
        json!({
            "ok": true,
            "state": "recording",
            "session_id": session_id.clone(),
            "started_at_ms": 5000,
        })
    );
    assert_eq!(
        combined["recording"],
        json!({
            "state": "recording",
            "session_id": session_id,
            "started_at_ms": 5000,
        })
    );
    Ok(())
}

#[test]
fn test_admin_recording_start_without_consent_returns_consent_required()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let recordings = root.path().join("recordings");
    fs::create_dir_all(&recordings)?;
    let coordinator =
        RecordingCoordinator::new(recordings.clone(), Arc::new(recording_clock(0, 0)));
    let store = PreviewStore::new();
    let context = recording_context(&store, &coordinator);

    // Act
    let reply = route_op("recording.start", &args_object(json!({})), &context)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("consent_required"));
    assert_eq!(
        reply["error"],
        json!(RecordingError::ConsentRequired.message())
    );
    assert_eq!(fs::read_dir(&recordings)?.count(), 0);
    Ok(())
}

#[test]
fn test_admin_recording_start_task_only_true_writes_meta() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = tempfile::TempDir::new()?;
    let recordings = root.path().join("recordings");
    let coordinator =
        RecordingCoordinator::new(recordings.clone(), Arc::new(recording_clock(1, 6000)));
    let store = PreviewStore::new();
    let context = recording_context(&store, &coordinator);

    // Act
    let started = route_op(
        "recording.start",
        &args_object(json!({"consent": true, "task_only": true})),
        &context,
    )?;

    // Assert
    assert_eq!(started["ok"], json!(true));
    let session_id = started["session_id"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("no session_id"))?;
    let meta: Value =
        serde_json::from_slice(&fs::read(recordings.join(session_id).join("session.json"))?)?;
    assert_eq!(meta["taskOnly"], json!(true));
    Ok(())
}

#[test]
fn test_admin_recording_start_non_bool_task_only_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let coordinator = RecordingCoordinator::new(
        root.path().join("recordings"),
        Arc::new(recording_clock(0, 0)),
    );
    let store = PreviewStore::new();
    let context = recording_context(&store, &coordinator);

    // Act
    let result = route_op(
        "recording.start",
        &args_object(json!({"consent": true, "task_only": "yes"})),
        &context,
    );

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_ARGS_TASK_ONLY))
    );
    Ok(())
}

#[test]
fn test_admin_recording_start_busy_returns_session_busy() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = tempfile::TempDir::new()?;
    let coordinator = RecordingCoordinator::new(
        root.path().join("recordings"),
        Arc::new(recording_clock(2, 7000)),
    );
    let store = PreviewStore::new();
    let context = recording_context(&store, &coordinator);
    let started = route_op(
        "recording.start",
        &args_object(json!({"consent": true})),
        &context,
    )?;
    let session_id = started["session_id"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("no session_id"))?
        .to_owned();

    // Act
    let busy = route_op(
        "recording.start",
        &args_object(json!({"consent": true})),
        &context,
    )?;
    let status = route_op("recording.status", &args_object(json!({})), &context)?;

    // Assert
    assert_eq!(busy["ok"], json!(false));
    assert_eq!(busy["error_code"], json!("session_busy"));
    assert_eq!(status["state"], json!("recording"));
    assert_eq!(status["session_id"], json!(session_id));
    Ok(())
}

#[test]
fn test_admin_recording_stop_requires_session_id() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let coordinator = RecordingCoordinator::new(
        root.path().join("recordings"),
        Arc::new(recording_clock(0, 0)),
    );
    let store = PreviewStore::new();
    let context = recording_context(&store, &coordinator);

    // Act
    let missing = route_op("recording.stop", &args_object(json!({})), &context);
    let wrong = route_op(
        "recording.stop",
        &args_object(json!({"session_id": 7})),
        &context,
    );

    // Assert
    assert_eq!(
        missing,
        Err(ProtocolError::invalid_request(
            ERROR_ARGS_SESSION_ID_REQUIRED
        ))
    );
    assert_eq!(
        wrong,
        Err(ProtocolError::invalid_request(ERROR_ARGS_SESSION_ID))
    );
    Ok(())
}

#[test]
fn test_admin_recording_stop_live_session_returns_summary() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = tempfile::TempDir::new()?;
    let coordinator = RecordingCoordinator::new(
        root.path().join("recordings"),
        Arc::new(recording_clock(2, 8000)),
    );
    let store = PreviewStore::new();
    let context = recording_context(&store, &coordinator);
    let started = route_op(
        "recording.start",
        &args_object(json!({"consent": true})),
        &context,
    )?;
    let session_id = started["session_id"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("no session_id"))?
        .to_owned();

    // Act
    let stopped = route_op(
        "recording.stop",
        &args_object(json!({"session_id": session_id.clone()})),
        &context,
    )?;
    let status = route_op("recording.status", &args_object(json!({})), &context)?;

    // Assert
    assert_eq!(
        stopped,
        json!({
            "ok": true,
            "session_id": session_id,
            "started_at_ms": 8000,
            "ended_at_ms": 8000,
        })
    );
    assert_eq!(status, json!({"ok": true, "state": "idle"}));
    Ok(())
}

#[test]
fn test_admin_recording_stop_unknown_session_returns_invalid_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let coordinator = RecordingCoordinator::new(
        root.path().join("recordings"),
        Arc::new(recording_clock(0, 0)),
    );
    let store = PreviewStore::new();
    let context = recording_context(&store, &coordinator);

    // Act
    let reply = route_op(
        "recording.stop",
        &args_object(json!({"session_id": "missing"})),
        &context,
    )?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("invalid_session"));
    Ok(())
}

#[test]
fn test_admin_recording_discard_requires_session_id_and_confirm()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let coordinator = RecordingCoordinator::new(
        root.path().join("recordings"),
        Arc::new(recording_clock(2, 9000)),
    );
    let store = PreviewStore::new();
    let context = recording_context(&store, &coordinator);
    let started = route_op(
        "recording.start",
        &args_object(json!({"consent": true})),
        &context,
    )?;
    let session_id = started["session_id"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("no session_id"))?
        .to_owned();

    // Act
    let missing = route_op(
        "recording.discard",
        &args_object(json!({"confirm": true})),
        &context,
    );
    let unconfirmed = route_op(
        "recording.discard",
        &args_object(json!({"session_id": session_id.clone()})),
        &context,
    );
    let denied = route_op(
        "recording.discard",
        &args_object(json!({"session_id": session_id, "confirm": false})),
        &context,
    );
    let status = route_op("recording.status", &args_object(json!({})), &context)?;

    // Assert
    assert_eq!(
        missing,
        Err(ProtocolError::invalid_request(
            ERROR_ARGS_SESSION_ID_REQUIRED
        ))
    );
    assert_eq!(
        unconfirmed,
        Err(ProtocolError::invalid_request(ERROR_ARGS_CONFIRM))
    );
    assert_eq!(
        denied,
        Err(ProtocolError::invalid_request(ERROR_ARGS_CONFIRM))
    );
    assert_eq!(status["state"], json!("recording"));
    Ok(())
}

#[test]
fn test_admin_recording_discard_live_session_removes_directory()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let recordings = root.path().join("recordings");
    let coordinator =
        RecordingCoordinator::new(recordings.clone(), Arc::new(recording_clock(1, 9000)));
    let store = PreviewStore::new();
    let context = recording_context(&store, &coordinator);
    let started = route_op(
        "recording.start",
        &args_object(json!({"consent": true})),
        &context,
    )?;
    let session_id = started["session_id"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("no session_id"))?
        .to_owned();

    // Act
    let discarded = route_op(
        "recording.discard",
        &args_object(json!({"session_id": session_id.clone(), "confirm": true})),
        &context,
    )?;
    let status = route_op("recording.status", &args_object(json!({})), &context)?;

    // Assert
    assert_eq!(discarded, json!({"ok": true, "session_id": session_id}));
    assert_eq!(status, json!({"ok": true, "state": "idle"}));
    assert!(!recordings.join(session_id).exists());
    Ok(())
}

#[test]
fn test_admin_recording_discard_unknown_session_returns_invalid_session()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let coordinator = RecordingCoordinator::new(
        root.path().join("recordings"),
        Arc::new(recording_clock(0, 0)),
    );
    let store = PreviewStore::new();
    let context = recording_context(&store, &coordinator);

    // Act
    let reply = route_op(
        "recording.discard",
        &args_object(json!({"session_id": "missing", "confirm": true})),
        &context,
    )?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("invalid_session"));
    Ok(())
}

#[test]
fn test_admin_recording_status_map_contains_state_and_optionals() {
    // Arrange
    let idle = StatusReply {
        state: RecordingState::Idle,
        session_id: None,
        started_at_ms: None,
        end_reason: None,
    };
    let ended = StatusReply {
        state: RecordingState::Idle,
        session_id: Some("s1".to_owned()),
        started_at_ms: Some(42),
        end_reason: Some("interrupted".to_owned()),
    };

    // Act
    let idle_map = recording_status_map(&idle);
    let ended_map = recording_status_map(&ended);

    // Assert
    assert_eq!(Value::Object(idle_map), json!({"state": "idle"}));
    assert_eq!(
        Value::Object(ended_map),
        json!({
            "state": "idle",
            "session_id": "s1",
            "started_at_ms": 42,
            "end_reason": "interrupted",
        })
    );
}

fn update_fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("update")
}

fn update_fixture_key() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    Ok(fs::read(update_fixture_dir().join("test-minisign.pub"))?)
}

fn update_clock(seconds: u64) -> MockClock {
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(0..=1)
        .returning(move || Duration::from_secs(seconds));
    clock
}

fn update_context<'a>(store: &'a PreviewStore, manager: &'a UpdateManager) -> AdminContext<'a> {
    AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: store,
        watchdog_status: None,
        state_root: None,
        safari: None,
        recording: None,
        update: Some(manager),
    }
}

fn update_fixture_env(root: &Path) -> UpdateEnv {
    UpdateEnv {
        manifest: Some(root.to_path_buf()),
        state_dir: None,
        no_check: false,
    }
}

fn update_prepare_args() -> Value {
    json!({
        "version": "0.2.0",
        "asset_url": asset_url("0.2.0"),
        "sha256": "11936dd3bf9047b65c9d0409cf94767b0fd2ada149b065fe0e41bb2976f1558b",
        "signature_url": signature_url("0.2.0"),
    })
}

fn assert_update_prepare_malformed(context: &AdminContext<'_>) {
    let cases = [
        (Some("version"), ERROR_ARGS_UPDATE_VERSION),
        (Some("asset_url"), ERROR_ARGS_UPDATE_ASSET_URL),
        (Some("sha256"), ERROR_ARGS_UPDATE_SHA256),
        (Some("signature_url"), ERROR_ARGS_UPDATE_SIGNATURE_URL),
    ];
    for (key, expected) in cases {
        let mut object = args_object(update_prepare_args());
        if let Some(args) = object.get_mut("args").and_then(Value::as_object_mut) {
            if let Some(key) = key {
                args.remove(key);
            }
        }
        assert_eq!(
            route_op("update.prepare", &object, context),
            Err(ProtocolError::invalid_request(expected))
        );
    }
    let mut empty = args_object(update_prepare_args());
    if let Some(args) = empty.get_mut("args").and_then(Value::as_object_mut) {
        args.insert("version".to_owned(), json!(""));
    }
    assert_eq!(
        route_op("update.prepare", &empty, context),
        Err(ProtocolError::invalid_request(ERROR_ARGS_UPDATE_VERSION))
    );
    let mut numeric = args_object(update_prepare_args());
    if let Some(args) = numeric.get_mut("args").and_then(Value::as_object_mut) {
        args.insert("asset_url".to_owned(), json!(7));
    }
    assert_eq!(
        route_op("update.prepare", &numeric, context),
        Err(ProtocolError::invalid_request(ERROR_ARGS_UPDATE_ASSET_URL))
    );
    let no_args = Map::new();
    assert_eq!(
        route_op("update.prepare", &no_args, context),
        Err(ProtocolError::invalid_request(ERROR_ARGS_UPDATE_VERSION))
    );
}

#[test]
fn test_admin_update_check_over_fixture_returns_available() -> Result<(), Box<dyn std::error::Error>>
{
    let store = PreviewStore::new();
    let platform = FakeUpdatePlatform::new("/tmp/unused/AntonCU.app");
    let manager = UpdateManager::new(
        "0.1.0",
        Some(PathBuf::from("/tmp/unused-state")),
        &update_fixture_env(&update_fixture_dir()),
        PathBuf::from("/tmp/unused-tmp"),
        Arc::new(update_clock(1)),
        Box::new(platform),
        update_fixture_key()?,
    );
    let context = update_context(&store, &manager);
    let reply = route_op("update.check", &Map::new(), &context)?;
    assert_eq!(
        reply,
        json!({
            "ok": true,
            "state": "available",
            "version": "0.2.0",
            "asset_url": asset_url("0.2.0"),
            "sha256": "11936dd3bf9047b65c9d0409cf94767b0fd2ada149b065fe0e41bb2976f1558b",
            "signature_url": signature_url("0.2.0"),
        })
    );
    Ok(())
}

#[test]
fn test_admin_update_check_no_check_returns_up_to_date() -> Result<(), Box<dyn std::error::Error>> {
    let store = PreviewStore::new();
    let env = UpdateEnv {
        manifest: None,
        state_dir: None,
        no_check: true,
    };
    let platform = FakeUpdatePlatform::new("/tmp/unused/AntonCU.app");
    let manager = UpdateManager::new(
        "0.1.0",
        None,
        &env,
        PathBuf::from("/tmp/unused-tmp"),
        Arc::new(update_clock(1)),
        Box::new(platform),
        update_fixture_key()?,
    );
    let context = update_context(&store, &manager);
    let reply = route_op("update.check", &Map::new(), &context)?;
    assert_eq!(reply, json!({"ok": true, "state": "up-to-date"}));
    Ok(())
}

#[test]
fn test_admin_update_check_failure_returns_failed_shape() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let platform = FakeUpdatePlatform::new(root.path().join("AntonCU.app"));
    let manager = UpdateManager::new(
        "0.1.0",
        None,
        &update_fixture_env(&root.path().join("missing")),
        root.path().join("tmp"),
        Arc::new(update_clock(1)),
        Box::new(platform),
        update_fixture_key()?,
    );
    let context = update_context(&store, &manager);
    let reply = route_op("update.check", &Map::new(), &context)?;
    assert_eq!(
        reply,
        json!({
            "ok": false,
            "state": "failed",
            "error_code": "update_download_failed",
            "error": "the update download failed",
        })
    );
    Ok(())
}

#[test]
fn test_admin_update_prepare_malformed_args_return_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let platform = FakeUpdatePlatform::new(root.path().join("AntonCU.app"));
    let manager = UpdateManager::new(
        "0.1.0",
        Some(root.path().join("state")),
        &update_fixture_env(&update_fixture_dir()),
        root.path().join("tmp"),
        Arc::new(update_clock(1)),
        Box::new(platform),
        update_fixture_key()?,
    );
    let context = update_context(&store, &manager);
    assert_update_prepare_malformed(&context);
    Ok(())
}

#[test]
fn test_admin_update_prepare_over_fixture_stages_and_journals()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let destination = root.path().join("Applications/AntonCU.app");
    fs::create_dir_all(destination.join("Contents"))?;
    fs::write(destination.join("Contents/Info.plist"), b"old")?;
    fs::create_dir_all(root.path().join("tmp"))?;
    let state_dir = root.path().join("state");
    let store = PreviewStore::new();
    let platform = FakeUpdatePlatform::new(destination);
    let manager = UpdateManager::new(
        "0.1.0",
        Some(state_dir.clone()),
        &update_fixture_env(&update_fixture_dir()),
        root.path().join("tmp"),
        Arc::new(update_clock(1_700_000_000)),
        Box::new(platform),
        update_fixture_key()?,
    );
    let context = update_context(&store, &manager);
    let reply = route_op(
        "update.prepare",
        &args_object(update_prepare_args()),
        &context,
    )?;
    assert_eq!(
        reply,
        json!({"ok": true, "state": "available", "staged": true})
    );
    let journal = read_recovery_journal(&state_dir)?
        .ok_or_else(|| std::io::Error::other("the recovery journal is missing"))?;
    assert_eq!(journal.phase, RecoveryPhase::BeforeSwap);
    assert_eq!(journal.owner_started_at, 1_700_000_000.0);
    Ok(())
}

#[test]
fn test_admin_update_prepare_checksum_mismatch_writes_nothing()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let destination = root.path().join("Applications/AntonCU.app");
    fs::create_dir_all(destination.join("Contents"))?;
    fs::create_dir_all(root.path().join("tmp"))?;
    let state_dir = root.path().join("state");
    let store = PreviewStore::new();
    let platform = FakeUpdatePlatform::new(destination);
    let manager = UpdateManager::new(
        "0.1.0",
        Some(state_dir.clone()),
        &update_fixture_env(&update_fixture_dir()),
        root.path().join("tmp"),
        Arc::new(update_clock(1)),
        Box::new(platform),
        update_fixture_key()?,
    );
    let context = update_context(&store, &manager);
    let mut args = update_prepare_args();
    args["sha256"] = json!("0".repeat(64));
    let reply = route_op("update.prepare", &args_object(args), &context)?;
    assert_eq!(
        reply,
        json!({
            "ok": false,
            "state": "failed",
            "error_code": "update_checksum_mismatch",
            "error": "the update checksum did not match",
        })
    );
    assert_eq!(read_recovery_journal(&state_dir)?, None);
    assert!(!state_dir.exists());
    assert_eq!(fs::read_dir(root.path().join("tmp"))?.count(), 0);
    Ok(())
}

#[test]
fn test_admin_update_prepare_signature_mismatch_writes_nothing()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let destination = root.path().join("Applications/AntonCU.app");
    fs::create_dir_all(destination.join("Contents"))?;
    fs::create_dir_all(root.path().join("tmp"))?;
    let bad_fixture = tempfile::TempDir::new()?;
    for name in [
        "release.json",
        "SHA256SUMS",
        "SHA256SUMS.minisig",
        "anton-cu-0.2.0-arm64.dmg",
        "test-minisign.pub",
    ] {
        fs::copy(
            update_fixture_dir().join(name),
            bad_fixture.path().join(name),
        )?;
    }
    fs::write(bad_fixture.path().join("SHA256SUMS.minisig"), "tampered")?;
    let state_dir = root.path().join("state");
    let store = PreviewStore::new();
    let platform = FakeUpdatePlatform::new(destination);
    let manager = UpdateManager::new(
        "0.1.0",
        Some(state_dir.clone()),
        &update_fixture_env(bad_fixture.path()),
        root.path().join("tmp"),
        Arc::new(update_clock(1)),
        Box::new(platform),
        update_fixture_key()?,
    );
    let context = update_context(&store, &manager);
    let reply = route_op(
        "update.prepare",
        &args_object(update_prepare_args()),
        &context,
    )?;
    assert_eq!(
        reply,
        json!({
            "ok": false,
            "state": "failed",
            "error_code": "update_signature_mismatch",
            "error": "the update signature did not verify",
        })
    );
    assert!(!state_dir.exists());
    assert_eq!(fs::read_dir(root.path().join("tmp"))?.count(), 0);
    Ok(())
}

fn settings_context<'a>(store: &'a PreviewStore, root: &'a Path) -> AdminContext<'a> {
    AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: Some(root),
        safari: None,
        recording: None,
        update: None,
    }
}

fn settings_path(root: &Path) -> PathBuf {
    root.join(SETTINGS_FILE)
}

fn settings_file_value(root: &Path) -> Result<SettingsFile, Box<dyn std::error::Error>> {
    Ok(read_json_versioned(&settings_path(root), SETTINGS_VERSION)?)
}

#[test]
fn test_admin_settings_get_absent_file_returns_defaults_without_writing()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());

    // Act
    let value = route_value("settings.get", &Map::new(), &context);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "launch_at_login": true,
            "menu_bar_icon": "shield",
            "recording_limit_s": 1800,
        })
    );
    assert!(!settings_path(root.path()).exists());
    Ok(())
}

#[test]
fn test_admin_settings_get_persisted_values() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());
    atomic_write_json(
        &settings_path(root.path()),
        &SettingsFile {
            version: SETTINGS_VERSION,
            recording_limit_s: Some(120),
            launch_at_login: Some(false),
            menu_bar_icon: Some("grid".to_owned()),
        },
    )?;

    // Act
    let value = route_value("settings.get", &Map::new(), &context);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "launch_at_login": false,
            "menu_bar_icon": "grid",
            "recording_limit_s": 120,
        })
    );
    Ok(())
}

#[test]
fn test_admin_settings_get_legacy_file_uses_defaults() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());
    fs::write(settings_path(root.path()), br#"{"version":1}"#)?;

    // Act
    let value = route_value("settings.get", &Map::new(), &context);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "launch_at_login": true,
            "menu_bar_icon": "shield",
            "recording_limit_s": 1800,
        })
    );
    Ok(())
}

#[test]
fn test_admin_settings_get_unknown_stored_icon_is_returned_verbatim()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());
    fs::write(
        settings_path(root.path()),
        br#"{"version":1,"menu_bar_icon":"sparkle"}"#,
    )?;

    // Act
    let value = route_value("settings.get", &Map::new(), &context);

    // Assert
    assert_eq!(value["menu_bar_icon"], json!("sparkle"));
    assert_eq!(
        value,
        json!({
            "ok": true,
            "launch_at_login": true,
            "menu_bar_icon": "sparkle",
            "recording_limit_s": 1800,
        })
    );
    Ok(())
}

#[test]
fn test_admin_settings_get_malformed_file_returns_invalid_request_without_rewrite()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());
    let path = settings_path(root.path());
    let malformed = b"{not json".to_vec();
    fs::write(&path, &malformed)?;

    // Act
    let result = route_op("settings.get", &Map::new(), &context);

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(
            AccessError::Json.to_string()
        ))
    );
    assert_eq!(fs::read(&path)?, malformed);
    Ok(())
}

#[test]
fn test_admin_settings_get_version_mismatch_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());
    let path = settings_path(root.path());
    fs::write(&path, br#"{"version":2}"#)?;

    // Act
    let result = route_op("settings.get", &Map::new(), &context);

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(
            AccessError::VersionMismatch { found: 2 }.to_string()
        ))
    );
    Ok(())
}

#[test]
fn test_admin_settings_get_without_state_root_returns_not_implemented() {
    // Arrange
    let store = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };

    // Act
    let result = route_op("settings.get", &Map::new(), &context);

    // Assert
    assert_eq!(result, Ok(unlanded_value("settings.get")));
}

#[test]
fn test_admin_settings_set_without_state_root_returns_not_implemented() {
    // Arrange
    let store = PreviewStore::new();
    let context = AdminContext {
        runtime_version: "0.1.0",
        permissions: None,
        permission_runtime: None,
        preview: &store,
        watchdog_status: Some(WatchdogStatus::Listening),
        state_root: None,
        safari: None,
        recording: None,
        update: None,
    };

    // Act
    let result = route_op(
        "settings.set",
        &args_object(json!({"launch_at_login": false})),
        &context,
    );

    // Assert
    assert_eq!(result, Ok(unlanded_value("settings.set")));
}

#[test]
fn test_admin_settings_set_both_fields_writes_versioned_0600_file()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());

    // Act
    let value = route_value(
        "settings.set",
        &args_object(json!({"launch_at_login": false, "menu_bar_icon": "grid"})),
        &context,
    );

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "launch_at_login": false,
            "menu_bar_icon": "grid",
            "recording_limit_s": 1800,
        })
    );
    let path = settings_path(root.path());
    let metadata = fs::metadata(&path)?;
    assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
    let bytes = fs::read(&path)?;
    let raw: Value = serde_json::from_slice(&bytes)?;
    let keys: BTreeSet<&str> = raw
        .as_object()
        .map(|object| object.keys().map(String::as_str).collect())
        .unwrap_or_default();
    assert_eq!(
        keys,
        BTreeSet::from(["launch_at_login", "menu_bar_icon", "version"])
    );
    assert_eq!(raw["version"], json!(SETTINGS_VERSION));
    assert_eq!(raw["launch_at_login"], json!(false));
    assert_eq!(raw["menu_bar_icon"], json!("grid"));
    assert_eq!(
        read_json_versioned::<SettingsFile>(&path, SETTINGS_VERSION)?,
        SettingsFile {
            version: SETTINGS_VERSION,
            recording_limit_s: None,
            launch_at_login: Some(false),
            menu_bar_icon: Some("grid".to_owned()),
        }
    );
    Ok(())
}

#[test]
fn test_admin_settings_set_partial_merge_preserves_recording_limit_and_version()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());
    atomic_write_json(
        &settings_path(root.path()),
        &SettingsFile {
            version: SETTINGS_VERSION,
            recording_limit_s: Some(60),
            launch_at_login: Some(true),
            menu_bar_icon: None,
        },
    )?;

    // Act
    let value = route_value(
        "settings.set",
        &args_object(json!({"menu_bar_icon": "a-mark"})),
        &context,
    );

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "launch_at_login": true,
            "menu_bar_icon": "a-mark",
            "recording_limit_s": 60,
        })
    );
    let raw: Value = serde_json::from_slice(&fs::read(settings_path(root.path()))?)?;
    assert_eq!(
        raw,
        json!({
            "version": 1,
            "recording_limit_s": 60,
            "launch_at_login": true,
            "menu_bar_icon": "a-mark",
        })
    );
    Ok(())
}

#[test]
fn test_admin_settings_set_launch_only_preserves_icon() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());
    atomic_write_json(
        &settings_path(root.path()),
        &SettingsFile {
            version: SETTINGS_VERSION,
            recording_limit_s: None,
            launch_at_login: None,
            menu_bar_icon: Some("grid".to_owned()),
        },
    )?;

    // Act
    let value = route_value(
        "settings.set",
        &args_object(json!({"launch_at_login": false})),
        &context,
    );

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "launch_at_login": false,
            "menu_bar_icon": "grid",
            "recording_limit_s": 1800,
        })
    );
    assert_eq!(
        settings_file_value(root.path())?,
        SettingsFile {
            version: SETTINGS_VERSION,
            recording_limit_s: None,
            launch_at_login: Some(false),
            menu_bar_icon: Some("grid".to_owned()),
        }
    );
    Ok(())
}

#[test]
fn test_admin_settings_set_writes_launch_at_login_and_icon_round_trip()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());

    // Act
    let written = route_value(
        "settings.set",
        &args_object(json!({"launch_at_login": false, "menu_bar_icon": "shield"})),
        &context,
    );
    let read = route_value("settings.get", &Map::new(), &context);

    // Assert
    assert_eq!(read, written);
    assert_eq!(
        settings_file_value(root.path())?,
        SettingsFile {
            version: SETTINGS_VERSION,
            recording_limit_s: None,
            launch_at_login: Some(false),
            menu_bar_icon: Some("shield".to_owned()),
        }
    );
    Ok(())
}

#[test]
fn test_admin_settings_set_invalid_launch_type_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());

    // Act
    let result = route_op(
        "settings.set",
        &args_object(json!({"launch_at_login": "false"})),
        &context,
    );

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_ARGS_LAUNCH_AT_LOGIN))
    );
    assert!(!settings_path(root.path()).exists());
    Ok(())
}

#[test]
fn test_admin_settings_set_invalid_icon_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());

    // Act
    let result = route_op(
        "settings.set",
        &args_object(json!({"menu_bar_icon": "sparkle"})),
        &context,
    );

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_ARGS_MENU_BAR_ICON))
    );
    assert!(!settings_path(root.path()).exists());
    Ok(())
}

#[test]
fn test_admin_settings_set_non_string_icon_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());

    // Act
    let result = route_op(
        "settings.set",
        &args_object(json!({"menu_bar_icon": 7})),
        &context,
    );

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_ARGS_MENU_BAR_ICON))
    );
    Ok(())
}

#[test]
fn test_admin_settings_set_unknown_field_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());

    // Act
    let result = route_op(
        "settings.set",
        &args_object(json!({"theme": "dark"})),
        &context,
    );

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request("unknown arg: theme"))
    );
    Ok(())
}

#[test]
fn test_admin_settings_set_rejects_recording_limit_s_write()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());

    // Act
    let result = route_op(
        "settings.set",
        &args_object(json!({"recording_limit_s": 60})),
        &context,
    );

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(
            "unknown arg: recording_limit_s"
        ))
    );
    assert!(!settings_path(root.path()).exists());
    Ok(())
}

#[test]
fn test_admin_settings_set_rejects_version_write() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());

    // Act
    let result = route_op(
        "settings.set",
        &args_object(json!({"version": 1})),
        &context,
    );

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request("unknown arg: version"))
    );
    Ok(())
}

#[test]
fn test_admin_settings_set_empty_args_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());

    // Act
    let result = route_op("settings.set", &args_object(json!({})), &context);

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_ARGS_SETTINGS_EMPTY))
    );
    Ok(())
}

#[test]
fn test_admin_settings_set_missing_args_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());

    // Act
    let result = route_op("settings.set", &Map::new(), &context);

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_ARGS_SETTINGS_EMPTY))
    );
    Ok(())
}

#[test]
fn test_admin_settings_set_non_object_args_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());

    // Act
    let result = route_op(
        "settings.set",
        &args_object(json!("not-an-object")),
        &context,
    );

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(ERROR_ARGS_OBJECT))
    );
    Ok(())
}

#[test]
fn test_admin_settings_set_malformed_existing_file_returns_invalid_request_and_keeps_file()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());
    let path = settings_path(root.path());
    let malformed = b"{not json".to_vec();
    fs::write(&path, &malformed)?;

    // Act
    let result = route_op(
        "settings.set",
        &args_object(json!({"launch_at_login": false})),
        &context,
    );

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(
            AccessError::Json.to_string()
        ))
    );
    assert_eq!(fs::read(&path)?, malformed);
    Ok(())
}

#[test]
fn test_admin_settings_set_version_mismatch_existing_file_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());
    let path = settings_path(root.path());
    let existing = br#"{"version":2}"#.to_vec();
    fs::write(&path, &existing)?;

    // Act
    let result = route_op(
        "settings.set",
        &args_object(json!({"launch_at_login": false})),
        &context,
    );

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(
            AccessError::VersionMismatch { found: 2 }.to_string()
        ))
    );
    assert_eq!(fs::read(&path)?, existing);
    Ok(())
}

#[test]
fn test_admin_settings_set_write_error_returns_invalid_request()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let store = PreviewStore::new();
    let context = settings_context(&store, root.path());
    let lock = root.path().join("settings.json.lock");
    fs::write(&lock, std::process::id().to_string())?;

    // Act
    let result = route_op(
        "settings.set",
        &args_object(json!({"launch_at_login": false})),
        &context,
    );

    // Assert
    assert_eq!(
        result,
        Err(ProtocolError::invalid_request(
            AccessError::LockHeld.to_string()
        ))
    );
    assert!(!settings_path(root.path()).exists());
    Ok(())
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the preview frame store states and admin gate.

use cu_core::attachment::encode_base64;
use serde_json::json;

use super::{PreviewError, PreviewState, PreviewStore};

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

#[test]
fn rt34_preview_frame_store() {
    // Arrange
    let store = PreviewStore::new();
    let frame = vec![0xFF, 0xD8, 0x42, 0x19];
    store.start_session("session-a");
    assert!(store.put_frame("session-a", frame.clone()));

    // Act
    let value = store.preview_get_value(Some("session-a"), &allowed);
    store.end_session("session-a");
    let ended = store.preview_get_value(Some("session-a"), &allowed);

    // Assert
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["state"], json!("live"));
    assert_eq!(value["frame_base64"], json!(encode_base64(&frame)));
    assert_eq!(value.get("frame_jpeg"), None);
    assert_eq!(ended["state"], json!("unavailable"));
    assert_eq!(ended.get("frame_base64"), None);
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

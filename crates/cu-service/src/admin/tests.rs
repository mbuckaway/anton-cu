// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the preview frame store states and admin gate.

use std::path::Path;

use cu_core::attachment::encode_base64;
use serde_json::json;

use super::{PreviewError, PreviewReply, PreviewState, PreviewStore};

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

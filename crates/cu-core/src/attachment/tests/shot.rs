// SPDX-License-Identifier: LicenseRef-Proprietary

//! Frozen RE3 parity selectors shot09–shot11 (unit).

use super::{SCREENSHOT_ID, per_window, top_level};
use crate::attachment::Attachment;
use crate::uds::handshake::sha256_hex;

const PAYLOAD: &str = "aGVsbG8=";

#[test]
fn shot09_top_level_attachment() {
    let attachment = top_level(PAYLOAD, Some("abc")).expect("top-level attachment");
    let value = serde_json::to_value(&attachment).expect("serialize attachment");
    assert_eq!(value["id"], "screenshot");
    assert_eq!(value["screenshot_id"], "abc");
    assert_eq!(value["mime_type"], "image/jpeg");
    assert_eq!(value["byte_length"], 5);
    assert_eq!(value["data_base64"], PAYLOAD);
    assert_eq!(value["sha256"], sha256_hex(b"hello"));
    assert!(value.get("window_id").is_none());
    let fallback = top_level(PAYLOAD, None).expect("fallback top-level attachment");
    assert_eq!(fallback.screenshot_id, SCREENSHOT_ID);
    let keys: Vec<&String> = value.as_object().expect("object").keys().collect();
    assert_eq!(keys.len(), 6, "five source keys plus sha256");
}

#[test]
fn shot10_per_window_attachment() {
    let attachment = per_window(PAYLOAD, Some("shot-a"), Some(7), 0, Some("top"))
        .expect("per-window attachment");
    assert_eq!(attachment.id, "screenshot:7");
    assert_eq!(attachment.window_id, Some(7));
    let fallback = per_window(PAYLOAD, Some("shot-b"), None, 2, Some("top"))
        .expect("fallback per-window attachment");
    assert_eq!(fallback.id, "screenshot:2");
    assert_eq!(fallback.window_id, Some(0));
    assert_eq!(
        per_window(PAYLOAD, Some("top"), Some(7), 0, Some("top")),
        None,
        "dedupe against the top-level screenshot id"
    );
}

#[test]
fn shot11_attachment_sha256() {
    let attachment: Attachment = top_level(PAYLOAD, None).expect("top-level attachment");
    assert_eq!(attachment.sha256, sha256_hex(b"hello"));
    assert_ne!(
        attachment.sha256,
        sha256_hex(PAYLOAD.as_bytes()),
        "sha256 is over decoded image bytes, not the base64 text"
    );
    assert_eq!(attachment.byte_length, 5);
}

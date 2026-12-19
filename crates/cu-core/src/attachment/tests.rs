// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the attachment assembly (RE3 RT32).

use serde_json::{Map, json};

use super::{
    Attachment, MIME_TYPE, SCREENSHOT_ID, WINDOW_PREFIX, decode_base64, encode_base64, per_window,
    top_level, top_level_id,
};
use crate::uds::handshake::sha256_hex;

mod shot;

const PAYLOAD: &str = "aGVsbG8=";

#[test]
fn test_attachment_decode_base64_accepts_padded_and_rejects_invalid() {
    assert_eq!(decode_base64("aGVsbG8="), Some(b"hello".to_vec()));
    assert_eq!(decode_base64("aGVsbG8"), None);
    assert_eq!(decode_base64("aGVs!G8="), None);
}

#[test]
fn test_attachment_top_level_uses_fallbacks_and_decoded_length() {
    let attachment = top_level(PAYLOAD, None);
    assert_eq!(
        attachment,
        Some(Attachment {
            id: SCREENSHOT_ID.to_owned(),
            screenshot_id: SCREENSHOT_ID.to_owned(),
            window_id: None,
            mime_type: MIME_TYPE.to_owned(),
            byte_length: 5,
            data_base64: PAYLOAD.to_owned(),
            sha256: sha256_hex(b"hello"),
        })
    );
    assert_eq!(top_level("not-base64", None), None);
}

#[test]
fn test_attachment_per_window_uses_window_id_or_index_and_dedupes() {
    let with_window = per_window(PAYLOAD, Some("shot-1"), Some(7), 0, Some("top"));
    let by_index = per_window(PAYLOAD, Some("shot-2"), None, 3, Some("top"));
    let deduped = per_window(PAYLOAD, Some("top"), Some(7), 0, Some("top"));

    assert_eq!(
        with_window.expect("window attachment").id,
        format!("{WINDOW_PREFIX}7")
    );
    assert_eq!(
        by_index.expect("index attachment").id,
        format!("{WINDOW_PREFIX}3")
    );
    assert_eq!(deduped, None);
}

#[test]
fn test_attachment_decode_base64_rejects_invalid_sextets_and_padding() {
    assert_eq!(decode_base64(""), Some(Vec::new()));
    assert_eq!(decode_base64("QQ=="), Some(b"A".to_vec()));
    assert_eq!(decode_base64("QUI="), Some(b"AB".to_vec()));
    assert_eq!(decode_base64("QUJD"), Some(b"ABC".to_vec()));
    for invalid in ["A", "QQQ", "!AAA", "A!AA", "AA!A", "AAA!", "A===", "AA=A"] {
        assert_eq!(decode_base64(invalid), None, "{invalid}");
    }
}

#[test]
fn decode_base64_rejects_padding_in_non_final_chunk() {
    assert_eq!(decode_base64("AA==AAAA"), None);
    assert_eq!(decode_base64("AAA=AAAA"), None);
    assert_eq!(decode_base64("QUI=QUJD"), None);
    assert_eq!(decode_base64("QQ==QQ=="), None);
}

#[test]
fn decode_base64_accepts_padding_only_in_final_chunk() {
    assert_eq!(decode_base64("QUJDAA=="), Some(b"ABC\0".to_vec()));
    assert_eq!(decode_base64("QUJDQUI="), Some(b"ABCAB".to_vec()));
    assert_eq!(decode_base64("QUJDQUJD"), Some(b"ABCABC".to_vec()));
    assert_eq!(decode_base64(""), Some(Vec::new()));
}

#[test]
fn attachment_builder_rejects_mid_stream_padding_base64() {
    assert_eq!(top_level("AA==AAAA", None), None);
    assert_eq!(per_window("AA==AAAA", None, Some(1), 0, None), None);
}

#[test]
fn test_attachment_per_window_handles_none_sides_and_window_id_fallback() {
    let both_none = per_window(PAYLOAD, None, None, 2, None).expect("none sides");
    assert_eq!(both_none.id, format!("{WINDOW_PREFIX}2"));
    assert_eq!(both_none.screenshot_id, SCREENSHOT_ID);
    assert_eq!(both_none.window_id, Some(0));

    let top_none = per_window(PAYLOAD, Some("shot"), Some(6), 0, None).expect("top none");
    assert_eq!(top_none.id, format!("{WINDOW_PREFIX}6"));
    assert_eq!(top_none.screenshot_id, "shot");
    assert_eq!(top_none.window_id, Some(6));

    let element_none = per_window(PAYLOAD, None, Some(5), 0, Some("top")).expect("element none");
    assert_eq!(element_none.id, format!("{WINDOW_PREFIX}5"));
    assert_eq!(element_none.screenshot_id, SCREENSHOT_ID);
    assert_eq!(per_window("not-base64", None, None, 0, None), None);
}

#[test]
fn test_attachment_top_level_defaults_and_explicit_screenshot_id() {
    let explicit = top_level(PAYLOAD, Some("shot-9")).expect("explicit id");
    assert_eq!(explicit.id, SCREENSHOT_ID);
    assert_eq!(explicit.screenshot_id, "shot-9");
    assert_eq!(explicit.window_id, None);
}

#[test]
fn test_attachment_top_level_id_reads_only_string_values() {
    let mut map = Map::new();
    assert_eq!(top_level_id(&map), None);
    map.insert("screenshot_id".to_owned(), json!(7));
    assert_eq!(top_level_id(&map), None);
    map.insert("screenshot_id".to_owned(), json!("shot-1"));
    assert_eq!(top_level_id(&map), Some("shot-1".to_owned()));
}

#[test]
fn test_attachment_encode_base64_pads_chunk_lengths_one_two_and_three() {
    assert_eq!(encode_base64(b""), "");
    assert_eq!(encode_base64(b"A"), "QQ==");
    assert_eq!(encode_base64(b"AB"), "QUI=");
    assert_eq!(encode_base64(b"ABC"), "QUJD");
    assert_eq!(encode_base64(b"hello"), "aGVsbG8=");
    assert_eq!(
        decode_base64(&encode_base64(b"hello world")),
        Some(b"hello world".to_vec())
    );
}

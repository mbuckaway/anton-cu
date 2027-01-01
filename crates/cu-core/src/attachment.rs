// SPDX-License-Identifier: MIT

//! Screenshot attachment assembly (RE3 RT32).
//!
//! `Attachment`, [`top_level`] and [`per_window`] are the single source of
//! truth for the five source keys (`id`, `screenshot_id`, `mime_type`,
//! `byte_length`, `data_base64`) plus the target-only RD-12 `sha256` over the
//! decoded image bytes (D-19).

use serde::{Deserialize, Serialize};

use crate::uds::handshake::sha256_hex;
use crate::uds::json::WireKeys;

/// The default screenshot id and top-level attachment id.
pub const SCREENSHOT_ID: &str = "screenshot";

/// The per-window attachment id prefix.
pub const WINDOW_PREFIX: &str = "screenshot:";

/// The source media type for hydrated images.
pub const MIME_TYPE: &str = "image/jpeg";

/// One tool result attachment.
///
/// `sha256` is always populated (`DESIGN.md` §6.3; RD-12). `window_id` is
/// omitted on the top-level attachment and is a numeric value on per-window
/// attachments, matching the source (`element["window_id"] as? Int ?? 0`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    /// The attachment id.
    #[serde(rename = "id")]
    pub id: String,
    /// The screenshot the attachment belongs to.
    #[serde(rename = "screenshot_id")]
    pub screenshot_id: String,
    /// The window the attachment belongs to; absent on top-level attachments.
    #[serde(rename = "window_id", default, skip_serializing_if = "Option::is_none")]
    pub window_id: Option<i64>,
    /// The media type of the decoded bytes.
    #[serde(rename = "mime_type")]
    pub mime_type: String,
    /// The decoded byte length.
    #[serde(rename = "byte_length")]
    pub byte_length: u64,
    /// The base64 payload.
    #[serde(rename = "data_base64")]
    pub data_base64: String,
    /// The hash of the decoded bytes.
    #[serde(rename = "sha256")]
    pub sha256: String,
}

/// Build the top-level attachment from the `image_b64` payload.
///
/// `id` is always `"screenshot"`; `screenshot_id` falls back to `"screenshot"`.
#[must_use]
pub fn top_level(data_base64: &str, screenshot_id: Option<&str>) -> Option<Attachment> {
    let id = SCREENSHOT_ID.to_owned();
    let screenshot_id = screenshot_id.unwrap_or(SCREENSHOT_ID).to_owned();
    make_attachment(id, screenshot_id, None, data_base64)
}

/// Build a per-window attachment from one `screenshots` element.
///
/// The id is `screenshot:<window_id>` with the array `index` as fallback;
/// `window_id` is `0` when absent; `screenshot_id` falls back to `"screenshot"`.
/// Return `None` when the base64 is invalid or the id equals the top-level id.
#[must_use]
pub fn per_window(
    data_base64: &str,
    screenshot_id: Option<&str>,
    window_id: Option<i64>,
    index: usize,
    top_level_id: Option<&str>,
) -> Option<Attachment> {
    let element_id = screenshot_id;
    let duplicate = element_id
        .zip(top_level_id)
        .is_some_and(|(element, top)| element == top);
    if duplicate {
        return None;
    }
    let screenshot_id = element_id.unwrap_or(SCREENSHOT_ID).to_owned();
    let id = match window_id {
        Some(value) => format!("{WINDOW_PREFIX}{value}"),
        None => format!("{WINDOW_PREFIX}{index}"),
    };
    let window_id = Some(window_id.unwrap_or(0));
    make_attachment(id, screenshot_id, window_id, data_base64)
}

/// Build one attachment from a base64 payload, or return `None` when invalid.
fn make_attachment(
    id: String,
    screenshot_id: String,
    window_id: Option<i64>,
    data_base64: &str,
) -> Option<Attachment> {
    let decoded = decode_base64(data_base64)?;
    let byte_length = u64::try_from(decoded.len()).ok()?;
    Some(Attachment {
        id,
        screenshot_id,
        window_id,
        mime_type: MIME_TYPE.to_owned(),
        byte_length,
        sha256: sha256_hex(&decoded),
        data_base64: data_base64.to_owned(),
    })
}

/// Decode strict standard base64, matching `Foundation.Data(base64Encoded:options: 0)`.
///
/// Padding (`=`) is accepted only in the final quartet. Return `None` for
/// invalid base64.
#[must_use]
pub fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if bytes.len() % 4 != 0 {
        return None;
    }
    let chunk_count = bytes.len() / 4;
    let mut decoded = Vec::with_capacity(chunk_count * 3);
    for (index, chunk) in bytes.chunks_exact(4).enumerate() {
        let is_final = index + 1 == chunk_count;
        decode_chunk(chunk, is_final, &mut decoded)?;
    }
    Some(decoded)
}

fn decode_chunk(chunk: &[u8], is_final: bool, decoded: &mut Vec<u8>) -> Option<()> {
    let [first, second, third, fourth] = chunk else {
        return None;
    };
    let a = base64_sextet(*first)?;
    let b = base64_sextet(*second)?;
    match (*third, *fourth) {
        (b'=', b'=') if is_final => decoded.push((a << 2) | (b >> 4)),
        (c, b'=') if is_final => {
            let c = base64_sextet(c)?;
            decoded.push((a << 2) | (b >> 4));
            decoded.push(((b & 0x0f) << 4) | (c >> 2));
        }
        (third, fourth) => {
            let c = base64_sextet(third)?;
            let d = base64_sextet(fourth)?;
            decoded.push((a << 2) | (b >> 4));
            decoded.push(((b & 0x0f) << 4) | (c >> 2));
            decoded.push(((c & 0x03) << 6) | d);
        }
    }
    Some(())
}

fn base64_sextet(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Read the top-level screenshot id from a result map.
#[must_use]
pub fn top_level_id(map: &serde_json::Map<String, serde_json::Value>) -> Option<String> {
    map.get(WireKeys::SCREENSHOT_ID)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

/// Encode bytes as standard padded base64 for the attachment payload.
#[must_use]
pub fn encode_base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        out.push(ALPHABET[(b0 >> 2) as usize] as char);
        out.push(ALPHABET[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[(b2 & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests;

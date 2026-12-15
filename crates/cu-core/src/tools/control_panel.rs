// SPDX-License-Identifier: LicenseRef-Proprietary

//! The two `control_panel.*` pseudo-tools.
//!
//! Each name is compared as exact raw bytes before any JSON parsing. The pair
//! sits outside the 21-tool method list and each call returns one reply.

/// The `control_panel.open` pseudo-tool name.
pub const OPEN: &str = "control_panel.open";

/// The `control_panel.open_bu` pseudo-tool name.
pub const OPEN_BU: &str = "control_panel.open_bu";

/// The exact 18 bytes of `control_panel.open`.
pub const OPEN_LITERAL: [u8; 18] = *b"control_panel.open";

/// The exact 21 bytes of `control_panel.open_bu`.
pub const OPEN_BU_LITERAL: [u8; 21] = *b"control_panel.open_bu";

/// The single `OkResult` reply, with the source's encoder fallback bytes.
pub const OK_REPLY: &[u8] = br#"{"ok":true}"#;

/// Return true when `bytes` is exactly `control_panel.open`.
#[must_use]
pub fn is_open(bytes: &[u8]) -> bool {
    bytes == OPEN_LITERAL
}

/// Return true when `bytes` is exactly `control_panel.open_bu`.
#[must_use]
pub fn is_open_bu(bytes: &[u8]) -> bool {
    bytes == OPEN_BU_LITERAL
}

/// Return the single reply for `control_panel.open`, or `None`.
#[must_use]
pub fn open(bytes: &[u8]) -> Option<&'static [u8]> {
    if is_open(bytes) { Some(OK_REPLY) } else { None }
}

/// Return the single reply for `control_panel.open_bu`, or `None`.
#[must_use]
pub fn open_bu(bytes: &[u8]) -> Option<&'static [u8]> {
    if is_open_bu(bytes) {
        Some(OK_REPLY)
    } else {
        None
    }
}

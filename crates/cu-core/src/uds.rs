// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `ANTON-CU-UDS-1` wire: framing, the result envelope and the wire keys.
//!
//! Each codec works on bytes. The socket loops that call them live in
//! `cu-service`; the crate links no platform framework.

pub mod approval;
pub mod cancel;
pub mod conn;
pub mod deadline;
pub mod diagnostics;
pub mod dispatch;
pub mod frame;
pub mod handshake;
pub mod invoke;
pub mod json;
pub mod menu;
pub mod pending;
pub mod response;
pub mod token;

/// Create a random UUID in 8-4-4-4-12 text form.
///
/// The handshake reply uses this for its session id and observation context.
#[must_use]
pub fn new_uuid() -> String {
    uuid::Uuid::new_v4().hyphenated().to_string()
}

/// Return true when `text` is a UUID in 8-4-4-4-12 text form.
#[must_use]
pub fn is_uuid(text: &str) -> bool {
    uuid::Uuid::parse_str(text).is_ok()
}

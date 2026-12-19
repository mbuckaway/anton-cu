// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `cancel` message handler.
//!
//! A cancel requires a `request_id` and a `session_id` that match an in-flight
//! pending request. A miss replies `request_not_found` with `request is not in
//! flight`. A hit records the cancel with the first-wins stop stamp, closes the
//! completion latch before any I/O, cancels the input request and replies
//! `error_code:"cancelled"`.

use serde::Serialize;
use serde_json::{Map, Value};

use super::dispatch::ProtocolError;
use super::invoke::Session;
use super::json::{RpcId, WireKeys};
use crate::clock::Clock;

/// The exact refusal message when the request is unknown or not in flight.
pub const ERROR_NOT_IN_FLIGHT: &str = "request is not in flight";

/// The exact cancel reply message.
pub const ERROR_CANCELLED: &str = "runtime request cancelled";

/// The error code of the successful cancel reply.
pub const ERROR_CODE_CANCELLED: &str = "cancelled";

/// The interruption reason that a cancel records.
pub const REASON_CANCELLED: &str = super::diagnostics::REASON_CANCELLED;

/// The first-class outcome of one cancel message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CancelOutcome {
    /// The request was in flight; carries the encoded reply and one
    /// interruption line.
    Cancelled {
        /// The compact six-key cancelled reply.
        reply: Vec<u8>,
        /// One compact interruption line, including its trailing newline.
        interruption: String,
    },
    /// No matching in-flight request; carries the typed refusal.
    NotFound(ProtocolError),
}

/// Handle one `cancel` message against `session`.
///
/// Require a non-empty `request_id` and a `session_id` equal to the session's
/// own id, then interrupt the in-flight pending request. The completion latch
/// and the first-wins stop stamp are written before the reply is encoded.
#[must_use]
pub fn cancel(
    session: &mut Session,
    id: &RpcId,
    object: &Map<String, Value>,
    clock: &dyn Clock,
) -> CancelOutcome {
    let Some(request_id) = read_field(object, WireKeys::REQUEST_ID) else {
        return not_found();
    };
    let Some(session_id) = read_field(object, WireKeys::SESSION_ID) else {
        return not_found();
    };
    if session_id != session.session_id() {
        return not_found();
    }
    match session
        .pending_mut()
        .interrupt_with_clock(request_id, REASON_CANCELLED, clock)
    {
        Some(interruption) => CancelOutcome::Cancelled {
            reply: encode_reply(id, request_id, session_id),
            interruption: interruption.line(),
        },
        None => not_found(),
    }
}

/// Build the `request_not_found` refusal.
fn not_found() -> CancelOutcome {
    CancelOutcome::NotFound(ProtocolError::request_not_found(ERROR_NOT_IN_FLIGHT))
}

/// Read a non-empty string field from `object`.
fn read_field<'a>(object: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    object
        .get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
}

/// The six-key cancelled reply.
#[derive(Serialize)]
struct CancelReply<'a> {
    id: &'a RpcId,
    ok: bool,
    request_id: &'a str,
    session_id: &'a str,
    error_code: &'static str,
    error: &'static str,
}

/// Encode the compact cancelled reply.
fn encode_reply(id: &RpcId, request_id: &str, session_id: &str) -> Vec<u8> {
    let reply = CancelReply {
        id,
        ok: false,
        request_id,
        session_id,
        error_code: ERROR_CODE_CANCELLED,
        error: ERROR_CANCELLED,
    };
    serde_json::to_vec(&reply).unwrap_or_default()
}

#[cfg(test)]
mod tests;

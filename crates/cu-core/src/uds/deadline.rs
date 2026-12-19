// SPDX-License-Identifier: LicenseRef-Proprietary

//! The per-request deadline timer and the first-wins completion latch.
//!
//! A request deadline is `now + deadline_ms` over the injected monotonic
//! clock. Expiry sets the interruption flag, the cancelled flag, the
//! first-wins stop stamp and the completion latch before any I/O, cancels the
//! input request, logs `deadline_exceeded` and replies six keys with the
//! 79-byte error text.

use std::time::Duration;

use serde::Serialize;

use super::invoke::InvokeRequest;
use super::json::RpcId;
use super::pending::Pending;
use crate::clock::Clock;

/// The error code of the deadline expiry reply.
pub const ERROR_CODE_DEADLINE_EXCEEDED: &str = "deadline_exceeded";

/// The 79-byte deadline expiry text.
pub const ERROR_DEADLINE_EXCEEDED: &str =
    "runtime request deadline exceeded; if input started, re-observe before retrying";

/// The byte length of [`ERROR_DEADLINE_EXCEEDED`].
pub const ERROR_DEADLINE_EXCEEDED_LEN: usize = 79;

/// The interruption reason that a deadline expiry records.
pub const REASON_DEADLINE_EXCEEDED: &str = super::diagnostics::REASON_DEADLINE_EXCEEDED;

/// The monotonic deadline of one request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deadline {
    started: Duration,
    expires: Option<Duration>,
}

impl Deadline {
    /// Start a deadline of `deadline_ms` from `now`.
    ///
    /// A non-positive value, or a checked-add overflow, leaves the request
    /// with no timer (`expires()` is `None`).
    #[must_use]
    pub fn start(now: Duration, deadline_ms: i64) -> Self {
        let millis = u64::try_from(deadline_ms).ok().filter(|ms| *ms > 0);
        let expires = millis.and_then(|ms| now.checked_add(Duration::from_millis(ms)));
        Self {
            started: now,
            expires,
        }
    }

    /// Return the monotonic instant when the request started.
    #[must_use]
    pub fn started(&self) -> Duration {
        self.started
    }

    /// Return the absolute expiry instant, when a timer is armed.
    #[must_use]
    pub fn expires(&self) -> Option<Duration> {
        self.expires
    }

    /// Return whether `now` has reached the expiry instant.
    #[must_use]
    pub fn is_expired(&self, now: Duration) -> bool {
        self.expires.is_some_and(|expires| now >= expires)
    }

    /// Return whether the injected clock has reached the expiry instant.
    #[must_use]
    pub fn expired(&self, clock: &dyn Clock) -> bool {
        self.is_expired(clock.now())
    }
}

/// The first-wins outcome of a deadline completion attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeadlineOutcome {
    /// The expiry won the latch: carries the six-key reply and one
    /// interruption line.
    Expired {
        /// The compact six-key deadline reply.
        reply: Vec<u8>,
        /// One compact interruption line, including its trailing newline.
        interruption: String,
    },
    /// The request had already completed or been cancelled; send nothing.
    AlreadyCompleted,
    /// The clock has not reached the deadline yet.
    NotExpired,
}

/// Run the deadline timer for one request.
///
/// Check the injected clock first; before the deadline the latch is not
/// touched and the outcome is `NotExpired`. At or after the deadline, close
/// the completion latch, set the interruption flag, the cancelled flag and
/// the first-wins stop stamp, cancel the input request, then build the reply
/// and the interruption line. Return `AlreadyCompleted` after the latch has
/// fired, so the reply and the deadline cannot both produce a message.
#[must_use]
pub fn complete(
    pending: &mut Pending,
    id: &RpcId,
    request: &InvokeRequest,
    session_id: &str,
    deadline: &Deadline,
    clock: &dyn Clock,
) -> DeadlineOutcome {
    let now = clock.now();
    if !deadline.is_expired(now) {
        return DeadlineOutcome::NotExpired;
    }
    let Some(interruption) = pending.interrupt(&request.request_id, REASON_DEADLINE_EXCEEDED, now)
    else {
        return DeadlineOutcome::AlreadyCompleted;
    };
    DeadlineOutcome::Expired {
        reply: encode_reply(id, &request.request_id, session_id),
        interruption: interruption.line(),
    }
}

/// The six-key deadline reply.
#[derive(Serialize)]
struct DeadlineReply<'a> {
    id: &'a RpcId,
    ok: bool,
    request_id: &'a str,
    session_id: &'a str,
    error_code: &'static str,
    error: &'static str,
}

/// Encode the compact deadline reply.
fn encode_reply(id: &RpcId, request_id: &str, session_id: &str) -> Vec<u8> {
    let reply = DeadlineReply {
        id,
        ok: false,
        request_id,
        session_id,
        error_code: ERROR_CODE_DEADLINE_EXCEEDED,
        error: ERROR_DEADLINE_EXCEEDED,
    };
    serde_json::to_vec(&reply).unwrap_or_default()
}

#[cfg(test)]
mod tests;

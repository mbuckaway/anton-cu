// SPDX-License-Identifier: LicenseRef-Proprietary

//! The pending-request registry keyed by `request_id`.
//!
//! A completed or abandoned entry stays in the map. Logical close skips
//! completed entries, marks the rest cancelled `"disconnected"` and leaves
//! every entry in place. The registry also carries the per-connection input
//! session and the first-wins stop stamp used by cancel, deadline expiry and
//! disconnect.

use std::collections::BTreeMap;
use std::time::Duration;

use super::diagnostics::Diagnostics;
use crate::clock::Clock;

/// The cancellation reason that a logical close records.
pub const DISCONNECTED_REASON: &str = "disconnected";

pub use super::diagnostics::{REASON_CANCELLED, REASON_DEADLINE_EXCEEDED};

/// The per-connection input session that a cancelled request or close stops.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputSession {
    id: String,
    closed: bool,
    cancelled_requests: Vec<String>,
}

impl InputSession {
    /// Create an open input session with `id`.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            closed: false,
            cancelled_requests: Vec::new(),
        }
    }

    /// Return the session id.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Return whether the session was closed.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Close the session; return true when this call closed it.
    pub fn close(&mut self) -> bool {
        if self.closed {
            return false;
        }
        self.closed = true;
        true
    }

    /// Record cancellation of `request_id`; return true when it was new.
    pub fn cancel_request(&mut self, request_id: &str) -> bool {
        if self.is_request_cancelled(request_id) {
            return false;
        }
        self.cancelled_requests.push(request_id.to_owned());
        true
    }

    /// Return the request ids whose input requests were cancelled, in order.
    #[must_use]
    pub fn cancelled_requests(&self) -> &[String] {
        &self.cancelled_requests
    }

    /// Return whether `request_id` was cancelled on this input session.
    #[must_use]
    pub fn is_request_cancelled(&self, request_id: &str) -> bool {
        self.cancelled_requests
            .iter()
            .any(|cancelled| cancelled == request_id)
    }
}

/// One pending request record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingEntry {
    request_id: String,
    method: String,
    completed: bool,
    cancelled_reason: Option<&'static str>,
    stopped_ns: Option<u128>,
    diagnostics: Diagnostics,
}

impl PendingEntry {
    /// Return the request id.
    #[must_use]
    pub fn request_id(&self) -> &str {
        &self.request_id
    }

    /// Return the invoked method name.
    #[must_use]
    pub fn method(&self) -> &str {
        &self.method
    }

    /// Return whether the request already completed.
    #[must_use]
    pub fn completed(&self) -> bool {
        self.completed
    }

    /// Return the first cancellation reason, when the request was cancelled.
    #[must_use]
    pub fn cancelled_reason(&self) -> Option<&'static str> {
        self.cancelled_reason
    }

    /// Return whether a cancellation reason is recorded.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled_reason.is_some()
    }

    /// Return the first-wins stop stamp in monotonic nanoseconds.
    #[must_use]
    pub fn stopped_ns(&self) -> Option<u128> {
        self.stopped_ns
    }

    /// Return the request's stage diagnostics snapshot.
    #[must_use]
    pub fn diagnostics(&self) -> &Diagnostics {
        &self.diagnostics
    }
}

/// One interrupted request, ready to format as a diagnostics line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interruption {
    /// The interrupted request id.
    pub request_id: String,
    /// The invoked method name.
    pub method: String,
    /// The interruption reason literal.
    pub reason: &'static str,
    /// The request's stage diagnostics snapshot.
    pub diagnostics: Diagnostics,
}

impl Interruption {
    /// Format the interruption as one compact JSON line with a newline.
    #[must_use]
    pub fn line(&self) -> String {
        super::diagnostics::record_with(
            &self.request_id,
            &self.method,
            self.reason,
            &self.diagnostics,
        )
    }
}

/// The pending-request map keyed by `request_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    entries: BTreeMap<String, PendingEntry>,
    input_session: InputSession,
    had_interruption: bool,
}

impl Default for Pending {
    fn default() -> Self {
        Self::new()
    }
}

impl Pending {
    /// Create an empty pending registry with a fresh input session.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
            input_session: InputSession::new(super::new_uuid()),
            had_interruption: false,
        }
    }

    /// Return the number of entries, including completed ones.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Return whether the registry holds no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Return whether any entry carries `request_id`.
    #[must_use]
    pub fn contains(&self, request_id: &str) -> bool {
        self.entries.contains_key(request_id)
    }

    /// Return whether `request_id` is currently in flight.
    #[must_use]
    pub fn is_in_flight(&self, request_id: &str) -> bool {
        self.entries
            .get(request_id)
            .is_some_and(|entry| !entry.completed)
    }

    /// Return whether any terminal outcome interrupted this connection.
    #[must_use]
    pub fn had_interruption(&self) -> bool {
        self.had_interruption
    }

    /// Return whether any entry is still in flight.
    ///
    /// Completed and cancelled entries are not in flight.
    #[must_use]
    pub fn has_in_flight(&self) -> bool {
        self.entries
            .values()
            .any(|entry| !entry.completed && entry.cancelled_reason.is_none())
    }

    /// Return the connection's input session.
    #[must_use]
    pub fn input_session(&self) -> &InputSession {
        &self.input_session
    }

    /// Close the connection's input session; return true when this call did.
    pub fn close_input_session(&mut self) -> bool {
        self.input_session.close()
    }

    /// Register a fresh in-flight entry for `request_id` with an empty method.
    pub fn register(&mut self, request_id: &str) {
        self.register_request(request_id, "");
    }

    /// Register a fresh in-flight entry for `request_id` and `method`.
    pub fn register_request(&mut self, request_id: &str, method: &str) {
        let entry = PendingEntry {
            request_id: request_id.to_owned(),
            method: method.to_owned(),
            completed: false,
            cancelled_reason: None,
            stopped_ns: None,
            diagnostics: Diagnostics::default(),
        };
        let _ = self.entries.insert(request_id.to_owned(), entry);
    }

    /// Mark `request_id` completed without removing its entry.
    ///
    /// Return true when the entry existed.
    pub fn complete(&mut self, request_id: &str) -> bool {
        let Some(entry) = self.entries.get_mut(request_id) else {
            return false;
        };
        entry.completed = true;
        true
    }

    /// Claim the first-wins completion latch for a handler result.
    ///
    /// Return true when the entry was still in flight and is now completed;
    /// return false when it is unknown, already completed or already
    /// cancelled.
    pub fn try_complete(&mut self, request_id: &str) -> bool {
        let Some(entry) = self.entries.get_mut(request_id) else {
            return false;
        };
        if entry.completed || entry.cancelled_reason.is_some() {
            return false;
        }
        entry.completed = true;
        true
    }

    /// Interrupt an in-flight request with `reason`, reading `clock` once.
    ///
    /// Return `None` for an unknown, completed or already-cancelled request
    /// without reading the clock.
    pub fn interrupt_with_clock(
        &mut self,
        request_id: &str,
        reason: &'static str,
        clock: &dyn Clock,
    ) -> Option<Interruption> {
        let live = self
            .entries
            .get(request_id)
            .is_some_and(|entry| !entry.completed && entry.cancelled_reason.is_none());
        if !live {
            return None;
        }
        let now = clock.now();
        self.interrupt(request_id, reason, now)
    }

    /// Interrupt an in-flight request with `reason` at monotonic time `now`.
    ///
    /// Close the completion latch, record the first-wins stop stamp and cancel
    /// the request's input. Return the interruption descriptor when the
    /// request was still in flight; return `None` for an unknown, completed or
    /// already-cancelled request.
    pub fn interrupt(
        &mut self,
        request_id: &str,
        reason: &'static str,
        now: Duration,
    ) -> Option<Interruption> {
        let (method, diagnostics) = {
            let entry = self.entries.get_mut(request_id)?;
            if entry.completed || entry.cancelled_reason.is_some() {
                return None;
            }
            entry.cancelled_reason = Some(reason);
            entry.completed = true;
            let _ = entry.stopped_ns.get_or_insert(now.as_nanos());
            (entry.method.clone(), entry.diagnostics.clone())
        };
        self.had_interruption = true;
        let _ = self.input_session.cancel_request(request_id);
        Some(Interruption {
            request_id: request_id.to_owned(),
            method,
            reason,
            diagnostics,
        })
    }

    /// Mark every non-completed entry cancelled `"disconnected"`.
    ///
    /// Leave every entry in place and keep the first cancellation reason.
    /// Read the first-wins stop stamp from `clock`. Return the interruptions
    /// for the entries that were newly marked.
    #[must_use]
    pub fn disconnect_with_clock(&mut self, clock: &dyn Clock) -> Vec<Interruption> {
        let now = clock.now();
        self.disconnect_entries(Some(now))
    }

    /// Mark every non-completed entry cancelled `"disconnected"`.
    ///
    /// Leave every entry in place and keep the first cancellation reason.
    /// Return the interruptions for the entries that were newly marked.
    #[must_use]
    pub fn cancel_all_entries(&mut self) -> Vec<Interruption> {
        self.disconnect_entries(None)
    }

    /// Mark every non-completed entry cancelled `"disconnected"`.
    ///
    /// Leave every entry in place and keep the first cancellation reason.
    /// Return the request ids newly marked.
    pub fn cancel_all(&mut self) -> Vec<String> {
        self.disconnect_entries(None)
            .into_iter()
            .map(|interruption| interruption.request_id)
            .collect()
    }

    /// Mark the live entries disconnected and build their interruptions.
    fn disconnect_entries(&mut self, now: Option<Duration>) -> Vec<Interruption> {
        let mut interruptions = Vec::new();
        for (request_id, entry) in &mut self.entries {
            if entry.completed || entry.cancelled_reason.is_some() {
                continue;
            }
            entry.cancelled_reason = Some(DISCONNECTED_REASON);
            if let Some(now) = now {
                let _ = entry.stopped_ns.get_or_insert(now.as_nanos());
            }
            interruptions.push(Interruption {
                request_id: request_id.clone(),
                method: entry.method.clone(),
                reason: DISCONNECTED_REASON,
                diagnostics: entry.diagnostics.clone(),
            });
        }
        interruptions
    }

    /// Return the entry for `request_id`.
    #[must_use]
    pub fn entry(&self, request_id: &str) -> Option<&PendingEntry> {
        self.entries.get(request_id)
    }

    /// Return the cancellation reason for `request_id`.
    #[must_use]
    pub fn cancelled_reason(&self, request_id: &str) -> Option<&'static str> {
        self.entry(request_id)
            .and_then(PendingEntry::cancelled_reason)
    }
}

#[cfg(test)]
mod tests;

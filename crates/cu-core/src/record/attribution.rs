// SPDX-License-Identifier: LicenseRef-Proprietary

//! Task attribution and scoped receipts for agent tool calls (RT84).
//!
//! [`RecordedActionClient`] maps `RecordedActionClient.taskID` and
//! `RecordingRuntime.scopedReceipts`: the connection's hello
//! `recording_task_id` binds its calls to a task, a per-call context task id
//! overrides that binding, a repeat request gets its cached receipt, and an
//! event whose expected session id does not match is dropped and counted.

use std::collections::BTreeMap;

use serde_json::Value;

/// One cached reply for a task-scoped repeat request.
#[derive(Debug, Clone, PartialEq)]
pub struct ScopedReceipt {
    /// The request id that produced the reply.
    pub request_id: String,
    /// The task id that the request was attributed to.
    pub task_id: Option<String>,
    /// The cached reply value.
    pub value: Value,
}

/// The action client of one agent connection.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecordedActionClient {
    /// The task id bound to the connection by `hello`.
    pub task_id: Option<String>,
    /// The cached replies for repeat requests, keyed by request id.
    pub scoped_receipts: BTreeMap<String, ScopedReceipt>,
    suppressed_event_count: u64,
}

impl RecordedActionClient {
    /// Create a client bound to `task_id`.
    #[must_use]
    pub fn new(task_id: Option<String>) -> Self {
        Self {
            task_id,
            scoped_receipts: BTreeMap::new(),
            suppressed_event_count: 0,
        }
    }

    /// Return the task id bound to the connection.
    #[must_use]
    pub fn task_id(&self) -> Option<&str> {
        self.task_id.as_deref()
    }

    /// Replace the task id bound to the connection.
    pub fn set_task_id(&mut self, task_id: Option<String>) {
        self.task_id = task_id;
    }

    /// Return the task id that attributes one call.
    ///
    /// A per-call context task id takes precedence over the connection
    /// binding. Return `None` when neither is present.
    #[must_use]
    pub fn effective_task_id<'a>(&'a self, per_call: Option<&'a str>) -> Option<&'a str> {
        per_call.or(self.task_id.as_deref())
    }

    /// Return the cached receipt for `request_id`, when present.
    #[must_use]
    pub fn cached_receipt(&self, request_id: &str) -> Option<&ScopedReceipt> {
        self.scoped_receipts.get(request_id)
    }

    /// Cache the reply for `request_id` so a repeat request returns it.
    pub fn cache_receipt(&mut self, request_id: &str, task_id: Option<&str>, value: Value) {
        let receipt = ScopedReceipt {
            request_id: request_id.to_owned(),
            task_id: task_id.map(str::to_owned),
            value,
        };
        self.scoped_receipts.insert(request_id.to_owned(), receipt);
    }

    /// Accept an event only when `expected_session_id` is absent or matches.
    ///
    /// A mismatched event is dropped and increments
    /// [`Self::suppressed_event_count`].
    pub fn accept_expected_session(
        &mut self,
        session_id: &str,
        expected_session_id: Option<&str>,
    ) -> bool {
        if expected_session_matches(session_id, expected_session_id) {
            return true;
        }
        self.suppressed_event_count = self.suppressed_event_count.saturating_add(1);
        false
    }

    /// Return the number of events dropped for a session id mismatch.
    #[must_use]
    pub fn suppressed_event_count(&self) -> u64 {
        self.suppressed_event_count
    }
}

/// Return true when `expected_session_id` is absent or names `session_id`.
#[must_use]
pub fn expected_session_matches(session_id: &str, expected_session_id: Option<&str>) -> bool {
    expected_session_id.is_none_or(|expected| expected == session_id)
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The pending-request registry keyed by `request_id`.
//!
//! A completed or abandoned entry stays in the map. Logical close skips
//! completed entries, marks the rest cancelled `"disconnected"` and leaves
//! every entry in place.

use std::collections::BTreeMap;

/// The cancellation reason that a logical close records.
pub const DISCONNECTED_REASON: &str = "disconnected";

/// One pending request record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingEntry {
    request_id: String,
    completed: bool,
    cancelled_reason: Option<&'static str>,
}

impl PendingEntry {
    /// Return the request id.
    #[must_use]
    pub fn request_id(&self) -> &str {
        &self.request_id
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
}

/// The pending-request map keyed by `request_id`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pending {
    entries: BTreeMap<String, PendingEntry>,
}

impl Pending {
    /// Create an empty pending registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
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

    /// Register a fresh in-flight entry for `request_id`.
    pub fn register(&mut self, request_id: &str) {
        let entry = PendingEntry {
            request_id: request_id.to_owned(),
            completed: false,
            cancelled_reason: None,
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

    /// Mark every non-completed entry cancelled `"disconnected"`.
    ///
    /// Leave every entry in place and keep the first cancellation reason.
    /// Return the request ids newly marked.
    pub fn cancel_all(&mut self) -> Vec<String> {
        let mut cancelled = Vec::new();
        for (request_id, entry) in &mut self.entries {
            if entry.completed || entry.cancelled_reason.is_some() {
                continue;
            }
            entry.cancelled_reason = Some(DISCONNECTED_REASON);
            cancelled.push(request_id.clone());
        }
        cancelled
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

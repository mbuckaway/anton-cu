// SPDX-License-Identifier: LicenseRef-Proprietary

//! The memory-only observed-snapshot store with action-target pinning.
//!
//! One entry is kept per pid with no entry TTL. The 60-second TTL belongs to
//! the page lease only. `publish` mints a UUID snapshot id, records the capture
//! time and clears the page lease and the needs-observation flag. `invalidate`
//! is the only removal path and clears a matching action target.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use super::{ActionTarget, AxSnapshot, Entry};
use crate::observation::page::PageLease;

/// Describe one snapshot publication.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotPublish {
    /// The target process id.
    pub pid: i32,
    /// The captured snapshot.
    pub snapshot: AxSnapshot,
    /// The capture time on the injected monotonic clock.
    pub captured_at: Duration,
}

/// Hold one memory-only snapshot entry per pid.
#[derive(Debug, Default)]
pub struct ObservedSnapshotStore {
    action_target: Option<ActionTarget>,
    page_lease: Option<PageLease>,
    entries: HashMap<i32, Entry>,
    needs_observation: HashSet<i32>,
}

impl ObservedSnapshotStore {
    /// Create an empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Return the stored entry for `pid`, if the pid was observed.
    #[must_use]
    pub fn entry(&self, pid: i32) -> Option<Entry> {
        self.entry_ref(pid).cloned()
    }

    /// Return a borrowed view of the stored entry for `pid`.
    #[must_use]
    pub fn entry_ref(&self, pid: i32) -> Option<&Entry> {
        self.entries.get(&pid)
    }

    /// Return the capture time of the stored entry for `pid`.
    #[must_use]
    pub fn captured_at(&self, pid: i32) -> Option<Duration> {
        self.entries.get(&pid).map(|entry| entry.captured_at)
    }

    /// Resolve the snapshot for `pid`, preferring a matching pinned target.
    #[must_use]
    pub fn snapshot(&self, pid: i32) -> Option<AxSnapshot> {
        self.snapshot_ref(pid).cloned()
    }

    /// Borrow the resolved snapshot for `pid`, preferring a matching pinned target.
    #[must_use]
    pub fn snapshot_ref(&self, pid: i32) -> Option<&AxSnapshot> {
        let entry = self.entries.get(&pid)?;
        if let Some(target) = &self.action_target {
            if target.pid == pid && target.observed_id == entry.id {
                return Some(&target.snapshot);
            }
        }
        Some(&entry.snapshot)
    }

    /// Store one snapshot for a pid and return its fresh UUID snapshot id.
    pub fn publish(&mut self, publication: SnapshotPublish) -> String {
        let id = crate::uds::new_uuid();
        let entry = Entry {
            snapshot: publication.snapshot,
            captured_at: publication.captured_at,
            id: Some(id.clone()),
        };
        self.entries.insert(publication.pid, entry);
        self.page_lease = None;
        self.needs_observation.remove(&publication.pid);
        id
    }

    /// Remove the entry for `pid` and clear a matching action target.
    pub fn invalidate(&mut self, pid: i32) {
        self.entries.remove(&pid);
        self.needs_observation.insert(pid);
        if self
            .action_target
            .as_ref()
            .is_some_and(|target| target.pid == pid)
        {
            self.action_target = None;
        }
    }

    /// Replace the pinned action target.
    pub fn set_action_target(&mut self, target: Option<ActionTarget>) {
        self.action_target = target;
    }

    /// Return the pinned action target.
    #[must_use]
    pub fn action_target(&self) -> Option<&ActionTarget> {
        self.action_target.as_ref()
    }

    /// Replace the page lease.
    pub fn set_page_lease(&mut self, lease: Option<PageLease>) {
        self.page_lease = lease;
    }

    /// Return the page lease.
    #[must_use]
    pub fn page_lease(&self) -> Option<&PageLease> {
        self.page_lease.as_ref()
    }

    /// Return true when `pid` needs a new observation.
    #[must_use]
    pub fn needs_observation(&self, pid: i32) -> bool {
        self.needs_observation.contains(&pid)
    }
}

#[cfg(test)]
mod tests;

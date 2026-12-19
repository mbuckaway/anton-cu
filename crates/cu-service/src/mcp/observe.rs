// SPDX-License-Identifier: LicenseRef-Proprietary

//! The front-end's bounded observation-state tracker (RD-18).
//!
//! The tracker is session-scoped, keys entries by observation [`Surface`],
//! and bounds the entry count at [`DEFAULT_MAX_ENTRIES`] by default. After an
//! insert that takes the count above the bound, the minimum-revision entry is
//! removed.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::Value;

/// The default entry bound recovered from the source (`maxEntries: 128`).
pub const DEFAULT_MAX_ENTRIES: usize = 128;

/// The observation surface that keys one tracker entry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Surface(String);

impl Surface {
    /// Build a surface key from `id`.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Return the surface key text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Surface {
    fn from(id: &str) -> Self {
        Self::new(id)
    }
}

impl From<String> for Surface {
    fn from(id: String) -> Self {
        Self(id)
    }
}

/// One stored observation result and its assigned revision.
#[derive(Debug, Clone, PartialEq)]
pub struct ObservationEntry {
    /// The revision assigned at insert time.
    pub revision: u64,
    /// The stored observation value.
    pub value: Value,
}

/// One entry removed by oldest-revision eviction.
#[derive(Debug, Clone, PartialEq)]
pub struct Eviction {
    /// The surface whose entry was removed.
    pub surface: Surface,
    /// The removed entry.
    pub entry: ObservationEntry,
}

/// The outcome of recording one observation.
#[derive(Debug, Clone, PartialEq)]
pub struct Decoration {
    /// The revision assigned to this observation.
    pub revision: u64,
    /// The entry evicted by this insert, when the bound was exceeded.
    pub evicted: Option<Eviction>,
}

/// The outcome of a session-scoped reset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetOutcome {
    /// The matching session was cleared; `entries` is the count removed.
    Cleared {
        /// The number of entries removed by the reset.
        entries: usize,
    },
    /// The reset named a different session; entries were left untouched.
    SessionMismatch,
}

struct Inner {
    entries: HashMap<Surface, ObservationEntry>,
    next_revision: u64,
}

/// A session-scoped tracker of observation state with oldest-revision eviction.
pub struct ObservationStateTracker {
    session_id: String,
    max_entries: usize,
    inner: Mutex<Inner>,
}

impl ObservationStateTracker {
    /// Build a tracker for `session_id` with the default 128-entry bound.
    #[must_use]
    pub fn new(session_id: impl Into<String>) -> Self {
        Self::with_max_entries(session_id, DEFAULT_MAX_ENTRIES)
    }

    /// Build a tracker for `session_id` with a `max_entries` bound.
    #[must_use]
    pub fn with_max_entries(session_id: impl Into<String>, max_entries: usize) -> Self {
        Self {
            session_id: session_id.into(),
            max_entries,
            inner: Mutex::new(Inner {
                entries: HashMap::new(),
                next_revision: 0,
            }),
        }
    }

    /// Return the session id this tracker is scoped to.
    #[must_use]
    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// Return the configured entry bound.
    #[must_use]
    pub fn max_entries(&self) -> usize {
        self.max_entries
    }

    /// Return the current entry count.
    #[must_use]
    pub fn len(&self) -> usize {
        self.lock().entries.len()
    }

    /// Return true when the tracker holds no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lock().entries.is_empty()
    }

    /// Return the next revision that an insert will assign.
    #[must_use]
    pub fn next_revision(&self) -> u64 {
        self.lock().next_revision
    }

    /// Return the stored entry for `surface`.
    #[must_use]
    pub fn get(&self, surface: &Surface) -> Option<ObservationEntry> {
        self.lock().entries.get(surface).cloned()
    }

    /// Return the stored revision for `surface`.
    #[must_use]
    pub fn revision(&self, surface: &Surface) -> Option<u64> {
        self.lock().entries.get(surface).map(|entry| entry.revision)
    }

    /// Record `value` for `surface` under a new revision.
    ///
    /// When the entry count exceeds the bound after insert, remove the
    /// minimum-revision entry and return it in [`Decoration::evicted`].
    #[must_use]
    pub fn decorate(&self, surface: Surface, value: Value) -> Decoration {
        let mut inner = self.lock();
        let revision = inner.next_revision;
        inner.next_revision = inner.next_revision.wrapping_add(1);
        inner
            .entries
            .insert(surface, ObservationEntry { revision, value });
        let evicted = if inner.entries.len() > self.max_entries {
            evict_oldest(&mut inner.entries)
        } else {
            None
        };
        Decoration { revision, evicted }
    }

    /// Clear the entries when `session_id` matches this tracker's session.
    ///
    /// A mismatched session leaves every entry untouched. A matching reset
    /// keeps `next_revision` monotonic.
    #[must_use]
    pub fn reset(&self, session_id: &str) -> ResetOutcome {
        if session_id != self.session_id {
            return ResetOutcome::SessionMismatch;
        }
        let mut inner = self.lock();
        let entries = inner.entries.len();
        inner.entries.clear();
        ResetOutcome::Cleared { entries }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn oldest_surface(entries: &HashMap<Surface, ObservationEntry>) -> Option<Surface> {
    entries
        .iter()
        .min_by_key(|(_, entry)| entry.revision)
        .map(|(surface, _)| surface.clone())
}

fn evict_oldest(entries: &mut HashMap<Surface, ObservationEntry>) -> Option<Eviction> {
    let surface = oldest_surface(entries)?;
    entries
        .remove(&surface)
        .map(|entry| Eviction { surface, entry })
}

#[cfg(test)]
mod tests;

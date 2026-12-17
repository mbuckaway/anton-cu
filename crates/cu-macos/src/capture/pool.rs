// SPDX-License-Identifier: LicenseRef-Proprietary

//! Leased capture session pool semantics (RE3 RT30 / U-28).

/// The idle deadline in seconds (0.7.10 pool singleton `idle = 30.0`).
pub const POOL_IDLE_SECONDS: f64 = 30.0;

/// The maximum entries in the pool (0.7.10 `maximumEntries = 4`).
pub const POOL_MAX_ENTRIES: usize = 4;

/// The maintenance loop tick in milliseconds (0.7.10 `Task.sleep` 1 s).
pub const MAINTENANCE_TICK_MS: u64 = 1_000;

/// The leased path is used only under `maintainWindowCapture && window != nil`.
#[must_use]
pub const fn should_use_pool(maintain_window_capture: bool, window_id: Option<u32>) -> bool {
    maintain_window_capture && window_id.is_some()
}

/// One pool entry with its expiry deadline (monotonic seconds).
#[derive(Debug, Clone, PartialEq)]
pub struct LeaseEntry {
    /// The pool key.
    pub key: String,
    /// Absolute monotonic deadline; an entry is live while `now < deadline`.
    pub deadline: f64,
}

/// A deterministic model of the 0.7.10 `CaptureSessionPool` deadline rules.
#[derive(Debug, Clone, PartialEq)]
pub struct CaptureLeasePool {
    idle_seconds: f64,
    max_entries: usize,
    entries: Vec<LeaseEntry>,
}

impl Default for CaptureLeasePool {
    fn default() -> Self {
        Self::new(POOL_IDLE_SECONDS, POOL_MAX_ENTRIES)
    }
}

impl CaptureLeasePool {
    /// Create a pool with the given idle deadline and entry cap.
    #[must_use]
    pub fn new(idle_seconds: f64, max_entries: usize) -> Self {
        Self {
            idle_seconds,
            max_entries,
            entries: Vec::new(),
        }
    }

    /// Acquire a lease for `key` at `now`: reuse a live entry (refreshing its
    /// deadline to `now + idle`), or create a new entry, evicting the earliest
    /// deadline when the pool is full.
    pub fn acquire(&mut self, key: &str, now: f64) -> bool {
        self.sweep(now);
        let deadline = now + self.idle_seconds;
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.key == key) {
            entry.deadline = deadline;
            return false;
        }
        if self.entries.len() >= self.max_entries {
            if let Some((index, _)) =
                self.entries
                    .iter()
                    .enumerate()
                    .min_by(|(_, left), (_, right)| {
                        left.deadline
                            .partial_cmp(&right.deadline)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
            {
                self.entries.remove(index);
            }
        }
        self.entries.push(LeaseEntry {
            key: key.to_owned(),
            deadline,
        });
        true
    }

    /// Release a lease; `retain = true` refreshes the deadline to `now + idle`,
    /// while `retain = false` drops the entry.
    pub fn release(&mut self, key: &str, retain: bool, now: f64) {
        if retain {
            if let Some(entry) = self.entries.iter_mut().find(|entry| entry.key == key) {
                entry.deadline = now + self.idle_seconds;
            }
        } else {
            self.entries.retain(|entry| entry.key != key);
        }
    }

    /// Drop entries whose deadline has passed (`now >= deadline`).
    pub fn sweep(&mut self, now: f64) {
        self.entries.retain(|entry| now < entry.deadline);
    }

    /// Close every entry owned by the matching key prefix.
    pub fn close_prefix(&mut self, prefix: &str) {
        self.entries.retain(|entry| !entry.key.starts_with(prefix));
    }

    /// Return the current entries.
    #[must_use]
    pub fn entries(&self) -> &[LeaseEntry] {
        &self.entries
    }

    /// Return the deadline for `key`, if present.
    #[must_use]
    pub fn deadline(&self, key: &str) -> Option<f64> {
        self.entries
            .iter()
            .find(|entry| entry.key == key)
            .map(|entry| entry.deadline)
    }
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The admission gate: one tool at a time with bounded waits and queues.
//!
//! The gate serialises execution by depth, drains maintenance only at depth
//! zero, bounds the job queue at 256 entries, caps pending requests at 32 per
//! connection and acquires its lock in 25 ms slices against an injected clock.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::time::Duration;

use crate::clock::Clock;

/// The longest single lock wait slice: 25 ms.
pub const LOCK_SLICE: Duration = Duration::from_millis(25);

/// The bounded job queue capacity.
pub const JOB_QUEUE_CAPACITY: usize = 256;

/// The pending-request cap for one connection.
pub const MAX_PENDING_PER_CONNECTION: usize = 32;

/// A deferred job run by the gate.
type Job = Box<dyn FnOnce() + Send + 'static>;

/// The lock wait settings: the injected clock and the total wait budget.
#[derive(Clone, Copy)]
pub struct LockWaitSpec<'a> {
    /// The injected monotonic clock.
    pub clock: &'a dyn Clock,
    /// The total wait budget.
    pub budget: Duration,
}

impl fmt::Debug for LockWaitSpec<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LockWaitSpec")
            .field("budget", &self.budget)
            .finish_non_exhaustive()
    }
}

impl<'a> LockWaitSpec<'a> {
    /// Build a wait spec over `clock` and `budget`.
    #[must_use]
    pub fn new(clock: &'a dyn Clock, budget: Duration) -> Self {
        Self { clock, budget }
    }
}

/// The observed outcome of a bounded lock wait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockWait {
    /// The wait slice requested before each failed attempt, each at most 25 ms.
    pub slices: Vec<Duration>,
    /// The elapsed wait read from the clock.
    pub waited: Duration,
}

/// A typed admission refusal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdmissionError {
    /// The bounded job queue already holds its capacity.
    QueueFull {
        /// The configured capacity.
        capacity: usize,
    },
    /// The connection already holds its pending-request limit.
    PendingLimit {
        /// The configured limit.
        limit: usize,
    },
    /// The lock was not acquired within the wait budget.
    LockTimeout {
        /// The elapsed wait read from the clock.
        waited: Duration,
    },
    /// The caller cancelled the lock wait.
    LockCancelled,
}

impl fmt::Display for AdmissionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::QueueFull { capacity } => {
                write!(formatter, "the job queue is full ({capacity} jobs)")
            }
            Self::PendingLimit { limit } => {
                write!(formatter, "the pending request limit of {limit} is reached")
            }
            Self::LockTimeout { .. } => {
                formatter.write_str("the admission lock was not acquired in time")
            }
            Self::LockCancelled => formatter.write_str("the admission lock wait was cancelled"),
        }
    }
}

impl std::error::Error for AdmissionError {}

/// The admission gate state.
pub struct Admission {
    depth: usize,
    jobs: VecDeque<Job>,
    maintenance: VecDeque<Job>,
    pending: BTreeMap<String, usize>,
}

impl Default for Admission {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Admission {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Admission")
            .field("depth", &self.depth)
            .field("queued_jobs", &self.jobs.len())
            .field("queued_maintenance", &self.maintenance.len())
            .field("pending_connections", &self.pending.len())
            .finish()
    }
}

impl Admission {
    /// Create an idle gate with empty queues and no pending requests.
    #[must_use]
    pub fn new() -> Self {
        Self {
            depth: 0,
            jobs: VecDeque::new(),
            maintenance: VecDeque::new(),
            pending: BTreeMap::new(),
        }
    }

    /// Return the current execution depth.
    #[must_use]
    pub fn depth(&self) -> usize {
        self.depth
    }

    /// Return the number of queued jobs.
    #[must_use]
    pub fn queued_jobs(&self) -> usize {
        self.jobs.len()
    }

    /// Return the number of queued maintenance jobs.
    #[must_use]
    pub fn queued_maintenance(&self) -> usize {
        self.maintenance.len()
    }

    /// Return the pending-request count for one connection.
    #[must_use]
    pub fn pending_for(&self, connection_id: &str) -> usize {
        self.pending.get(connection_id).copied().unwrap_or(0)
    }

    /// Enqueue one job, or refuse when the 256-entry queue is full.
    ///
    /// # Errors
    ///
    /// Return `AdmissionError::QueueFull` when the queue holds the capacity.
    pub fn enqueue_job(
        &mut self,
        job: impl FnOnce() + Send + 'static,
    ) -> Result<(), AdmissionError> {
        if self.jobs.len() >= JOB_QUEUE_CAPACITY {
            return Err(AdmissionError::QueueFull {
                capacity: JOB_QUEUE_CAPACITY,
            });
        }
        self.jobs.push_back(Box::new(job));
        Ok(())
    }

    /// Enqueue one maintenance job to drain at depth zero.
    pub fn enqueue_maintenance(&mut self, job: impl FnOnce() + Send + 'static) {
        self.maintenance.push_back(Box::new(job));
    }

    /// Reserve one pending-request slot for `connection_id`.
    ///
    /// # Errors
    ///
    /// Return `AdmissionError::PendingLimit` when the connection holds 32.
    pub fn reserve_pending(&mut self, connection_id: &str) -> Result<(), AdmissionError> {
        let count = self.pending_for(connection_id);
        if count >= MAX_PENDING_PER_CONNECTION {
            return Err(AdmissionError::PendingLimit {
                limit: MAX_PENDING_PER_CONNECTION,
            });
        }
        self.pending
            .insert(connection_id.to_owned(), count.saturating_add(1));
        Ok(())
    }

    /// Release one pending-request slot for `connection_id`.
    pub fn release_pending(&mut self, connection_id: &str) {
        let Some(count) = self.pending.get(connection_id).copied() else {
            return;
        };
        let remaining = count.saturating_sub(1);
        if remaining == 0 {
            self.pending.remove(connection_id);
        } else {
            self.pending.insert(connection_id.to_owned(), remaining);
        }
    }

    /// Enter the gate, draining maintenance first when the depth is zero.
    pub fn enter(&mut self) {
        if self.depth == 0 {
            self.drain_maintenance();
        }
        self.depth = self.depth.saturating_add(1);
    }

    /// Leave the gate, draining maintenance when the depth returns to zero.
    pub fn exit(&mut self) {
        self.depth = self.depth.saturating_sub(1);
        if self.depth == 0 {
            self.drain_maintenance();
        }
    }

    /// Steal and run maintenance batches until the queue is empty.
    fn drain_maintenance(&mut self) {
        loop {
            let batch: Vec<Job> = self.maintenance.drain(..).collect();
            if batch.is_empty() {
                break;
            }
            for job in batch {
                job();
            }
        }
    }
}

/// Try to acquire the gate lock in bounded slices against `spec.clock`.
///
/// Each failed attempt records a wait slice of at most 25 ms, capped by the
/// remaining budget. Stop when `attempt` returns `Some`, when `cancelled`
/// returns true, or when the budget is exhausted.
///
/// # Errors
///
/// Return `AdmissionError::LockCancelled` when `cancelled` returns true, and
/// `AdmissionError::LockTimeout` when the budget is exhausted.
pub fn wait_for_lock<T>(
    spec: &LockWaitSpec<'_>,
    mut attempt: impl FnMut() -> Option<T>,
    mut cancelled: impl FnMut() -> bool,
) -> Result<(T, LockWait), AdmissionError> {
    let start = spec.clock.now();
    let max_slices = max_slices(spec.budget);
    let mut slices = Vec::new();
    let mut waited = Duration::ZERO;
    loop {
        if cancelled() {
            return Err(AdmissionError::LockCancelled);
        }
        if let Some(value) = attempt() {
            return Ok((value, LockWait { slices, waited }));
        }
        if slices.len() >= max_slices {
            return Err(AdmissionError::LockTimeout { waited });
        }
        let now = spec.clock.now();
        waited = now.saturating_sub(start);
        if waited >= spec.budget {
            return Err(AdmissionError::LockTimeout { waited });
        }
        let remaining = spec.budget.saturating_sub(waited);
        slices.push(remaining.min(LOCK_SLICE));
    }
}

/// Return the maximum number of lock slices that `budget` allows.
fn max_slices(budget: Duration) -> usize {
    let count = budget.as_nanos().div_ceil(LOCK_SLICE.as_nanos());
    usize::try_from(count).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests;

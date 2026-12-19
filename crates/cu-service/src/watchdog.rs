// SPDX-License-Identifier: LicenseRef-Proprietary

//! The 15-second UDS listener watchdog and its rebind backoff.
//!
//! The accept thread arms the watchdog. Every 15 seconds the watchdog checks
//! the listen descriptor and the socket path device/inode identity. An
//! unhealthy listener reports `listen-fd-invalid` or `path-missing-or-replaced`
//! and backs off by `min(0.5 * 2^retry, 30.0)` seconds before the next rebind
//! attempt. The status vocabulary is `stopped`, `rebinding` and `listening`;
//! the admin handler adds `disabled` when no watchdog is wired.

use std::io;
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use cu_core::clock::Clock;

/// The watchdog tick interval: 15 seconds.
pub const WATCHDOG_INTERVAL: Duration = Duration::from_secs(15);

/// The first rebind backoff delay: 0.5 seconds.
pub const REBIND_BASE_DELAY: Duration = Duration::from_millis(500);

/// The rebind backoff cap: 30 seconds.
pub const REBIND_MAX_DELAY: Duration = Duration::from_secs(30);

/// The rebind reason for an invalid listen file descriptor.
pub const REBIND_REASON_LISTEN_FD_INVALID: &str = "listen-fd-invalid";

/// The rebind reason for a missing or replaced socket path.
pub const REBIND_REASON_PATH_MISSING_OR_REPLACED: &str = "path-missing-or-replaced";

/// The base backoff in milliseconds.
const REBIND_BASE_DELAY_MILLIS: u64 = 500;

/// The maximum backoff in milliseconds.
const REBIND_MAX_DELAY_MILLIS: u64 = 30_000;

/// The watchdog status vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchdogStatus {
    /// The watchdog is not armed.
    Stopped,
    /// The listener is unhealthy and a rebind is scheduled.
    Rebinding,
    /// The listener is armed and healthy.
    Listening,
}

impl WatchdogStatus {
    /// Return the wire status string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Rebinding => "rebinding",
            Self::Listening => "listening",
        }
    }
}

/// A typed rebind reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RebindReason {
    /// The listen file descriptor is invalid.
    ListenFdInvalid,
    /// The socket path is missing or its device/inode identity changed.
    PathMissingOrReplaced,
}

impl RebindReason {
    /// Return the wire reason string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ListenFdInvalid => REBIND_REASON_LISTEN_FD_INVALID,
            Self::PathMissingOrReplaced => REBIND_REASON_PATH_MISSING_OR_REPLACED,
        }
    }
}

/// The health of the listen socket at one tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListenerHealth {
    /// The descriptor is valid and the path identity matches.
    Healthy,
    /// The listen file descriptor check failed.
    ListenFdInvalid,
    /// The socket path is missing or replaced.
    PathMissingOrReplaced,
}

impl ListenerHealth {
    /// Return the rebind reason, or `None` when the listener is healthy.
    #[must_use]
    pub const fn rebind_reason(self) -> Option<RebindReason> {
        match self {
            Self::Healthy => None,
            Self::ListenFdInvalid => Some(RebindReason::ListenFdInvalid),
            Self::PathMissingOrReplaced => Some(RebindReason::PathMissingOrReplaced),
        }
    }
}

/// The device and inode identity of the socket path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SocketIdentity {
    /// The device number.
    pub dev: u64,
    /// The inode number.
    pub ino: u64,
}

/// The result of one watchdog tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickOutcome {
    /// The watchdog is stopped or the tick deadline has not passed.
    Idle,
    /// The listener is healthy; the next tick is 15 seconds later.
    Listening,
    /// The listener is unhealthy; rebind after `delay` with `reason`.
    Rebind {
        /// The rebind reason.
        reason: RebindReason,
        /// The backoff delay before the rebind attempt.
        delay: Duration,
    },
}

/// Return the capped exponential rebind backoff for `retry`.
///
/// The delay is `min(0.5 * 2^retry, 30.0)` seconds.
#[must_use]
pub fn rebind_delay(retry: u32) -> Duration {
    let factor = 1_u64.checked_shl(retry).unwrap_or(u64::MAX);
    let millis = REBIND_BASE_DELAY_MILLIS
        .saturating_mul(factor)
        .min(REBIND_MAX_DELAY_MILLIS);
    Duration::from_millis(millis)
}

/// Return the device and inode of `path`.
///
/// # Errors
///
/// Return the I/O error when `path` cannot be stat-ed.
pub fn socket_identity(path: &Path) -> io::Result<SocketIdentity> {
    let metadata = std::fs::metadata(path)?;
    Ok(SocketIdentity {
        dev: metadata.dev(),
        ino: metadata.ino(),
    })
}

/// Return the listener health from a descriptor check and the path identity.
///
/// The descriptor check runs first, then the path device/inode comparison.
#[must_use]
pub fn probe_with(
    fd_valid: impl FnOnce() -> bool,
    path: &Path,
    expected: SocketIdentity,
) -> ListenerHealth {
    if !fd_valid() {
        return ListenerHealth::ListenFdInvalid;
    }
    match socket_identity(path) {
        Ok(identity) if identity == expected => ListenerHealth::Healthy,
        Ok(_) | Err(_) => ListenerHealth::PathMissingOrReplaced,
    }
}

/// Return the listener health for a bound listener and its socket path.
///
/// The descriptor check calls [`UnixListener::local_addr`] as the safe
/// validity probe; the crate forbids `unsafe` calls to `fcntl(F_GETFD)`. The
/// path check compares the current device and inode with `expected`.
#[must_use]
pub fn probe_listener(
    listener: &UnixListener,
    path: &Path,
    expected: SocketIdentity,
) -> ListenerHealth {
    probe_with(|| listener.local_addr().is_ok(), path, expected)
}

/// The watchdog state machine driven by an injected monotonic clock.
pub struct Watchdog<'a> {
    clock: &'a dyn Clock,
    started: bool,
    status: WatchdogStatus,
    retry: u32,
    next_deadline: Duration,
    last_reason: Option<RebindReason>,
}

impl<'a> Watchdog<'a> {
    /// Create a stopped watchdog on `clock`.
    #[must_use]
    pub fn new(clock: &'a dyn Clock) -> Self {
        Self {
            clock,
            started: false,
            status: WatchdogStatus::Stopped,
            retry: 0,
            next_deadline: Duration::ZERO,
            last_reason: None,
        }
    }

    /// Arm the watchdog with a deadline 15 seconds after `clock.now()`.
    #[must_use]
    pub fn arm(&mut self) -> WatchdogStatus {
        self.started = true;
        self.status = WatchdogStatus::Listening;
        self.retry = 0;
        self.last_reason = None;
        self.next_deadline = self.clock.now().saturating_add(WATCHDOG_INTERVAL);
        self.status
    }

    /// Stop the watchdog and reset its deadline.
    #[must_use]
    pub fn stop(&mut self) -> WatchdogStatus {
        self.started = false;
        self.status = WatchdogStatus::Stopped;
        self.last_reason = None;
        self.next_deadline = Duration::ZERO;
        self.status
    }

    /// Return the current watchdog status.
    #[must_use]
    pub fn status(&self) -> WatchdogStatus {
        if self.started {
            self.status
        } else {
            WatchdogStatus::Stopped
        }
    }

    /// Return the current rebind retry count.
    #[must_use]
    pub fn retry(&self) -> u32 {
        self.retry
    }

    /// Return the last rebind reason, when a rebind is pending or ran.
    #[must_use]
    pub fn last_reason(&self) -> Option<RebindReason> {
        self.last_reason
    }

    /// Return the next tick deadline on the injected clock.
    #[must_use]
    pub fn next_deadline(&self) -> Duration {
        self.next_deadline
    }

    /// Run one watchdog tick with the injected health probe `observe`.
    ///
    /// A stopped watchdog or a tick before the deadline returns
    /// [`TickOutcome::Idle`] without calling `observe` or reading the clock
    /// when stopped.
    #[must_use]
    pub fn tick<F>(&mut self, observe: F) -> TickOutcome
    where
        F: FnOnce() -> ListenerHealth,
    {
        if !self.started {
            return TickOutcome::Idle;
        }
        let now = self.clock.now();
        if now < self.next_deadline {
            return TickOutcome::Idle;
        }
        match observe().rebind_reason() {
            None => {
                self.status = WatchdogStatus::Listening;
                self.retry = 0;
                self.last_reason = None;
                self.next_deadline = now.saturating_add(WATCHDOG_INTERVAL);
                TickOutcome::Listening
            }
            Some(reason) => {
                let delay = rebind_delay(self.retry);
                self.retry = self.retry.saturating_add(1);
                self.status = WatchdogStatus::Rebinding;
                self.last_reason = Some(reason);
                self.next_deadline = now.saturating_add(delay);
                TickOutcome::Rebind { reason, delay }
            }
        }
    }
}

/// A shared, thread-safe view of the live watchdog status.
#[derive(Debug, Clone)]
pub struct SharedWatchdogStatus {
    status: Arc<Mutex<WatchdogStatus>>,
}

impl SharedWatchdogStatus {
    /// Create a shared status with an initial value.
    #[must_use]
    pub fn new(status: WatchdogStatus) -> Self {
        Self {
            status: Arc::new(Mutex::new(status)),
        }
    }

    /// Return the current status.
    #[must_use]
    pub fn get(&self) -> WatchdogStatus {
        *lock_status(&self.status)
    }

    /// Set the current status.
    pub fn set(&self, status: WatchdogStatus) {
        *lock_status(&self.status) = status;
    }
}

/// Lock the status mutex, recovering from a poisoned lock.
fn lock_status(mutex: &Mutex<WatchdogStatus>) -> MutexGuard<'_, WatchdogStatus> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests;

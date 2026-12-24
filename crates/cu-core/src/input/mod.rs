// SPDX-License-Identifier: LicenseRef-Proprietary

//! Platform-independent input preflight, pending editor writes and the
//! cancellation poll (RE4 RT36).
//!
//! The input loop polls cancellation and the deadline before every delivered
//! event; cancellation wins over the deadline, and once cancelled no further
//! event is posted (`docs/DESIGN.md` §5.3). The completion latch remains RE5's.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::clock::Clock;
use crate::platform::{EventBoundary, InputEvent, PlatformError, post_event_to_pid};

pub mod burst;
pub mod click;
pub mod context_menu;
pub mod debug_tap;
pub mod drag;
pub mod drag_paths;
pub mod paste;
pub mod pending_writes;
pub mod preflight;
pub mod press_key;
pub mod scroll;
pub mod secondary_action;
pub mod select_text;
pub mod set_value;
pub mod type_text;
pub mod verify;

/// A shared cancellation flag polled by input loops.
#[derive(Debug, Clone, Default)]
pub struct Cancellation {
    cancelled: Arc<AtomicBool>,
}

impl Cancellation {
    /// Create a clear cancellation flag.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Mark the request as cancelled.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Return true once the request is cancelled.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// Report why an input loop stopped before its events completed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    /// The request cancellation flag is set.
    Cancelled,
    /// The request deadline has passed.
    Deadline,
}

/// Hold the shared stop poll inputs for one input loop.
#[derive(Clone, Copy)]
pub struct LoopContext<'a> {
    /// The request cancellation flag.
    pub cancel: &'a Cancellation,
    /// The injected monotonic clock.
    pub clock: &'a dyn Clock,
    /// The request deadline, when one is set.
    pub deadline: Option<Duration>,
    /// The target process id.
    pub pid: i32,
}

/// Poll cancellation and the deadline before the next input step.
///
/// Cancellation is checked first, so it wins over the deadline.
#[must_use]
pub fn poll_stop(
    cancel: &Cancellation,
    clock: &dyn Clock,
    deadline: Option<Duration>,
) -> Option<StopReason> {
    if cancel.is_cancelled() {
        Some(StopReason::Cancelled)
    } else if deadline.is_some_and(|deadline| clock.now() >= deadline) {
        Some(StopReason::Deadline)
    } else {
        None
    }
}

/// Deliver each event in order, polling the stop condition before every post.
///
/// Return the number of events delivered and the stop reason when the loop
/// stopped early. A cancellation that arrives mid-loop stops at the next poll
/// and posts nothing further.
///
/// # Errors
///
/// Return the first [`PlatformError`] reported at the event boundary.
pub fn post_events_until_stopped(
    boundary: &(impl EventBoundary + ?Sized),
    context: &LoopContext<'_>,
    events: &[InputEvent],
) -> Result<(usize, Option<StopReason>), PlatformError> {
    let mut posted = 0;
    for event in events {
        if let Some(reason) = poll_stop(context.cancel, context.clock, context.deadline) {
            return Ok((posted, Some(reason)));
        }
        post_event_to_pid(boundary, context.pid, event)?;
        posted += 1;
    }
    Ok((posted, None))
}

#[cfg(test)]
mod tests;

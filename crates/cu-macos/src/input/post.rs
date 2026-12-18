// SPDX-License-Identifier: LicenseRef-Proprietary

//! Pid-scoped CoreGraphics event construction and delivery (RE4 RT35).
//!
//! Events are described, constructed, field-set and posted with
//! `CGEventPostToPid(pid, event)` (pid first). No global post exists.

use std::fmt;

use cu_core::platform::{EventBoundary, InputEvent, PlatformError};

/// The flags set on every constructed keyboard event.
const KEY_FLAGS_NONE: u64 = 0;

/// The click state for a single click event.
const CLICK_STATE_SINGLE: i64 = 1;

/// A CoreGraphics event description produced from a core input event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum EventSpec {
    /// A keyboard event.
    Key {
        /// The virtual key code.
        code: u16,
        /// Whether the key is pressed down.
        key_down: bool,
        /// The event flags.
        flags: u64,
    },
    /// A left mouse-down event.
    Click {
        /// Horizontal screen coordinate.
        x: f64,
        /// Vertical screen coordinate.
        y: f64,
        /// The click state field.
        click_state: i64,
    },
}

/// The typed failure from constructing or posting an input event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostError {
    /// CoreGraphics returned no event handle.
    EventCreationFailed,
}

impl fmt::Display for PostError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EventCreationFailed => formatter.write_str("event creation failed"),
        }
    }
}

impl std::error::Error for PostError {}

impl From<PostError> for PlatformError {
    fn from(_error: PostError) -> Self {
        PlatformError::Unavailable
    }
}

/// Map one core input event to its CoreGraphics event description.
#[must_use]
pub(crate) fn event_spec(event: &InputEvent) -> EventSpec {
    match event {
        InputEvent::Key { code } => EventSpec::Key {
            code: *code,
            key_down: true,
            flags: KEY_FLAGS_NONE,
        },
        InputEvent::Click { x, y, .. } => EventSpec::Click {
            x: f64::from(*x),
            y: f64::from(*y),
            click_state: CLICK_STATE_SINGLE,
        },
    }
}

/// Deliver one event to `pid` through an injected post callback.
///
/// # Errors
///
/// Return [`PlatformError::Denied`] for a non-positive pid and map a post
/// failure to [`PlatformError::Unavailable`].
pub(crate) fn deliver_with(
    pid: i32,
    event: &InputEvent,
    post: impl FnOnce(i32, &EventSpec) -> Result<(), PostError>,
) -> Result<(), PlatformError> {
    if pid <= 0 {
        return Err(PlatformError::Denied);
    }
    let spec = event_spec(event);
    post(pid, &spec).map_err(PlatformError::from)
}

/// The production pid-scoped input boundary backed by CoreGraphics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MacInput;

impl MacInput {
    /// Create the CoreGraphics input boundary.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl EventBoundary for MacInput {
    fn post_to_pid(&self, pid: i32, event: &InputEvent) -> Result<(), PlatformError> {
        deliver_with(pid, event, crate::ffi::deliver_spec)
    }

    fn post_global(&self, _event: &InputEvent) -> Result<(), PlatformError> {
        Err(PlatformError::Denied)
    }
}

#[cfg(test)]
mod tests;

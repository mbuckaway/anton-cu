// SPDX-License-Identifier: LicenseRef-Proprietary

//! Pid-scoped CoreGraphics event construction and delivery (RE4 RT35).
//!
//! Events are described, constructed, field-set and posted with
//! `CGEventPostToPid(pid, event)` (pid first). No global post exists. Every
//! input event posts its paired down and up events in order, and the explicit
//! SkyLight channel never falls back to the public path.

use std::fmt;
use std::time::Duration;

use cu_core::platform::{EventBoundary, InputEvent, PlatformError};
use cu_core::tools::click::Button;

use crate::input::signed_keyboard::{
    SIGNED_KEYBOARD_ENV, SignedKeyboardRequest, SignedKeyboardRoles, try_signed_post,
};

/// The flags set on every constructed keyboard event.
pub(crate) const KEY_FLAGS_NONE: u64 = 0;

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
    /// A mouse event for one button.
    Click {
        /// Horizontal screen coordinate.
        x: f64,
        /// Vertical screen coordinate.
        y: f64,
        /// The mouse button.
        button: Button,
        /// The click state field.
        click_state: i64,
        /// Whether the button is pressed down.
        mouse_down: bool,
    },
    /// A left-button dragged mouse move.
    Drag {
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

/// Map one core input event to its ordered CoreGraphics event descriptions.
///
/// A key maps to key-down then key-up; a click maps to one mouse-down then
/// mouse-up pair per click state from 1 through the requested count.
#[must_use]
pub(crate) fn event_specs(event: &InputEvent) -> Vec<EventSpec> {
    match event {
        InputEvent::Key { code } => vec![
            EventSpec::Key {
                code: *code,
                key_down: true,
                flags: KEY_FLAGS_NONE,
            },
            EventSpec::Key {
                code: *code,
                key_down: false,
                flags: KEY_FLAGS_NONE,
            },
        ],
        InputEvent::Click {
            x,
            y,
            count,
            button,
            ..
        } => {
            let mut specs = Vec::new();
            for step in cu_core::input::click::click_steps(*count, 0, None) {
                if step.mouse_down {
                    specs.extend(crate::input::click_deliver::click_specs(
                        f64::from(*x),
                        f64::from(*y),
                        *button,
                        step.click_state,
                    ));
                }
            }
            specs
        }
    }
}

/// Deliver one event's ordered specs to `pid` through an injected post callback.
///
/// The click pre-down hover delay applies before the first down step and the
/// hold delay applies before the down step of every later click through
/// `sleep`.
///
/// # Errors
///
/// Return [`PlatformError::Denied`] for a non-positive pid and map a post
/// failure to [`PlatformError::Unavailable`].
pub(crate) fn deliver_events_with(
    pid: i32,
    event: &InputEvent,
    mut post: impl FnMut(i32, &EventSpec) -> Result<(), PostError>,
    mut sleep: impl FnMut(Duration),
) -> Result<(), PlatformError> {
    if pid <= 0 {
        return Err(PlatformError::Denied);
    }
    match event {
        InputEvent::Click {
            count,
            hold_ms,
            hover_ms,
            ..
        } => {
            let specs = event_specs(event);
            let steps = cu_core::input::click::click_steps(*count, *hold_ms, *hover_ms);
            for (step, spec) in steps.iter().zip(&specs) {
                if let Some(delay) = step.delay_before {
                    sleep(delay);
                }
                post(pid, spec).map_err(PlatformError::from)?;
            }
        }
        InputEvent::Key { .. } => {
            for spec in &event_specs(event) {
                post(pid, spec).map_err(PlatformError::from)?;
            }
        }
    }
    Ok(())
}

/// Deliver one event through the explicit SkyLight channel.
///
/// The unresolved signed-keyboard symbol bundle refuses typed instead of
/// falling back to the public path.
///
/// # Errors
///
/// Return [`PlatformError::Denied`] for a non-positive pid, or
/// [`PlatformError::Unavailable`] when the SkyLight channel is unavailable.
pub(crate) fn deliver_skylight_with(
    pid: i32,
    event: &InputEvent,
    environment: Option<&str>,
) -> Result<(), PlatformError> {
    type Signer = fn(&EventSpec, i32) -> Option<u8>;
    type Setter = fn(&mut EventSpec, u8);
    type Poster = fn(i32, &EventSpec);
    type EmptyRoles = SignedKeyboardRoles<Signer, Setter, Poster>;

    if pid <= 0 {
        return Err(PlatformError::Denied);
    }
    let mut spec = event_specs(event)
        .first()
        .copied()
        .ok_or(PlatformError::Unavailable)?;
    let request = SignedKeyboardRequest { environment, pid };
    let roles: EmptyRoles = SignedKeyboardRoles {
        signer: None,
        setter: None,
        poster: None,
    };
    try_signed_post(request, roles, &mut spec).map_err(|_| PlatformError::Unavailable)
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
        deliver_events_with(pid, event, crate::ffi::deliver_spec, std::thread::sleep)
    }

    fn post_to_pid_skylight(&self, pid: i32, event: &InputEvent) -> Result<(), PlatformError> {
        let environment = cu_core::config::env_value(SIGNED_KEYBOARD_ENV);
        deliver_skylight_with(pid, event, environment.as_deref())
    }

    fn post_global(&self, _event: &InputEvent) -> Result<(), PlatformError> {
        Err(PlatformError::Denied)
    }
}

#[cfg(test)]
mod tests;

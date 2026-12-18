// SPDX-License-Identifier: LicenseRef-Proprietary

//! Pid-scoped click event pair construction (RE4 RT37).
//!
//! The delivery timing policy (`count`, button aliasing, `hold_ms`, `hover_ms`
//! and coordinate scaling) is pinned by the runtime trace fixture
//! `input/click-delivery.json` (U-29, Gap 40) and the core `click_steps` plan.
//! This helper builds the paired mouse-down and mouse-up specifications for one
//! pid-scoped click state and never posts globally.

use cu_core::tools::click::Button;

use crate::input::post::EventSpec;

/// The click state for a single click event.
pub const CLICK_STATE_SINGLE: i64 = 1;

/// Build the ordered mouse-down then mouse-up specifications for one click.
#[must_use]
pub(crate) fn click_specs(x: f64, y: f64, button: Button, click_state: i64) -> [EventSpec; 2] {
    [
        EventSpec::Click {
            x,
            y,
            button,
            click_state,
            mouse_down: true,
        },
        EventSpec::Click {
            x,
            y,
            button,
            click_state,
            mouse_down: false,
        },
    ]
}

#[cfg(test)]
mod tests;

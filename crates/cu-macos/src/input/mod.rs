// SPDX-License-Identifier: LicenseRef-Proprietary

//! Pid-scoped macOS input delivery (RE4 RT35).

pub mod click_deliver;
#[cfg(feature = "debug-tap")]
pub mod debug_tap;
pub mod drag_deliver;
pub mod drag_paths_deliver;
pub mod key_batch;
pub mod paste_deliver;
pub mod post;
pub mod scroll;
pub mod secondary_action;
pub mod select_text;
pub mod set_value;
pub mod signed_keyboard;
pub mod type_text;

pub use post::{MacInput, PostError};

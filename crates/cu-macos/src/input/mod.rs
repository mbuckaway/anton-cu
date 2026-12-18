// SPDX-License-Identifier: LicenseRef-Proprietary

//! Pid-scoped macOS input delivery (RE4 RT35).

pub mod click_deliver;
pub mod post;
pub mod signed_keyboard;

pub use post::{MacInput, PostError};

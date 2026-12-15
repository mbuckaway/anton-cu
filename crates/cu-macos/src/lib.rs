// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS platform implementations.
//!
//! Every AppKit call goes through the safe `objc2` wrappers, so the crate
//! needs no `unsafe` block of its own.

#![forbid(unsafe_code)]
#![deny(clippy::disallowed_types)]

pub mod apps;
pub mod ax;

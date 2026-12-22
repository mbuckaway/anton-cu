// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS platform implementations.
//!
//! Every AppKit call goes through the safe `objc2` wrappers and every
//! platform C call is confined to the single `ffi` module (RS-7).

#![deny(unsafe_code)]
#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::disallowed_types)]
#![deny(clippy::undocumented_unsafe_blocks)]
#![deny(clippy::multiple_unsafe_ops_per_block)]

pub mod agentconfig;
pub mod apps;
pub mod ax;
pub mod capture;
pub mod codesign;
pub mod ctxmenu;
pub(crate) mod ffi;
pub mod input;
pub mod launchd;
pub mod lease;
pub mod lock;
pub mod permissions;
pub mod record;
pub mod safari_automation;
pub mod signals;
pub mod skylight;
pub mod webdriver;

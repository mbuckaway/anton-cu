// SPDX-License-Identifier: LicenseRef-Proprietary

//! Library target for `cu-service` exposing the admin preview store.
//!
//! The crate also exposes the watchdog state machine used by the server.

#![forbid(unsafe_code)]
#![deny(clippy::disallowed_types)]

pub mod admin;
pub mod bootstrap;
pub mod lifecycle;
pub mod mcp;
pub mod recording;
pub mod update;
pub mod watchdog;

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The platform-independent recording core (RE8; `DESIGN.md` §3.2).
//!
//! This module holds the consent gate and the per-session lock and record.
//! Later RE8 tasks add the capture, normaliser, filter, redactor and store
//! modules beside them.

pub mod consent;
pub mod session;

pub use consent::ConsentDecision;
pub use session::{SessionLock, SessionMeta};

/// The recordings directory name under the state root (D-10).
pub const RECORDINGS_DIR: &str = "recordings";

#[cfg(test)]
mod tests;

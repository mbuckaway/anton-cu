// SPDX-License-Identifier: LicenseRef-Proprietary

//! The platform-independent recording core (RE8; `DESIGN.md` §3.2).
//!
//! This module holds the consent gate, the per-session lock and record, and
//! the capture-source contracts (event-tap recorder, accessibility observer,
//! tree differ, window watcher, selection reader and target resolver). Later
//! RE8 tasks add the normaliser, filter, redactor and store modules beside
//! them.

pub mod ax;
pub mod consent;
pub mod event;
pub mod filter;
pub mod normalise;
pub mod session;
pub mod source;
pub mod tap;

pub use consent::ConsentDecision;
pub use session::{SessionLock, SessionMeta};

/// The recordings directory name under the state root (D-10).
pub const RECORDINGS_DIR: &str = "recordings";

#[cfg(test)]
mod tests;

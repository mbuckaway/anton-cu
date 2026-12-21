// SPDX-License-Identifier: LicenseRef-Proprietary

//! The platform-independent recording core (RE8; `DESIGN.md` §3.2).
//!
//! This module holds the consent gate, the per-session lock and record,
//! the capture-source contracts (event-tap recorder, accessibility observer,
//! tree differ, window watcher, selection reader and target resolver), the
//! normaliser, the filter, the redactor and the secure-input probe contract.
//! Later RE8 tasks add the store module beside them.

pub mod ax;
pub mod consent;
pub mod event;
pub mod filter;
pub mod normalise;
pub mod redact;
pub mod secure_input;
pub mod session;
pub mod source;
pub mod tap;

pub use consent::ConsentDecision;
pub use redact::Redactor;
pub use secure_input::SecureInputProbe;
pub use session::{SessionLock, SessionMeta};

/// The recordings directory name under the state root (D-10).
pub const RECORDINGS_DIR: &str = "recordings";

#[cfg(test)]
mod tests;

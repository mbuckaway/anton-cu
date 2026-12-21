// SPDX-License-Identifier: LicenseRef-Proprietary

//! The platform-independent recording core (RE8; `DESIGN.md` §3.2).
//!
//! This module holds the consent gate, the per-session lock and record,
//! the capture-source contracts (event-tap recorder, accessibility observer,
//! tree differ, window watcher, selection reader and target resolver), the
//! normaliser, the filter, the redactor, the secure-input probe contract and
//! the per-session recording storage.

pub mod attribution;
pub mod ax;
pub mod consent;
pub mod event;
pub mod filter;
pub mod journal;
pub mod limit;
pub mod normalise;
pub mod redact;
pub mod secure_input;
pub mod session;
pub mod source;
pub mod store;
pub mod tap;

pub use attribution::RecordedActionClient;
pub use consent::ConsentDecision;
pub use journal::ActionJournal;
pub use redact::Redactor;
pub use secure_input::SecureInputProbe;
pub use session::{SessionLock, SessionMeta};

/// The recordings directory name under the state root (D-10).
pub const RECORDINGS_DIR: &str = "recordings";

#[cfg(test)]
mod tests;

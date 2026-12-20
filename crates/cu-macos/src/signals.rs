// SPDX-License-Identifier: LicenseRef-Proprietary

//! The shutdown signal flag set by SIGTERM and SIGINT (RT70).
//!
//! The signal handler only stores `true` into the process-wide `AtomicBool`,
//! so the handler stays async-signal-safe. The accept loop polls the flag
//! every 10 ms.

use std::sync::atomic::{AtomicBool, Ordering};

/// The process-wide shutdown request set by the signal handler.
pub(crate) static SHUTDOWN_REQUESTED: AtomicBool = AtomicBool::new(false);

/// Install the SIGTERM and SIGINT handlers and return the shutdown flag.
///
/// The handler stores `true` into the returned flag and does nothing else.
#[must_use]
pub fn install_shutdown_handlers() -> &'static AtomicBool {
    crate::ffi::install_shutdown_signal_handlers();
    &SHUTDOWN_REQUESTED
}

/// Return whether a shutdown signal has been received.
#[must_use]
pub fn shutdown_requested() -> bool {
    SHUTDOWN_REQUESTED.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests;

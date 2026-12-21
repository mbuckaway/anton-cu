// SPDX-License-Identifier: LicenseRef-Proprietary

//! The shutdown signal flag set by SIGTERM and SIGINT (RT70).
//!
//! The signal handler only stores `true` into the process-wide `AtomicBool`,
//! so the handler stays async-signal-safe. The accept loop polls the flag
//! every 10 ms.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::ffi::{SavedSignalDispositions, install_shutdown_signal_handlers};

/// The process-wide shutdown request set by the signal handler.
pub(crate) static SHUTDOWN_REQUESTED: AtomicBool = AtomicBool::new(false);

/// A typed shutdown-signal installation failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignalError {
    /// The OS errno returned by `sigaction`.
    code: i32,
}

impl SignalError {
    /// Build the error for one `sigaction` errno.
    #[must_use]
    pub const fn new(code: i32) -> Self {
        Self { code }
    }

    /// Return the OS errno returned by `sigaction`.
    #[must_use]
    pub const fn code(self) -> i32 {
        self.code
    }
}

impl fmt::Display for SignalError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the shutdown signal handler failed with errno {}",
            self.code
        )
    }
}

impl std::error::Error for SignalError {}

/// The installed shutdown handlers; dropping the guard restores the previous
/// SIGTERM and SIGINT dispositions.
pub struct ShutdownSignal {
    _dispositions: SavedSignalDispositions,
}

impl fmt::Debug for ShutdownSignal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ShutdownSignal")
            .finish_non_exhaustive()
    }
}

impl ShutdownSignal {
    /// Return the process-wide shutdown flag.
    #[must_use]
    pub fn flag(&self) -> &'static AtomicBool {
        &SHUTDOWN_REQUESTED
    }
}

/// Install the SIGTERM and SIGINT handlers and return the guard.
///
/// The handler stores `true` into the process-wide shutdown flag and does
/// nothing else. Installing resets the flag to `false`.
///
/// # Errors
///
/// Return [`SignalError`] when the OS rejects a `sigaction` call.
pub fn install_shutdown_handlers() -> Result<ShutdownSignal, SignalError> {
    SHUTDOWN_REQUESTED.store(false, Ordering::SeqCst);
    let dispositions = install_shutdown_signal_handlers().map_err(SignalError::new)?;
    Ok(ShutdownSignal {
        _dispositions: dispositions,
    })
}

/// Return whether a shutdown signal has been received.
#[must_use]
pub fn shutdown_requested() -> bool {
    SHUTDOWN_REQUESTED.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests;

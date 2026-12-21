// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the shutdown signal flag and handler guard (RT70).

use std::sync::MutexGuard;
use std::sync::atomic::Ordering;

use super::{SignalError, install_shutdown_handlers, shutdown_requested};

/// Serialise the signal tests because they share process-wide dispositions.
fn signal_test_lock() -> MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    match LOCK.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

#[test]
fn test_signals_handler_sets_the_shutdown_requested_flag() -> Result<(), SignalError> {
    // Arrange
    let _lock = signal_test_lock();
    let signal = install_shutdown_handlers()?;
    let before = shutdown_requested();

    // Act
    crate::ffi::handle_shutdown_signal(libc::SIGTERM);
    let after = shutdown_requested();

    // Assert
    assert!(!before, "the shutdown flag starts false");
    assert!(after, "the handler sets the shutdown flag");
    assert!(
        signal.flag().load(Ordering::SeqCst),
        "the returned flag is the process shutdown flag"
    );
    Ok(())
}

#[test]
fn test_signals_install_twice_resets_the_shutdown_flag() -> Result<(), SignalError> {
    // Arrange
    let _lock = signal_test_lock();
    crate::ffi::handle_shutdown_signal(libc::SIGTERM);
    let before = shutdown_requested();

    // Act
    let _signal = install_shutdown_handlers()?;
    let after = shutdown_requested();

    // Assert
    assert!(before, "the shutdown flag was set before reinstalling");
    assert!(!after, "installing resets the shutdown flag");
    Ok(())
}

#[test]
fn test_signals_drop_restores_the_previous_handlers() -> Result<(), SignalError> {
    // Arrange
    let _lock = signal_test_lock();
    crate::ffi::set_test_signal_disposition(libc::SIGTERM, libc::SIG_IGN);
    let previous = crate::ffi::test_signal_disposition(libc::SIGTERM);

    // Act
    let signal = install_shutdown_handlers()?;
    let installed = crate::ffi::test_signal_disposition(libc::SIGTERM);
    drop(signal);
    let restored = crate::ffi::test_signal_disposition(libc::SIGTERM);
    crate::ffi::set_test_signal_disposition(libc::SIGTERM, libc::SIG_DFL);

    // Assert
    assert_eq!(previous, libc::SIG_IGN);
    assert_ne!(installed, libc::SIG_IGN);
    assert_eq!(restored, libc::SIG_IGN);
    Ok(())
}

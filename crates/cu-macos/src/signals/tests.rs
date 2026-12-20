// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the shutdown signal flag (RT70).

use std::sync::atomic::Ordering;

use super::{install_shutdown_handlers, shutdown_requested};

#[test]
fn test_signals_handler_sets_the_shutdown_requested_flag() {
    // Arrange
    let flag = install_shutdown_handlers();
    let before = shutdown_requested();

    // Act
    crate::ffi::handle_shutdown_signal(libc::SIGTERM);
    let after = shutdown_requested();

    // Assert
    assert!(!before, "the shutdown flag starts false");
    assert!(after, "the handler sets the shutdown flag");
    assert!(
        flag.load(Ordering::SeqCst),
        "the returned flag is the process shutdown flag"
    );
}

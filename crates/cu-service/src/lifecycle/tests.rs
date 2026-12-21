// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the lifecycle hook seam and composition (RT70, RT82).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::clock::MockClock;

use super::{LifecycleHook, LifecycleHooks, NoRecordingHook};
use crate::recording::{RecordingCoordinator, RecordingHook, RecordingState};

mod hook_double {
    mockall::mock! {
        pub Hook {}
        impl crate::lifecycle::LifecycleHook for Hook {
            fn on_startup(&mut self);
            fn on_shutdown(&mut self);
        }
    }
}

use hook_double::MockHook;

fn log_lock<'a>(log: &'a Mutex<Vec<&'static str>>) -> std::sync::MutexGuard<'a, Vec<&'static str>> {
    log.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[test]
fn test_lifecycle_no_recording_hook_is_a_noop() {
    // Arrange
    let mut hook = NoRecordingHook;

    // Act
    hook.on_startup();
    hook.on_shutdown();

    // Assert
    assert_eq!(hook, NoRecordingHook);
}

#[test]
fn test_lifecycle_hooks_run_startup_in_order_and_shutdown_in_reverse() {
    // Arrange
    let log = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let first_startup = Arc::clone(&log);
    let first_shutdown = Arc::clone(&log);
    let second_startup = Arc::clone(&log);
    let second_shutdown = Arc::clone(&log);
    let mut first = MockHook::new();
    first.expect_on_startup().times(1).returning(move || {
        log_lock(&first_startup).push("first-startup");
    });
    first.expect_on_shutdown().times(1).returning(move || {
        log_lock(&first_shutdown).push("first-shutdown");
    });
    let mut second = MockHook::new();
    second.expect_on_startup().times(1).returning(move || {
        log_lock(&second_startup).push("second-startup");
    });
    second.expect_on_shutdown().times(1).returning(move || {
        log_lock(&second_shutdown).push("second-shutdown");
    });
    let mut hooks = LifecycleHooks::new()
        .with(Box::new(first))
        .with(Box::new(second));

    // Act
    hooks.on_startup();
    hooks.on_shutdown();

    // Assert
    assert_eq!(
        *log_lock(&log),
        vec![
            "first-startup",
            "second-startup",
            "second-shutdown",
            "first-shutdown",
        ]
    );
}

#[test]
fn test_lifecycle_hooks_without_recording_hook_report_no_coordinator() {
    // Arrange
    let hooks = LifecycleHooks::new().with(Box::new(NoRecordingHook));

    // Act
    let state = hooks
        .recording_coordinator()
        .map(|shared| shared.status().state);

    // Assert
    assert_eq!(state, None);
}

#[test]
fn test_lifecycle_hooks_delegate_recording_coordinator() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let mut clock = MockClock::new();
    clock.expect_now().times(0).returning(|| Duration::ZERO);
    let coordinator = RecordingCoordinator::new(temp.path().join("recordings"), Arc::new(clock));
    let hooks = LifecycleHooks::new()
        .with(Box::new(NoRecordingHook))
        .with(Box::new(RecordingHook::new(coordinator)));

    // Act
    let state = hooks
        .recording_coordinator()
        .map(|shared| shared.status().state);

    // Assert
    assert_eq!(state, Some(RecordingState::Idle));
    Ok(())
}

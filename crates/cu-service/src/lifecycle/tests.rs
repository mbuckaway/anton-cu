// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the lifecycle hook seam and composition (RT70, RT82, RE12 RT154).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::clock::MockClock;
use cu_macos::input::paste_deliver::{
    ClipboardState, PendingClipboardRestoration, ShutdownSummary, restore_pending_clipboard_with,
};

use super::{ClipboardRestoreHook, LifecycleHook, LifecycleHooks, NoRecordingHook};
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

fn snapshot<T: Clone>(mutex: &Mutex<Vec<T>>) -> Vec<T> {
    mutex.lock().map(|guard| guard.clone()).unwrap_or_default()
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

#[test]
fn test_lifecycle_clipboard_restore_hook_restores_unchanged_entry() {
    // Arrange
    let registry = Arc::new(Mutex::new(PendingClipboardRestoration::new()));
    let saved = ClipboardState {
        text: Some("before".to_owned()),
        generation: 3,
    };
    registry
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .register(saved.clone(), Some(5));
    let restored = Arc::new(Mutex::new(Vec::<ClipboardState>::new()));
    let restored_hook = Arc::clone(&restored);
    let registry_hook = Arc::clone(&registry);
    let mut hook = ClipboardRestoreHook::with_restore(move || {
        let mut guard = registry_hook
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        restore_pending_clipboard_with(
            &mut guard,
            || Some(5),
            |state| {
                restored_hook
                    .lock()
                    .map(|mut list| list.push(state.clone()))
                    .unwrap_or(());
            },
        )
    });

    // Act
    hook.on_shutdown();

    // Assert
    assert_eq!(snapshot(&restored), vec![saved]);
}

#[test]
fn test_lifecycle_clipboard_restore_hook_skips_changed_board() {
    // Arrange
    let registry = Arc::new(Mutex::new(PendingClipboardRestoration::new()));
    let saved = ClipboardState {
        text: Some("before".to_owned()),
        generation: 3,
    };
    registry
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .register(saved, Some(5));
    let restored = Arc::new(Mutex::new(Vec::<ClipboardState>::new()));
    let restored_hook = Arc::clone(&restored);
    let summaries = Arc::new(Mutex::new(Vec::<ShutdownSummary>::new()));
    let summaries_hook = Arc::clone(&summaries);
    let registry_hook = Arc::clone(&registry);
    let mut hook = ClipboardRestoreHook::with_restore(move || {
        let mut guard = registry_hook
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let summary = restore_pending_clipboard_with(
            &mut guard,
            || Some(6),
            |state| {
                restored_hook
                    .lock()
                    .map(|mut list| list.push(state.clone()))
                    .unwrap_or(());
            },
        );
        summaries_hook
            .lock()
            .map(|mut list| list.push(summary))
            .unwrap_or(());
        summary
    });

    // Act
    hook.on_shutdown();

    // Assert
    assert_eq!(snapshot(&restored), Vec::<ClipboardState>::new());
    assert_eq!(
        snapshot(&summaries),
        vec![ShutdownSummary {
            restored: 0,
            skipped_changed: 1,
        }]
    );
}

#[test]
fn test_lifecycle_clipboard_restore_hook_startup_is_a_noop() {
    // Arrange
    let calls = Arc::new(AtomicUsize::new(0));
    let calls_hook = Arc::clone(&calls);
    let mut hook = ClipboardRestoreHook::with_restore(move || {
        calls_hook.fetch_add(1, Ordering::SeqCst);
        ShutdownSummary::default()
    });

    // Act
    hook.on_startup();

    // Assert
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn test_lifecycle_clipboard_restore_hook_reports_no_recording_coordinator() {
    // Arrange
    let hooks = LifecycleHooks::new().with(Box::new(ClipboardRestoreHook::system()));

    // Act
    let state = hooks
        .recording_coordinator()
        .map(|shared| shared.status().state);

    // Assert
    assert_eq!(state, None);
}

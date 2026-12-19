// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the 15 s watchdog, rebind backoff and status vocabulary.

use std::cell::Cell;
use std::collections::VecDeque;
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::clock::MockClock;

use super::{
    ListenerHealth, REBIND_BASE_DELAY, REBIND_MAX_DELAY, REBIND_REASON_LISTEN_FD_INVALID,
    REBIND_REASON_PATH_MISSING_OR_REPLACED, RebindReason, SharedWatchdogStatus, SocketIdentity,
    TickOutcome, WATCHDOG_INTERVAL, Watchdog, WatchdogStatus, probe_listener, probe_with,
    rebind_delay, socket_identity,
};

fn clock_at(millis: u64) -> MockClock {
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(millis));
    clock
}

fn clock_unused() -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    clock
}

fn clock_sequence(values: Vec<u64>) -> MockClock {
    let calls = values.len();
    let ticks: Arc<Mutex<VecDeque<Duration>>> = Arc::new(Mutex::new(
        values.into_iter().map(Duration::from_millis).collect(),
    ));
    let mut clock = MockClock::new();
    clock.expect_now().times(calls).returning(move || {
        let mut guard = match ticks.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.pop_front().unwrap_or(Duration::MAX)
    });
    clock
}

fn assert_backoff_row(retry: u32, expected: Duration) {
    assert_eq!(rebind_delay(retry), expected, "retry {retry}");
}

fn assert_rebind_tick(watchdog: &mut Watchdog<'_>, expected_delay: Duration) {
    assert_eq!(
        watchdog.tick(|| ListenerHealth::PathMissingOrReplaced),
        TickOutcome::Rebind {
            reason: RebindReason::PathMissingOrReplaced,
            delay: expected_delay,
        }
    );
}

#[test]
fn test_watchdog_interval_and_vocabulary_constants_are_exact() {
    assert_eq!(WATCHDOG_INTERVAL, Duration::from_secs(15));
    assert_eq!(WATCHDOG_INTERVAL.as_millis(), 15_000);
    assert_eq!(REBIND_BASE_DELAY, Duration::from_millis(500));
    assert_eq!(REBIND_MAX_DELAY, Duration::from_secs(30));
    assert_eq!(REBIND_REASON_LISTEN_FD_INVALID, "listen-fd-invalid");
    assert_eq!(
        REBIND_REASON_PATH_MISSING_OR_REPLACED,
        "path-missing-or-replaced"
    );
    assert_eq!(WatchdogStatus::Stopped.as_str(), "stopped");
    assert_eq!(WatchdogStatus::Rebinding.as_str(), "rebinding");
    assert_eq!(WatchdogStatus::Listening.as_str(), "listening");
    assert_eq!(RebindReason::ListenFdInvalid.as_str(), "listen-fd-invalid");
    assert_eq!(
        RebindReason::PathMissingOrReplaced.as_str(),
        "path-missing-or-replaced"
    );
}

#[test]
fn test_watchdog_rebind_delay_follows_the_capped_exponential_table() {
    assert_backoff_row(0, Duration::from_millis(500));
    assert_backoff_row(1, Duration::from_secs(1));
    assert_backoff_row(2, Duration::from_secs(2));
    assert_backoff_row(3, Duration::from_secs(4));
    assert_backoff_row(4, Duration::from_secs(8));
    assert_backoff_row(5, Duration::from_secs(16));
    assert_backoff_row(6, Duration::from_secs(30));
    assert_backoff_row(7, Duration::from_secs(30));
    assert_backoff_row(64, Duration::from_secs(30));
    assert_backoff_row(u32::MAX, Duration::from_secs(30));
}

#[test]
fn test_watchdog_listener_health_maps_each_variant_to_its_reason() {
    assert_eq!(ListenerHealth::Healthy.rebind_reason(), None);
    assert_eq!(
        ListenerHealth::ListenFdInvalid.rebind_reason(),
        Some(RebindReason::ListenFdInvalid)
    );
    assert_eq!(
        ListenerHealth::PathMissingOrReplaced.rebind_reason(),
        Some(RebindReason::PathMissingOrReplaced)
    );
}

#[test]
fn test_watchdog_socket_identity_matches_the_file_metadata()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let directory = tempfile::TempDir::new()?;
    let socket = directory.path().join("runtime.sock");
    let listener = UnixListener::bind(&socket)?;
    let metadata = fs::metadata(&socket)?;

    // Act
    let identity = socket_identity(&socket)?;
    let health = probe_listener(&listener, &socket, identity);

    // Assert
    assert_eq!(
        identity,
        SocketIdentity {
            dev: metadata.dev(),
            ino: metadata.ino(),
        }
    );
    assert_eq!(health, ListenerHealth::Healthy);
    Ok(())
}

#[test]
fn test_watchdog_socket_identity_missing_path_returns_not_found()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let directory = tempfile::TempDir::new()?;
    let missing = directory.path().join("missing.sock");

    // Act
    let kind = socket_identity(&missing).map_err(|error| error.kind());

    // Assert
    assert_eq!(kind, Err(io::ErrorKind::NotFound));
    Ok(())
}

#[test]
fn test_watchdog_probe_with_invalid_fd_returns_listen_fd_invalid()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let directory = tempfile::TempDir::new()?;
    let missing = directory.path().join("missing.sock");
    let wrong = SocketIdentity { dev: 0, ino: 0 };

    // Act
    let health = probe_with(|| false, &missing, wrong);

    // Assert
    assert_eq!(health, ListenerHealth::ListenFdInvalid);
    Ok(())
}

#[test]
fn test_watchdog_probe_with_matching_and_mismatched_identity()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let directory = tempfile::TempDir::new()?;
    let path = directory.path().join("socket");
    fs::write(&path, b"identity")?;
    let identity = socket_identity(&path)?;
    let mismatched = SocketIdentity {
        dev: identity.dev,
        ino: identity.ino.wrapping_add(1),
    };

    // Act
    let matching = probe_with(|| true, &path, identity);
    let replaced = probe_with(|| true, &path, mismatched);

    // Assert
    assert_eq!(matching, ListenerHealth::Healthy);
    assert_eq!(replaced, ListenerHealth::PathMissingOrReplaced);
    Ok(())
}

#[test]
fn test_watchdog_probe_with_missing_path_returns_path_missing_or_replaced()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let directory = tempfile::TempDir::new()?;
    let missing = directory.path().join("missing.sock");
    let identity = SocketIdentity { dev: 0, ino: 0 };

    // Act
    let health = probe_with(|| true, &missing, identity);

    // Assert
    assert_eq!(health, ListenerHealth::PathMissingOrReplaced);
    Ok(())
}

#[test]
fn test_watchdog_new_starts_stopped_without_reading_the_clock() {
    // Arrange
    let clock = clock_unused();
    let calls = Cell::new(0_usize);

    // Act
    let mut watchdog = Watchdog::new(&clock);
    let outcome = watchdog.tick(|| {
        calls.set(calls.get().saturating_add(1));
        ListenerHealth::Healthy
    });

    // Assert
    assert_eq!(watchdog.status(), WatchdogStatus::Stopped);
    assert_eq!(watchdog.next_deadline(), Duration::ZERO);
    assert_eq!(watchdog.retry(), 0);
    assert_eq!(watchdog.last_reason(), None);
    assert_eq!(outcome, TickOutcome::Idle);
    assert_eq!(calls.get(), 0);
}

#[test]
fn test_watchdog_arm_sets_listening_and_fifteen_second_deadline() {
    // Arrange
    let clock = clock_at(1_000);

    // Act
    let mut watchdog = Watchdog::new(&clock);
    let armed = watchdog.arm();

    // Assert
    assert_eq!(armed, WatchdogStatus::Listening);
    assert_eq!(watchdog.status(), WatchdogStatus::Listening);
    assert_eq!(watchdog.next_deadline(), Duration::from_millis(16_000));
    assert_eq!(watchdog.retry(), 0);
    assert_eq!(watchdog.last_reason(), None);
}

#[test]
fn test_watchdog_tick_before_deadline_returns_idle_without_probe() {
    // Arrange
    let clock = clock_sequence(vec![0, 14_999]);
    let calls = Cell::new(0_usize);
    let mut watchdog = Watchdog::new(&clock);
    assert_eq!(watchdog.arm(), WatchdogStatus::Listening);

    // Act
    let outcome = watchdog.tick(|| {
        calls.set(calls.get().saturating_add(1));
        ListenerHealth::Healthy
    });

    // Assert
    assert_eq!(outcome, TickOutcome::Idle);
    assert_eq!(calls.get(), 0);
    assert_eq!(watchdog.status(), WatchdogStatus::Listening);
}

#[test]
fn test_watchdog_tick_healthy_at_deadline_returns_listening() {
    // Arrange
    let clock = clock_sequence(vec![0, 15_000]);
    let mut watchdog = Watchdog::new(&clock);
    assert_eq!(watchdog.arm(), WatchdogStatus::Listening);

    // Act
    let outcome = watchdog.tick(|| ListenerHealth::Healthy);

    // Assert
    assert_eq!(outcome, TickOutcome::Listening);
    assert_eq!(watchdog.status(), WatchdogStatus::Listening);
    assert_eq!(watchdog.next_deadline(), Duration::from_millis(30_000));
    assert_eq!(watchdog.retry(), 0);
    assert_eq!(watchdog.last_reason(), None);
}

#[test]
fn test_watchdog_tick_invalid_fd_at_deadline_schedules_rebind() {
    // Arrange
    let clock = clock_sequence(vec![0, 15_000]);
    let mut watchdog = Watchdog::new(&clock);
    assert_eq!(watchdog.arm(), WatchdogStatus::Listening);

    // Act
    let outcome = watchdog.tick(|| ListenerHealth::ListenFdInvalid);

    // Assert
    assert_eq!(
        outcome,
        TickOutcome::Rebind {
            reason: RebindReason::ListenFdInvalid,
            delay: Duration::from_millis(500),
        }
    );
    assert_eq!(watchdog.status(), WatchdogStatus::Rebinding);
    assert_eq!(watchdog.last_reason(), Some(RebindReason::ListenFdInvalid));
    assert_eq!(watchdog.retry(), 1);
    assert_eq!(watchdog.next_deadline(), Duration::from_millis(15_500));
}

#[test]
fn test_watchdog_tick_path_missing_at_deadline_schedules_rebind() {
    // Arrange
    let clock = clock_sequence(vec![0, 15_000]);
    let mut watchdog = Watchdog::new(&clock);
    assert_eq!(watchdog.arm(), WatchdogStatus::Listening);

    // Act
    let outcome = watchdog.tick(|| ListenerHealth::PathMissingOrReplaced);

    // Assert
    assert_eq!(
        outcome,
        TickOutcome::Rebind {
            reason: RebindReason::PathMissingOrReplaced,
            delay: Duration::from_millis(500),
        }
    );
    assert_eq!(watchdog.status(), WatchdogStatus::Rebinding);
    assert_eq!(
        watchdog.last_reason(),
        Some(RebindReason::PathMissingOrReplaced)
    );
    assert_eq!(watchdog.retry(), 1);
    assert_eq!(watchdog.next_deadline(), Duration::from_millis(15_500));
}

#[test]
fn test_watchdog_repeated_failures_increment_backoff_until_the_cap() {
    // Arrange
    let clock = clock_sequence(vec![
        0, 15_000, 15_500, 16_500, 18_500, 22_500, 30_500, 46_500, 76_500,
    ]);
    let mut watchdog = Watchdog::new(&clock);
    assert_eq!(watchdog.arm(), WatchdogStatus::Listening);

    // Act
    assert_rebind_tick(&mut watchdog, Duration::from_millis(500));
    assert_rebind_tick(&mut watchdog, Duration::from_millis(1_000));
    assert_rebind_tick(&mut watchdog, Duration::from_millis(2_000));
    assert_rebind_tick(&mut watchdog, Duration::from_millis(4_000));
    assert_rebind_tick(&mut watchdog, Duration::from_millis(8_000));
    assert_rebind_tick(&mut watchdog, Duration::from_millis(16_000));
    assert_rebind_tick(&mut watchdog, Duration::from_secs(30));
    assert_rebind_tick(&mut watchdog, Duration::from_secs(30));

    // Assert
    assert_eq!(watchdog.retry(), 8);
    assert_eq!(watchdog.status(), WatchdogStatus::Rebinding);
    assert_eq!(watchdog.next_deadline(), Duration::from_millis(106_500));
}

#[test]
fn test_watchdog_healthy_tick_resets_retry_and_reason() {
    // Arrange
    let clock = clock_sequence(vec![0, 15_000, 15_500]);
    let mut watchdog = Watchdog::new(&clock);
    assert_eq!(watchdog.arm(), WatchdogStatus::Listening);
    assert_rebind_tick(&mut watchdog, Duration::from_millis(500));

    // Act
    let outcome = watchdog.tick(|| ListenerHealth::Healthy);

    // Assert
    assert_eq!(outcome, TickOutcome::Listening);
    assert_eq!(watchdog.status(), WatchdogStatus::Listening);
    assert_eq!(watchdog.retry(), 0);
    assert_eq!(watchdog.last_reason(), None);
    assert_eq!(watchdog.next_deadline(), Duration::from_millis(30_500));
}

#[test]
fn test_watchdog_rearm_resets_the_deadline_and_retry() {
    // Arrange
    let clock = clock_sequence(vec![0, 15_000, 15_001]);
    let mut watchdog = Watchdog::new(&clock);
    assert_eq!(watchdog.arm(), WatchdogStatus::Listening);
    assert_rebind_tick(&mut watchdog, Duration::from_millis(500));

    // Act
    assert_eq!(watchdog.stop(), WatchdogStatus::Stopped);
    let armed = watchdog.arm();

    // Assert
    assert_eq!(armed, WatchdogStatus::Listening);
    assert_eq!(watchdog.status(), WatchdogStatus::Listening);
    assert_eq!(watchdog.retry(), 0);
    assert_eq!(watchdog.last_reason(), None);
    assert_eq!(watchdog.next_deadline(), Duration::from_millis(30_001));
}

#[test]
fn test_watchdog_tick_saturates_the_deadline_at_duration_max() {
    // Arrange
    let mut clock = MockClock::new();
    clock.expect_now().times(2).return_const(Duration::MAX);
    let mut watchdog = Watchdog::new(&clock);
    assert_eq!(watchdog.arm(), WatchdogStatus::Listening);

    // Act
    let outcome = watchdog.tick(|| ListenerHealth::Healthy);

    // Assert
    assert_eq!(outcome, TickOutcome::Listening);
    assert_eq!(watchdog.next_deadline(), Duration::MAX);
    assert_eq!(watchdog.status(), WatchdogStatus::Listening);
}

#[test]
fn test_watchdog_stop_returns_stopped_and_tick_is_idle_without_clock() {
    // Arrange
    let clock = clock_at(0);
    let calls = Cell::new(0_usize);
    let mut watchdog = Watchdog::new(&clock);
    assert_eq!(watchdog.arm(), WatchdogStatus::Listening);

    // Act
    let stopped = watchdog.stop();
    let outcome = watchdog.tick(|| {
        calls.set(calls.get().saturating_add(1));
        ListenerHealth::Healthy
    });

    // Assert
    assert_eq!(stopped, WatchdogStatus::Stopped);
    assert_eq!(watchdog.status(), WatchdogStatus::Stopped);
    assert_eq!(outcome, TickOutcome::Idle);
    assert_eq!(calls.get(), 0);
}

#[test]
fn test_watchdog_shared_status_clones_share_the_current_value() {
    // Arrange
    let shared = SharedWatchdogStatus::new(WatchdogStatus::Stopped);
    let clone = shared.clone();

    // Act
    shared.set(WatchdogStatus::Listening);
    let after_listening = clone.get();
    clone.set(WatchdogStatus::Rebinding);
    let after_rebinding = shared.get();

    // Assert
    assert_eq!(after_listening, WatchdogStatus::Listening);
    assert_eq!(after_rebinding, WatchdogStatus::Rebinding);
}

#[test]
fn test_watchdog_shared_status_recovers_after_a_poisoned_lock() {
    // Arrange
    let shared = SharedWatchdogStatus::new(WatchdogStatus::Listening);
    let poisoned = std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            let _guard = shared
                .status
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            panic!("poison the watchdog status lock");
        });
        handle.join().is_err()
    });

    // Act
    let before = shared.get();
    shared.set(WatchdogStatus::Rebinding);
    let after = shared.get();

    // Assert
    assert!(poisoned, "the helper thread poisons the status lock");
    assert_eq!(before, WatchdogStatus::Listening);
    assert_eq!(after, WatchdogStatus::Rebinding);
}

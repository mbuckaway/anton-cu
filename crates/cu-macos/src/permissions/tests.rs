// SPDX-License-Identifier: MIT

//! Unit tests for the TCC permission runtime, waiter and OS-aware guide (RT71).

use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::clock::MockClock;

use super::{
    DEFAULT_TIMEOUT_MS, EnsureOutcome, EnsureRequest, FullDiskAccessError, FullDiskAccessState,
    GuideKind, GuidePane, GuideResult, GuideVariant, MAX_TIMEOUT_MS, POLL_INTERVAL,
    PermissionRuntime, PermissionSeams, PermissionValues, map_fda_errno, parse_os_version,
};

fn unused_clock() -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(0).returning(|| Duration::ZERO);
    clock
}

fn test_seams() -> PermissionSeams {
    PermissionSeams {
        probe_ax: Arc::new(|| false),
        probe_screen: Arc::new(|| false),
        probe_fda: Arc::new(|| Ok(FullDiskAccessState::Absent)),
        clock: Arc::new(unused_clock()),
        sleeper: Arc::new(|_| {}),
        os_version: Arc::new(|| (27, 3)),
        stop: Arc::new(|| false),
        override_pane_verified: false,
    }
}

#[derive(Default)]
struct WaiterState {
    now: Duration,
    sleeps: Vec<Duration>,
}

type Sleeper = Arc<dyn Fn(Duration) + Send + Sync>;
type SharedWaiterState = Arc<Mutex<WaiterState>>;

fn waiter_clock_and_sleeper(now_calls: usize) -> (MockClock, Sleeper, SharedWaiterState) {
    let state = Arc::new(Mutex::new(WaiterState::default()));
    let clock_state = Arc::clone(&state);
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(now_calls)
        .returning(move || clock_state.lock().expect("waiter state lock").now);
    let sleeper_state = Arc::clone(&state);
    let sleeper: Sleeper = Arc::new(move |duration| {
        let mut guard = sleeper_state.lock().expect("waiter state lock");
        guard.sleeps.push(duration);
        guard.now += duration;
    });
    (clock, sleeper, state)
}

fn sleeps_of(state: &Arc<Mutex<WaiterState>>) -> Vec<Duration> {
    state.lock().expect("waiter state lock").sleeps.clone()
}

fn timeout_elapsed_of(state: &Arc<Mutex<WaiterState>>) -> Duration {
    state.lock().expect("waiter state lock").now
}

struct TimeoutRun {
    outcome: EnsureOutcome,
    sleeps: Vec<Duration>,
    elapsed: Duration,
    probe_calls: usize,
}

fn run_timeout(timeout_ms: u64, now_calls: usize) -> TimeoutRun {
    let probes = Arc::new(AtomicUsize::new(0));
    let ax_probes = Arc::clone(&probes);
    let (clock, sleeper, state) = waiter_clock_and_sleeper(now_calls);
    let mut seams = test_seams();
    seams.probe_ax = Arc::new(move || {
        ax_probes.fetch_add(1, Ordering::SeqCst);
        false
    });
    seams.clock = Arc::new(clock);
    seams.sleeper = sleeper;
    let runtime = PermissionRuntime::with_seams(seams);
    let request = EnsureRequest {
        needs_ax: true,
        needs_screen: true,
        needs_fda: false,
        timeout_ms,
    };
    let outcome = runtime.ensure(&request);
    TimeoutRun {
        outcome,
        sleeps: sleeps_of(&state),
        elapsed: timeout_elapsed_of(&state),
        probe_calls: probes.load(Ordering::SeqCst),
    }
}

fn guide_runtime(os_version: (u32, u32), verified: bool) -> PermissionRuntime {
    let mut seams = test_seams();
    seams.probe_ax = Arc::new(|| true);
    seams.probe_screen = Arc::new(|| false);
    seams.os_version = Arc::new(move || os_version);
    PermissionRuntime::with_seams(seams).with_override_pane_verified(verified)
}

fn default_system_runtime(os_version: (u32, u32)) -> PermissionRuntime {
    PermissionRuntime::with_seams(PermissionSeams {
        probe_ax: Arc::new(|| true),
        probe_screen: Arc::new(|| false),
        os_version: Arc::new(move || os_version),
        ..super::system_seams()
    })
}

fn fda_runtime(result: Result<FullDiskAccessState, FullDiskAccessError>) -> PermissionRuntime {
    let mut seams = test_seams();
    seams.probe_fda = Arc::new(move || result);
    PermissionRuntime::with_seams(seams)
}

#[test]
fn test_permissions_constants_match_the_waiter_contract() {
    assert_eq!(POLL_INTERVAL, Duration::from_millis(500));
    assert_eq!(MAX_TIMEOUT_MS, 240_000);
    assert_eq!(DEFAULT_TIMEOUT_MS, 240_000);
    assert_eq!(DEFAULT_TIMEOUT_MS, MAX_TIMEOUT_MS);
}

#[test]
fn test_permissions_probe_returns_both_values() {
    // Arrange
    let mut seams = test_seams();
    seams.probe_ax = Arc::new(|| true);
    seams.probe_screen = Arc::new(|| false);
    let runtime = PermissionRuntime::with_seams(seams);

    // Act
    let values = runtime.probe();

    // Assert
    assert_eq!(
        values,
        PermissionValues {
            accessibility: true,
            screen_recording: false,
        }
    );
}

#[test]
fn test_permissions_probe_reinvokes_closures_without_cache() {
    // Arrange
    let ax = Arc::new(AtomicBool::new(false));
    let ax_state = Arc::clone(&ax);
    let mut seams = test_seams();
    seams.probe_ax = Arc::new(move || ax_state.load(Ordering::SeqCst));
    let runtime = PermissionRuntime::with_seams(seams);

    // Act
    let first = runtime.probe();
    ax.store(true, Ordering::SeqCst);
    let second = runtime.probe();

    // Assert
    assert_eq!(
        first,
        PermissionValues {
            accessibility: false,
            screen_recording: false,
        }
    );
    assert_eq!(
        second,
        PermissionValues {
            accessibility: true,
            screen_recording: false,
        }
    );
}

#[test]
fn test_permissions_ensure_satisfied_immediately_returns_without_sleeping() {
    // Arrange
    let sleep_calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&sleep_calls);
    let mut seams = test_seams();
    seams.probe_ax = Arc::new(|| true);
    seams.probe_screen = Arc::new(|| true);
    seams.sleeper = Arc::new(move |_| {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    let runtime = PermissionRuntime::with_seams(seams);
    let request = EnsureRequest {
        needs_ax: true,
        needs_screen: true,
        needs_fda: false,
        timeout_ms: 240_000,
    };

    // Act
    let outcome = runtime.ensure(&request);

    // Assert
    assert_eq!(
        outcome,
        EnsureOutcome::Satisfied(PermissionValues {
            accessibility: true,
            screen_recording: true,
        })
    );
    assert_eq!(sleep_calls.load(Ordering::SeqCst), 0);
}

#[test]
fn test_permissions_ensure_no_requirements_is_satisfied_immediately() {
    // Arrange
    let runtime = PermissionRuntime::with_seams(test_seams());
    let request = EnsureRequest {
        needs_ax: false,
        needs_screen: false,
        needs_fda: false,
        timeout_ms: 240_000,
    };

    // Act
    let outcome = runtime.ensure(&request);

    // Assert
    assert_eq!(
        outcome,
        EnsureOutcome::Satisfied(PermissionValues {
            accessibility: false,
            screen_recording: false,
        })
    );
}

#[test]
fn test_permissions_ensure_accessibility_only_ignores_missing_screen() {
    // Arrange
    let mut seams = test_seams();
    seams.probe_ax = Arc::new(|| true);
    seams.probe_screen = Arc::new(|| false);
    let runtime = PermissionRuntime::with_seams(seams);
    let request = EnsureRequest {
        needs_ax: true,
        needs_screen: false,
        needs_fda: false,
        timeout_ms: 240_000,
    };

    // Act
    let outcome = runtime.ensure(&request);

    // Assert
    assert_eq!(
        outcome,
        EnsureOutcome::Satisfied(PermissionValues {
            accessibility: true,
            screen_recording: false,
        })
    );
}

#[test]
fn test_permissions_ensure_screen_only_ignores_missing_accessibility() {
    // Arrange
    let mut seams = test_seams();
    seams.probe_ax = Arc::new(|| false);
    seams.probe_screen = Arc::new(|| true);
    let runtime = PermissionRuntime::with_seams(seams);
    let request = EnsureRequest {
        needs_ax: false,
        needs_screen: true,
        needs_fda: false,
        timeout_ms: 240_000,
    };

    // Act
    let outcome = runtime.ensure(&request);

    // Assert
    assert_eq!(
        outcome,
        EnsureOutcome::Satisfied(PermissionValues {
            accessibility: false,
            screen_recording: true,
        })
    );
}

#[test]
fn test_permissions_ensure_needs_fda_never_waits_or_probes_fda() {
    // Arrange
    let fda_calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&fda_calls);
    let mut seams = test_seams();
    seams.probe_fda = Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
        Ok(FullDiskAccessState::Denied)
    });
    let runtime = PermissionRuntime::with_seams(seams);
    let request = EnsureRequest {
        needs_ax: false,
        needs_screen: false,
        needs_fda: true,
        timeout_ms: 240_000,
    };

    // Act
    let outcome = runtime.ensure(&request);

    // Assert
    assert_eq!(
        outcome,
        EnsureOutcome::Satisfied(PermissionValues {
            accessibility: false,
            screen_recording: false,
        })
    );
    assert_eq!(fda_calls.load(Ordering::SeqCst), 0);
}

#[test]
fn test_permissions_ensure_polls_every_500ms_until_satisfied() {
    // Arrange
    let ax_calls = Arc::new(AtomicUsize::new(0));
    let ax_counter = Arc::clone(&ax_calls);
    let screen_calls = Arc::new(AtomicUsize::new(0));
    let screen_counter = Arc::clone(&screen_calls);
    let (clock, sleeper, state) = waiter_clock_and_sleeper(3);
    let mut seams = test_seams();
    seams.probe_ax = Arc::new(move || ax_counter.fetch_add(1, Ordering::SeqCst) >= 2);
    seams.probe_screen = Arc::new(move || {
        screen_counter.fetch_add(1, Ordering::SeqCst);
        false
    });
    seams.clock = Arc::new(clock);
    seams.sleeper = sleeper;
    let runtime = PermissionRuntime::with_seams(seams);
    let request = EnsureRequest {
        needs_ax: true,
        needs_screen: false,
        needs_fda: false,
        timeout_ms: 10_000,
    };

    // Act
    let outcome = runtime.ensure(&request);

    // Assert
    assert_eq!(
        outcome,
        EnsureOutcome::Satisfied(PermissionValues {
            accessibility: true,
            screen_recording: false,
        })
    );
    assert_eq!(ax_calls.load(Ordering::SeqCst), 3);
    assert_eq!(screen_calls.load(Ordering::SeqCst), 3);
    assert_eq!(
        sleeps_of(&state),
        vec![Duration::from_millis(500), Duration::from_millis(500)]
    );
}

#[test]
fn test_permissions_ensure_zero_timeout_returns_current_values() {
    // Act
    let run = run_timeout(0, 2);

    // Assert
    assert_eq!(
        run.outcome,
        EnsureOutcome::TimedOut(PermissionValues {
            accessibility: false,
            screen_recording: false,
        })
    );
    assert_eq!(run.probe_calls, 1);
    assert_eq!(run.sleeps, Vec::new());
    assert_eq!(run.elapsed, Duration::ZERO);
}

#[test]
fn test_permissions_ensure_one_millisecond_timeout_sleeps_remaining() {
    // Act
    let run = run_timeout(1, 3);

    // Assert
    assert_eq!(
        run.outcome,
        EnsureOutcome::TimedOut(PermissionValues {
            accessibility: false,
            screen_recording: false,
        })
    );
    assert_eq!(run.probe_calls, 2);
    assert_eq!(run.sleeps, vec![Duration::from_millis(1)]);
    assert_eq!(run.elapsed, Duration::from_millis(1));
}

#[test]
fn test_permissions_ensure_sub_poll_timeout_sleeps_remaining() {
    // Act
    let run = run_timeout(250, 3);

    // Assert
    assert_eq!(
        run.outcome,
        EnsureOutcome::TimedOut(PermissionValues {
            accessibility: false,
            screen_recording: false,
        })
    );
    assert_eq!(run.probe_calls, 2);
    assert_eq!(run.sleeps, vec![Duration::from_millis(250)]);
    assert_eq!(run.elapsed, Duration::from_millis(250));
}

#[test]
fn test_permissions_ensure_timeout_returns_current_values_after_240_seconds() {
    // Act
    let run = run_timeout(240_000, 482);

    // Assert
    assert_eq!(
        run.outcome,
        EnsureOutcome::TimedOut(PermissionValues {
            accessibility: false,
            screen_recording: false,
        })
    );
    assert_eq!(run.probe_calls, 481);
    assert_eq!(run.sleeps.len(), 480);
    assert_eq!(run.sleeps.first(), Some(&Duration::from_millis(500)));
    assert_eq!(run.sleeps.last(), Some(&Duration::from_millis(500)));
    assert_eq!(run.elapsed, Duration::from_millis(240_000));
}

#[test]
fn test_permissions_ensure_timeout_clamps_above_240_seconds() {
    // Act
    let run = run_timeout(u64::MAX, 482);

    // Assert
    assert_eq!(
        run.outcome,
        EnsureOutcome::TimedOut(PermissionValues {
            accessibility: false,
            screen_recording: false,
        })
    );
    assert_eq!(run.probe_calls, 481);
    assert_eq!(run.sleeps.len(), 480);
    assert_eq!(run.elapsed, Duration::from_millis(240_000));
}

#[test]
fn test_permissions_ensure_stop_before_sleep_returns_timed_out() {
    // Arrange: shutdown is already requested when the waiter starts.
    let (clock, sleeper, state) = waiter_clock_and_sleeper(2);
    let probes = Arc::new(AtomicUsize::new(0));
    let ax_probes = Arc::clone(&probes);
    let mut seams = test_seams();
    seams.probe_ax = Arc::new(move || {
        ax_probes.fetch_add(1, Ordering::SeqCst);
        false
    });
    seams.clock = Arc::new(clock);
    seams.sleeper = sleeper;
    seams.stop = Arc::new(|| true);
    let runtime = PermissionRuntime::with_seams(seams);
    let request = EnsureRequest {
        needs_ax: true,
        needs_screen: false,
        needs_fda: false,
        timeout_ms: 240_000,
    };

    // Act
    let outcome = runtime.ensure(&request);

    // Assert
    assert_eq!(
        outcome,
        EnsureOutcome::TimedOut(PermissionValues {
            accessibility: false,
            screen_recording: false,
        })
    );
    assert_eq!(probes.load(Ordering::SeqCst), 1);
    assert_eq!(sleeps_of(&state), Vec::new());
}

#[test]
fn test_permissions_ensure_stop_after_one_poll_returns_timed_out() {
    // Arrange: shutdown becomes requested during the first waiter sleep.
    let (clock, base_sleeper, state) = waiter_clock_and_sleeper(2);
    let stopped = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stopped);
    let sleeper_stop = Arc::clone(&stopped);
    let sleeper: Sleeper = Arc::new(move |duration| {
        base_sleeper(duration);
        sleeper_stop.store(true, Ordering::SeqCst);
    });
    let probes = Arc::new(AtomicUsize::new(0));
    let ax_probes = Arc::clone(&probes);
    let mut seams = test_seams();
    seams.probe_ax = Arc::new(move || {
        ax_probes.fetch_add(1, Ordering::SeqCst);
        false
    });
    seams.clock = Arc::new(clock);
    seams.sleeper = sleeper;
    seams.stop = Arc::new(move || stop_flag.load(Ordering::SeqCst));
    let runtime = PermissionRuntime::with_seams(seams);
    let request = EnsureRequest {
        needs_ax: true,
        needs_screen: false,
        needs_fda: false,
        timeout_ms: 240_000,
    };

    // Act
    let outcome = runtime.ensure(&request);

    // Assert
    assert_eq!(
        outcome,
        EnsureOutcome::TimedOut(PermissionValues {
            accessibility: false,
            screen_recording: false,
        })
    );
    assert_eq!(probes.load(Ordering::SeqCst), 1);
    assert_eq!(sleeps_of(&state), vec![Duration::from_millis(500)]);
}

#[test]
fn test_permissions_guide_below_27_3_returns_legacy_accessibility() {
    // Arrange
    let runtime = guide_runtime((27, 2), false);

    // Act
    let result = runtime.guide(GuideKind::Accessibility);

    // Assert
    assert_eq!(
        result,
        GuideResult {
            variant: GuideVariant::LegacyAccessibility,
            pane: GuidePane::Accessibility,
            values: PermissionValues {
                accessibility: true,
                screen_recording: false,
            },
        }
    );
    assert_eq!(result.variant.as_str(), "legacy_accessibility");
    assert_eq!(result.pane.as_str(), "accessibility");
}

#[test]
fn test_permissions_guide_major_below_27_returns_legacy_accessibility() {
    // Arrange
    let runtime = guide_runtime((26, 9), false);

    // Act
    let result = runtime.guide(GuideKind::Accessibility);

    // Assert
    assert_eq!(result.variant, GuideVariant::LegacyAccessibility);
    assert_eq!(result.pane, GuidePane::Accessibility);
}

#[test]
fn test_permissions_guide_at_27_3_unverified_returns_privacy_root_fallback() {
    // Arrange
    let runtime = guide_runtime((27, 3), false);

    // Act
    let result = runtime.guide(GuideKind::Accessibility);

    // Assert
    assert_eq!(
        result,
        GuideResult {
            variant: GuideVariant::SystemAppProtectionOverride,
            pane: GuidePane::PrivacyAndSecurityRoot,
            values: PermissionValues {
                accessibility: true,
                screen_recording: false,
            },
        }
    );
    assert_eq!(result.variant.as_str(), "system_app_protection_override");
    assert_eq!(result.pane.as_str(), "privacy_and_security_root");
}

#[test]
fn test_permissions_guide_above_27_3_unverified_returns_privacy_root_fallback() {
    // Arrange
    let runtime = guide_runtime((27, 4), false);

    // Act
    let result = runtime.guide(GuideKind::Accessibility);

    // Assert
    assert_eq!(result.variant, GuideVariant::SystemAppProtectionOverride);
    assert_eq!(result.pane, GuidePane::PrivacyAndSecurityRoot);
}

#[test]
fn test_permissions_guide_at_27_3_verified_returns_override_pane() {
    // Arrange
    let runtime = guide_runtime((27, 3), true);

    // Act
    let result = runtime.guide(GuideKind::Accessibility);

    // Assert
    assert_eq!(
        result,
        GuideResult {
            variant: GuideVariant::SystemAppProtectionOverride,
            pane: GuidePane::SystemAppProtectionOverride,
            values: PermissionValues {
                accessibility: true,
                screen_recording: false,
            },
        }
    );
    assert_eq!(result.pane.as_str(), "system_app_protection_override");
}

#[test]
fn test_permissions_system_default_at_27_3_routes_to_override_pane() {
    // Arrange
    let runtime = default_system_runtime((27, 3));

    // Act
    let result = runtime.guide(GuideKind::Accessibility);

    // Assert
    assert_eq!(
        result,
        GuideResult {
            variant: GuideVariant::SystemAppProtectionOverride,
            pane: GuidePane::SystemAppProtectionOverride,
            values: PermissionValues {
                accessibility: true,
                screen_recording: false,
            },
        }
    );
    assert_eq!(result.pane.as_str(), "system_app_protection_override");
}

#[test]
fn test_permissions_system_default_at_27_4_routes_to_override_pane() {
    // Arrange
    let runtime = default_system_runtime((27, 4));

    // Act
    let result = runtime.guide(GuideKind::Accessibility);

    // Assert
    assert_eq!(result.variant, GuideVariant::SystemAppProtectionOverride);
    assert_eq!(result.pane, GuidePane::SystemAppProtectionOverride);
}

#[test]
fn test_permissions_guide_wire_strings_avoid_bypass_wording() {
    // Act
    let strings = [
        GuideKind::Accessibility.as_str(),
        GuideVariant::LegacyAccessibility.as_str(),
        GuideVariant::SystemAppProtectionOverride.as_str(),
        GuidePane::Accessibility.as_str(),
        GuidePane::SystemAppProtectionOverride.as_str(),
        GuidePane::PrivacyAndSecurityRoot.as_str(),
    ];

    // Assert
    assert!(
        strings
            .iter()
            .all(|text| !text.contains("Bypass") && !text.contains("bypass")),
        "guide wire strings must not name the bypass path"
    );
}

#[test]
fn test_permissions_guide_kind_parse_round_trips_accessibility() {
    assert_eq!(GuideKind::Accessibility.as_str(), "accessibility");
    assert_eq!(
        GuideKind::parse("accessibility"),
        Some(GuideKind::Accessibility)
    );
    assert_eq!(GuideKind::parse("screen_recording"), None);
    assert_eq!(GuideKind::parse(""), None);
}

#[test]
fn test_permissions_guide_reinvokes_probes_without_cache() {
    // Arrange
    let ax = Arc::new(AtomicBool::new(false));
    let ax_state = Arc::clone(&ax);
    let mut seams = test_seams();
    seams.probe_ax = Arc::new(move || ax_state.load(Ordering::SeqCst));
    seams.probe_screen = Arc::new(|| true);
    seams.os_version = Arc::new(|| (26, 0));
    let runtime = PermissionRuntime::with_seams(seams);

    // Act
    let first = runtime.guide(GuideKind::Accessibility);
    ax.store(true, Ordering::SeqCst);
    let second = runtime.guide(GuideKind::Accessibility);

    // Assert
    assert_eq!(
        first.values,
        PermissionValues {
            accessibility: false,
            screen_recording: true,
        }
    );
    assert_eq!(
        second.values,
        PermissionValues {
            accessibility: true,
            screen_recording: true,
        }
    );
}

#[test]
fn test_permissions_full_disk_access_returns_granted() {
    // Arrange
    let runtime = fda_runtime(Ok(FullDiskAccessState::Granted));

    // Act
    let state = runtime.full_disk_access();

    // Assert
    assert_eq!(state, Ok(FullDiskAccessState::Granted));
}

#[test]
fn test_permissions_full_disk_access_returns_denied() {
    // Arrange
    let runtime = fda_runtime(Ok(FullDiskAccessState::Denied));

    // Act
    let state = runtime.full_disk_access();

    // Assert
    assert_eq!(state, Ok(FullDiskAccessState::Denied));
}

#[test]
fn test_permissions_full_disk_access_returns_absent() {
    // Arrange
    let runtime = fda_runtime(Ok(FullDiskAccessState::Absent));

    // Act
    let state = runtime.full_disk_access();

    // Assert
    assert_eq!(state, Ok(FullDiskAccessState::Absent));
}

#[test]
fn test_permissions_full_disk_access_returns_platform_error() {
    // Arrange
    let runtime = fda_runtime(Err(FullDiskAccessError::Platform(5)));

    // Act
    let state = runtime.full_disk_access();

    // Assert
    assert_eq!(state, Err(FullDiskAccessError::Platform(5)));
}

#[test]
fn test_permissions_full_disk_access_reinvokes_probe_without_cache() {
    // Arrange
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let mut seams = test_seams();
    seams.probe_fda = Arc::new(move || match counter.fetch_add(1, Ordering::SeqCst) {
        0 => Ok(FullDiskAccessState::Granted),
        _ => Ok(FullDiskAccessState::Denied),
    });
    let runtime = PermissionRuntime::with_seams(seams);

    // Act
    let first = runtime.full_disk_access();
    let second = runtime.full_disk_access();

    // Assert
    assert_eq!(first, Ok(FullDiskAccessState::Granted));
    assert_eq!(second, Ok(FullDiskAccessState::Denied));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn test_permissions_full_disk_access_state_as_str_covers_variants() {
    assert_eq!(FullDiskAccessState::Granted.as_str(), "granted");
    assert_eq!(FullDiskAccessState::Denied.as_str(), "denied");
    assert_eq!(FullDiskAccessState::Absent.as_str(), "absent");
}

#[test]
fn test_permissions_full_disk_access_error_display_names_the_platform_code() {
    // Act
    let text = FullDiskAccessError::Platform(13).to_string();

    // Assert
    assert_eq!(text, "full disk access probe failed with platform error 13");
}

#[test]
fn full_disk_access_probe() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a real directory, a missing path and a mode-000 directory.
    let temp = tempfile::tempdir()?;
    let directory = temp.path().join("WebDriver");
    std::fs::create_dir(&directory)?;

    // Act: the probe opens the directory with open(O_RDONLY|O_DIRECTORY|O_CLOEXEC).
    let granted = super::full_disk_access_probe(&directory);
    let absent = super::full_disk_access_probe(&temp.path().join("missing"));

    // Assert
    assert_eq!(granted, Ok(FullDiskAccessState::Granted));
    assert_eq!(absent, Ok(FullDiskAccessState::Absent));

    // Arrange: mode 000 is visible to stat but the open call fails with the real errno.
    let locked = temp.path().join("locked");
    std::fs::create_dir(&locked)?;
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000))?;

    // Act
    let denied = super::full_disk_access_probe(&locked);
    let stat = std::fs::metadata(&locked);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755))?;

    // Assert: a stat-based probe would return Granted, so this proves the open-based probe.
    assert_eq!(stat.map(|metadata| metadata.is_dir()).ok(), Some(true));
    assert_eq!(denied, Err(FullDiskAccessError::Platform(libc::EACCES)));
    Ok(())
}

#[test]
fn test_permissions_map_fda_errno_eperm_returns_denied() {
    assert_eq!(map_fda_errno(libc::EPERM), Ok(FullDiskAccessState::Denied));
}

#[test]
fn test_permissions_map_fda_errno_enoent_returns_absent() {
    assert_eq!(map_fda_errno(libc::ENOENT), Ok(FullDiskAccessState::Absent));
}

#[test]
fn test_permissions_map_fda_errno_eacces_returns_platform_error() {
    assert_eq!(
        map_fda_errno(libc::EACCES),
        Err(FullDiskAccessError::Platform(libc::EACCES))
    );
}

#[test]
fn test_permissions_map_fda_errno_arbitrary_returns_platform_error() {
    assert_eq!(map_fda_errno(42), Err(FullDiskAccessError::Platform(42)));
}

#[test]
fn test_permissions_fda_sources_forbid_escalation_and_tcc_database_writes() {
    // Arrange
    let permissions = include_str!("../permissions.rs");
    let admin = include_str!("../../../cu-service/src/admin.rs");
    let sources = [permissions, admin];
    let tokens = ["sudo", "tccutil", "TCC.db"];

    // Act
    let found: Vec<&str> = tokens
        .iter()
        .copied()
        .filter(|token| sources.iter().any(|source| source.contains(token)))
        .collect();

    // Assert
    assert_eq!(found, Vec::<&str>::new());
}

#[test]
fn test_permissions_system_os_version_is_stable_across_calls() {
    // Act
    let first = super::system_os_version();
    let second = super::system_os_version();

    // Assert
    assert_eq!(first, second);
}

#[test]
fn test_permissions_parse_os_version_reads_major_and_minor() {
    assert_eq!(parse_os_version("27.4"), Some((27, 4)));
    assert_eq!(parse_os_version(" 27.3.1\n"), Some((27, 3)));
    assert_eq!(parse_os_version("26.10"), Some((26, 10)));
}

#[test]
fn test_permissions_parse_os_version_rejects_malformed_input() {
    assert_eq!(parse_os_version("27"), None);
    assert_eq!(parse_os_version(""), None);
    assert_eq!(parse_os_version("x.4"), None);
    assert_eq!(parse_os_version("27.x"), None);
    assert_eq!(parse_os_version("27."), None);
}

#[test]
fn test_permissions_system_runtime_debug_reports_verified_override_flag() {
    // Act
    let runtime = PermissionRuntime::system();

    // Assert
    assert_eq!(
        format!("{runtime:?}"),
        "PermissionRuntime { override_pane_verified: true, .. }"
    );
}

#[test]
fn test_permissions_seams_debug_reports_the_override_flag() {
    // Act
    let rendered = format!("{:?}", test_seams());

    // Assert
    assert_eq!(
        rendered,
        "PermissionSeams { override_pane_verified: false, .. }"
    );
}

#[test]
fn test_permissions_override_pane_builder_flips_the_flag() {
    // Act
    let runtime = PermissionRuntime::with_seams(test_seams()).with_override_pane_verified(true);

    // Assert
    assert_eq!(
        format!("{runtime:?}"),
        "PermissionRuntime { override_pane_verified: true, .. }"
    );
}

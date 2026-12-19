// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `launch_app` success, failure and guard behavior.

use std::collections::VecDeque;
use std::time::Duration;

use serde_json::{Map, json};

use crate::clock::MockClock;
use crate::platform::{
    AppEntry, MockProcessAndWindows, PlatformError, PlatformWindow, WindowBounds,
};

use super::{
    Args, ArgsError, ERROR_REQUIRES_APP, POLL_INTERVAL_MS, Result as LaunchResult,
    clamped_timeout_ms, from_arguments, run, wait_for_primary_window_with,
};

fn clock_sequence(values: Vec<Duration>) -> impl FnMut() -> Duration {
    let mut values: VecDeque<Duration> = values.into();
    move || values.pop_front().unwrap_or(Duration::MAX)
}

fn window(window_id: u32, pid: i32, layer: i32) -> PlatformWindow {
    PlatformWindow {
        window_id,
        pid,
        layer,
        bounds: WindowBounds {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 80.0,
        },
        title: "Main".to_owned(),
    }
}

fn poll_window(poll: usize) -> Vec<PlatformWindow> {
    if poll >= 3 {
        vec![window(7, 42, 0)]
    } else {
        Vec::new()
    }
}

#[test]
fn test_launch_app_from_arguments_rejects_missing_and_bad_app() {
    // Arrange
    let missing = Map::new();
    let mut wrong_type = Map::new();
    wrong_type.insert("app".to_owned(), json!(7));

    // Act
    let missing_result = from_arguments(&missing);
    let wrong_result = from_arguments(&wrong_type);

    // Assert
    assert_eq!(
        (missing_result, wrong_result),
        (Err(ArgsError::RequiresApp), Err(ArgsError::RequiresApp))
    );
    assert_eq!(ERROR_REQUIRES_APP, "launch_app requires app");
    assert_eq!(ERROR_REQUIRES_APP.len(), 23);
}

#[test]
fn test_launch_app_empty_app_returns_requires_app_without_platform_calls() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps().times(0);
    apps.expect_launch_app().times(0);
    let args = Args {
        app: String::new(),
        wait_for_window: false,
        timeout_ms: super::TIMEOUT_MS_DEFAULT,
    };

    // Act
    let result = run(&apps, &MockClock::new(), |_| {}, &args);

    // Assert
    assert_eq!(result, LaunchResult::failure(ERROR_REQUIRES_APP));
}

#[test]
fn test_launch_app_already_running_returns_success_without_launching() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Safari", "com.apple.Safari", 42)]));
    apps.expect_frontmost_pid().times(2).returning(|| Some(42));
    apps.expect_launch_app().times(0);
    let args = Args {
        app: "Safari".to_owned(),
        wait_for_window: false,
        timeout_ms: super::TIMEOUT_MS_DEFAULT,
    };

    // Act
    let result = run(&apps, &MockClock::new(), |_| {}, &args);

    // Assert
    assert_eq!(
        result,
        LaunchResult {
            ok: true,
            message: Some("launched Safari".to_owned()),
            used_backend: Some("launch_services".to_owned()),
            foreground_changed: Some(false),
            window_ready: None,
            window_id: None,
            reused_existing: None,
            error: None,
        }
    );
}

#[test]
fn test_launch_app_not_running_launches_with_two_second_timeout() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    apps.expect_launch_app()
        .with(
            mockall::predicate::eq("Safari"),
            mockall::predicate::eq(Duration::from_secs(2)),
        )
        .times(1)
        .returning(|_, _| Ok(Some(42)));
    apps.expect_frontmost_pid().times(2).returning(|| Some(42));
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0)]));
    let args = Args {
        app: "Safari".to_owned(),
        wait_for_window: true,
        timeout_ms: 50,
    };

    // Act
    let result = run(&apps, &MockClock::new(), |_| {}, &args);

    // Assert
    assert!(result.ok);
    assert_eq!(result.message.as_deref(), Some("launched Safari"));
    assert_eq!(result.used_backend.as_deref(), Some("launch_services"));
    assert_eq!(result.foreground_changed, Some(false));
    assert_eq!(result.window_ready, Some(true));
    assert_eq!(result.window_id, Some(7));
    assert_eq!(result.reused_existing, Some(false));
}

#[test]
fn test_launch_app_measures_foreground_change_from_frontmost_pid() {
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    apps.expect_launch_app()
        .with(
            mockall::predicate::eq("Safari"),
            mockall::predicate::eq(Duration::from_secs(2)),
        )
        .times(1)
        .returning(|_, _| Ok(Some(42)));
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen = std::sync::Arc::clone(&calls);
    apps.expect_frontmost_pid().times(2).returning(move || {
        let index = seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Some(if index == 0 { 1 } else { 42 })
    });
    let args = Args {
        app: "Safari".to_owned(),
        wait_for_window: false,
        timeout_ms: super::TIMEOUT_MS_DEFAULT,
    };

    let result = run(&apps, &MockClock::new(), |_| {}, &args);

    assert_eq!(result.foreground_changed, Some(true));
}

#[test]
fn test_launch_app_launch_failure_returns_the_typed_error_string() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    apps.expect_frontmost_pid().times(1).returning(|| None);
    apps.expect_launch_app()
        .with(
            mockall::predicate::eq("Ghost"),
            mockall::predicate::eq(Duration::from_secs(2)),
        )
        .times(1)
        .returning(|_, _| Ok(None));
    let args = Args {
        app: "Ghost".to_owned(),
        wait_for_window: false,
        timeout_ms: super::TIMEOUT_MS_DEFAULT,
    };

    // Act
    let result = run(&apps, &MockClock::new(), |_| {}, &args);

    // Assert
    assert_eq!(
        result,
        LaunchResult::failure("could not launch or resolve app: Ghost")
    );
}

#[test]
fn test_launch_app_platform_error_returns_the_same_typed_failure() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Err(PlatformError::Unavailable));
    apps.expect_frontmost_pid().times(1).returning(|| None);
    apps.expect_launch_app().times(0);
    let args = Args {
        app: "Ghost".to_owned(),
        wait_for_window: false,
        timeout_ms: super::TIMEOUT_MS_DEFAULT,
    };

    // Act
    let result = run(&apps, &MockClock::new(), |_| {}, &args);

    // Assert
    assert_eq!(
        result,
        LaunchResult::failure("could not launch or resolve app: Ghost")
    );
}

#[test]
fn test_launch_app_result_into_value_matches_the_wire_shape() {
    // Arrange
    let success = LaunchResult {
        ok: true,
        message: Some("launched Safari".to_owned()),
        used_backend: Some("launch_services".to_owned()),
        foreground_changed: Some(false),
        window_ready: None,
        window_id: None,
        reused_existing: None,
        error: None,
    };
    let failure = LaunchResult::failure("could not launch or resolve app: Ghost");

    // Act
    let success_value = success.into_value();
    let failure_value = failure.into_value();

    // Assert
    assert_eq!(
        success_value,
        json!({
            "ok": true,
            "message": "launched Safari",
            "used_backend": "launch_services",
            "foreground_changed": false,
        })
    );
    assert_eq!(
        failure_value,
        json!({
            "ok": false,
            "error": "could not launch or resolve app: Ghost",
        })
    );
}

#[test]
fn rt25_wait_for_window_and_result_fields() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    apps.expect_launch_app()
        .with(
            mockall::predicate::eq("Safari"),
            mockall::predicate::eq(Duration::from_secs(2)),
        )
        .times(1)
        .returning(|_, _| Ok(Some(42)));
    apps.expect_frontmost_pid().times(2).returning(|| Some(42));
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0)]));
    let args = Args {
        app: "Safari".to_owned(),
        wait_for_window: true,
        timeout_ms: 5_000,
    };

    // Act
    let result = run(&apps, &MockClock::new(), |_| {}, &args);

    // Assert
    assert_eq!(
        result,
        LaunchResult {
            ok: true,
            message: Some("launched Safari".to_owned()),
            used_backend: Some("launch_services".to_owned()),
            foreground_changed: Some(false),
            window_ready: Some(true),
            window_id: Some(7),
            reused_existing: Some(false),
            error: None,
        }
    );
}

#[test]
fn test_launch_app_wait_for_window_timeout_stays_ok_with_ready_false() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    apps.expect_launch_app()
        .with(
            mockall::predicate::eq("Safari"),
            mockall::predicate::eq(Duration::from_secs(2)),
        )
        .times(1)
        .returning(|_, _| Ok(Some(42)));
    apps.expect_frontmost_pid().times(2).returning(|| Some(42));
    apps.expect_windows().times(1).returning(|| Ok(Vec::new()));
    let args = Args {
        app: "Safari".to_owned(),
        wait_for_window: true,
        timeout_ms: 0,
    };

    // Act
    let result = run(&apps, &MockClock::new(), |_| {}, &args);

    // Assert
    assert_eq!(
        result,
        LaunchResult {
            ok: true,
            message: Some("launched Safari".to_owned()),
            used_backend: Some("launch_services".to_owned()),
            foreground_changed: Some(false),
            window_ready: Some(false),
            window_id: None,
            reused_existing: Some(false),
            error: None,
        }
    );
}

#[test]
fn test_launch_app_wait_for_window_reused_existing_marks_true() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Safari", "com.apple.Safari", 42)]));
    apps.expect_frontmost_pid().times(2).returning(|| Some(42));
    apps.expect_launch_app().times(0);
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0), window(8, 42, 100)]));
    let args = Args {
        app: "Safari".to_owned(),
        wait_for_window: true,
        timeout_ms: 5_000,
    };

    // Act
    let result = run(&apps, &MockClock::new(), |_| {}, &args);

    // Assert
    assert_eq!(
        (
            result.ok,
            result.window_ready,
            result.window_id,
            result.reused_existing,
        ),
        (true, Some(true), Some(7), Some(true))
    );
}

#[test]
fn test_launch_app_wait_for_window_ignores_non_matching_pid_and_layer() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    apps.expect_launch_app()
        .with(
            mockall::predicate::eq("Safari"),
            mockall::predicate::eq(Duration::from_secs(2)),
        )
        .times(1)
        .returning(|_, _| Ok(Some(42)));
    apps.expect_frontmost_pid().times(2).returning(|| Some(42));
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 99, 0), window(8, 42, 5)]));
    let args = Args {
        app: "Safari".to_owned(),
        wait_for_window: true,
        timeout_ms: 0,
    };

    // Act
    let result = run(&apps, &MockClock::new(), |_| {}, &args);

    // Assert
    assert_eq!(
        (result.ok, result.window_ready, result.window_id),
        (true, Some(false), None)
    );
}

#[test]
fn test_launch_app_timeout_ms_clamps_to_schema_bounds() {
    assert_eq!(
        (
            clamped_timeout_ms(i64::MIN),
            clamped_timeout_ms(-1),
            clamped_timeout_ms(0),
            clamped_timeout_ms(5_000),
            clamped_timeout_ms(10_000),
            clamped_timeout_ms(i64::MAX),
        ),
        (0, 0, 0, 5_000, 10_000, 10_000)
    );
    assert_eq!(POLL_INTERVAL_MS, 50);
}

#[test]
fn test_launch_app_wait_helper_polls_until_window_appears() {
    // Arrange
    let now = std::cell::Cell::new(0_u64);
    let sleeps = std::cell::RefCell::new(Vec::new());
    let polls = std::cell::Cell::new(0_usize);

    // Act
    let result = wait_for_primary_window_with(
        42,
        100,
        30,
        || {
            let poll = polls.get();
            polls.set(poll + 1);
            poll_window(poll)
        },
        || now.get(),
        |wait| {
            sleeps.borrow_mut().push(wait);
            now.set(now.get() + wait);
        },
    );

    // Assert
    assert_eq!(result, Some(7));
    assert_eq!(*sleeps.borrow(), vec![30, 30, 30]);
}

#[test]
fn test_launch_app_wait_helper_times_out_without_a_window() {
    // Arrange
    let now = std::cell::Cell::new(0_u64);
    let sleeps = std::cell::RefCell::new(Vec::new());

    // Act
    let result = wait_for_primary_window_with(
        42,
        100,
        60,
        Vec::new,
        || now.get(),
        |wait| {
            sleeps.borrow_mut().push(wait);
            now.set(now.get() + wait);
        },
    );

    // Assert
    assert_eq!(result, None);
    assert_eq!(*sleeps.borrow(), vec![60, 40]);
}

#[test]
fn test_launch_app_wait_helper_zero_timeout_checks_once_without_sleeping() {
    // Arrange
    let sleeps = std::cell::RefCell::new(Vec::new());
    let polls = std::cell::Cell::new(0_usize);

    // Act
    let result = wait_for_primary_window_with(
        42,
        0,
        50,
        || {
            polls.set(polls.get() + 1);
            Vec::new()
        },
        || 0,
        |wait| sleeps.borrow_mut().push(wait),
    );

    // Assert
    assert_eq!((result, polls.get()), (None, 1));
    assert!(sleeps.borrow().is_empty());
}

#[test]
fn test_launch_app_wait_helper_zero_poll_interval_is_clamped_to_one_ms() {
    // Arrange
    let now = std::cell::Cell::new(0_u64);
    let sleeps = std::cell::RefCell::new(Vec::new());

    // Act
    let result = wait_for_primary_window_with(
        42,
        2,
        0,
        Vec::new,
        || now.get(),
        |wait| {
            sleeps.borrow_mut().push(wait);
            now.set(now.get() + wait);
        },
    );

    // Assert
    assert_eq!(result, None);
    assert_eq!(*sleeps.borrow(), vec![1, 1]);
}

#[test]
fn test_launch_app_result_into_value_includes_optional_readiness_fields() {
    let result = crate::tools::launch_app::Result {
        ok: true,
        message: Some("launched Ada".to_owned()),
        used_backend: Some("launch_services".to_owned()),
        foreground_changed: Some(false),
        window_ready: Some(true),
        window_id: Some(7),
        reused_existing: Some(false),
        error: None,
    };

    let value = result.into_value();

    assert_eq!(value["window_ready"], serde_json::json!(true));
    assert_eq!(value["window_id"], serde_json::json!(7));
    assert_eq!(value["reused_existing"], serde_json::json!(false));
    assert!(value.get("error").is_none());
}

#[test]
fn test_launch_app_wait_for_primary_window_treats_window_list_error_as_empty() {
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Err(PlatformError::Denied));
    let clock = MockClock::new();

    let result = super::wait_for_primary_window(&apps, &clock, |_| {}, 42, 0);

    assert_eq!(result, None);
}

#[test]
fn test_launch_app_wait_loop_uses_injected_clock_and_sleep_with_empty_windows() {
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(2)
        .returning(|| Err(PlatformError::Denied));
    let mut clock = MockClock::new();
    clock.expect_now().times(3).returning(clock_sequence(vec![
        Duration::from_millis(0),
        Duration::from_millis(0),
        Duration::from_millis(1),
    ]));
    let sleeps = std::cell::RefCell::new(Vec::new());

    let result =
        super::wait_for_primary_window(&apps, &clock, |wait| sleeps.borrow_mut().push(wait), 42, 1);

    assert_eq!(result, None);
    assert_eq!(*sleeps.borrow(), vec![Duration::from_millis(1)]);
}

#[test]
fn test_launch_app_wait_bound_uses_injected_clock_deadline() {
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Err(PlatformError::Denied));
    let mut clock = MockClock::new();
    clock.expect_now().times(2).returning(clock_sequence(vec![
        Duration::from_millis(1_000),
        Duration::from_millis(1_050),
    ]));
    let sleeps = std::cell::RefCell::new(Vec::new());

    let result = super::wait_for_primary_window(
        &apps,
        &clock,
        |wait| sleeps.borrow_mut().push(wait),
        42,
        50,
    );

    assert_eq!(result, None);
    assert!(sleeps.borrow().is_empty());
}

#[test]
fn test_launch_app_wait_bound_saturates_non_representable_clock() {
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Err(PlatformError::Denied));
    let mut clock = MockClock::new();
    clock.expect_now().times(2).return_const(Duration::MAX);
    let sleeps = std::cell::RefCell::new(Vec::new());

    let result =
        super::wait_for_primary_window(&apps, &clock, |wait| sleeps.borrow_mut().push(wait), 42, 1);

    assert_eq!(result, None);
    assert!(sleeps.borrow().is_empty());
}

#[test]
fn test_launch_app_run_wait_for_window_uses_injected_clock_and_sleep() {
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    apps.expect_launch_app()
        .with(
            mockall::predicate::eq("Safari"),
            mockall::predicate::eq(Duration::from_secs(2)),
        )
        .times(1)
        .returning(|_, _| Ok(Some(42)));
    apps.expect_frontmost_pid().times(2).returning(|| Some(42));
    apps.expect_windows().times(2).returning(|| Ok(Vec::new()));
    let mut clock = MockClock::new();
    clock.expect_now().times(3).returning(clock_sequence(vec![
        Duration::from_millis(0),
        Duration::from_millis(0),
        Duration::from_millis(1),
    ]));
    let sleeps = std::cell::RefCell::new(Vec::new());
    let args = Args {
        app: "Safari".to_owned(),
        wait_for_window: true,
        timeout_ms: 1,
    };

    let result = run(&apps, &clock, |wait| sleeps.borrow_mut().push(wait), &args);

    assert_eq!(
        (
            result.window_ready,
            result.window_id,
            sleeps.borrow().clone(),
        ),
        (Some(false), None, vec![Duration::from_millis(1)])
    );
}

#[test]
fn test_launch_app_run_reports_a_launch_error() {
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    apps.expect_frontmost_pid().times(1).returning(|| None);
    apps.expect_launch_app()
        .with(
            mockall::predicate::eq("Safari"),
            mockall::predicate::eq(Duration::from_secs(2)),
        )
        .times(1)
        .returning(|_, _| Err(PlatformError::Denied));
    let args = Args {
        app: "Safari".to_owned(),
        wait_for_window: false,
        timeout_ms: 0,
    };

    let result = run(&apps, &MockClock::new(), |_| {}, &args);

    assert_eq!(
        result,
        LaunchResult::failure("could not launch or resolve app: Safari")
    );
}

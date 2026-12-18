// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the shared input loop cancellation poll.

use std::collections::VecDeque;
use std::time::Duration;

use mockall::predicate::eq;

use crate::clock::MockClock;
use crate::platform::{InputEvent, MockEventBoundary, PlatformError};

use super::{Cancellation, LoopContext, StopReason, poll_stop, post_events_until_stopped};

const TARGET_PID: i32 = 42;

fn clock_sequence(values: Vec<Duration>) -> impl FnMut() -> Duration {
    let mut values: VecDeque<Duration> = values.into();
    move || values.pop_front().unwrap_or(Duration::MAX)
}

#[test]
fn test_input_poll_cancel_wins_over_deadline() {
    // Arrange
    let cancel = Cancellation::new();
    cancel.cancel();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);

    // Act
    let stop = poll_stop(&cancel, &clock, Some(Duration::ZERO));

    // Assert
    assert_eq!(stop, Some(StopReason::Cancelled));
}

#[test]
fn test_input_poll_before_deadline_returns_none() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(5));

    // Act
    let stop = poll_stop(&cancel, &clock, Some(Duration::from_secs(10)));

    // Assert
    assert_eq!(stop, None);
}

#[test]
fn test_input_poll_at_deadline_returns_deadline() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(10));

    // Act
    let stop = poll_stop(&cancel, &clock, Some(Duration::from_secs(10)));

    // Assert
    assert_eq!(stop, Some(StopReason::Deadline));
}

#[test]
fn test_input_poll_without_deadline_does_not_read_clock() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);

    // Act
    let stop = poll_stop(&cancel, &clock, None);

    // Assert
    assert_eq!(stop, None);
}

#[test]
fn test_input_cancellation_stops_loop_and_posts_nothing() {
    // Arrange
    let cancel = Cancellation::new();
    let cancel_after_first = cancel.clone();
    let first = InputEvent::Key { code: 1 };
    let second = InputEvent::Key { code: 2 };
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid()
        .with(eq(TARGET_PID), eq(first))
        .times(1)
        .returning(move |_, _| {
            cancel_after_first.cancel();
            Ok(())
        });
    boundary
        .expect_post_to_pid()
        .with(eq(TARGET_PID), eq(second))
        .times(0)
        .returning(|_, _| Ok(()));
    boundary
        .expect_post_global()
        .with(eq(first))
        .times(0)
        .returning(|_| Ok(()));
    boundary
        .expect_post_global()
        .with(eq(second))
        .times(0)
        .returning(|_| Ok(()));
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let context = LoopContext {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
        pid: TARGET_PID,
    };

    // Act
    let outcome = post_events_until_stopped(&boundary, &context, &[first, second]);

    // Assert
    assert_eq!(outcome, Ok((1, Some(StopReason::Cancelled))));
}

#[test]
fn test_input_cancellation_set_before_loop_posts_nothing() {
    // Arrange
    let cancel = Cancellation::new();
    cancel.cancel();
    let event = InputEvent::Click { x: 1, y: 2 };
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid()
        .with(eq(TARGET_PID), eq(event))
        .times(0)
        .returning(|_, _| Ok(()));
    boundary
        .expect_post_global()
        .with(eq(event))
        .times(0)
        .returning(|_| Ok(()));
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let context = LoopContext {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
        pid: TARGET_PID,
    };

    // Act
    let outcome = post_events_until_stopped(&boundary, &context, &[event]);

    // Assert
    assert_eq!(outcome, Ok((0, Some(StopReason::Cancelled))));
}

#[test]
fn test_input_loop_without_cancel_posts_every_event() {
    // Arrange
    let cancel = Cancellation::new();
    let first = InputEvent::Key { code: 1 };
    let second = InputEvent::Click { x: 4, y: 5 };
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid()
        .with(eq(TARGET_PID), eq(first))
        .times(1)
        .returning(|_, _| Ok(()));
    boundary
        .expect_post_to_pid()
        .with(eq(TARGET_PID), eq(second))
        .times(1)
        .returning(|_, _| Ok(()));
    boundary
        .expect_post_global()
        .with(eq(first))
        .times(0)
        .returning(|_| Ok(()));
    boundary
        .expect_post_global()
        .with(eq(second))
        .times(0)
        .returning(|_| Ok(()));
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let context = LoopContext {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
        pid: TARGET_PID,
    };

    // Act
    let outcome = post_events_until_stopped(&boundary, &context, &[first, second]);

    // Assert
    assert_eq!(outcome, Ok((2, None)));
}

#[test]
fn test_input_loop_platform_error_stops_at_failed_event() {
    // Arrange
    let cancel = Cancellation::new();
    let event = InputEvent::Key { code: 3 };
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid()
        .with(eq(TARGET_PID), eq(event))
        .times(1)
        .returning(|_, _| Err(PlatformError::Denied));
    boundary
        .expect_post_global()
        .with(eq(event))
        .times(0)
        .returning(|_| Ok(()));
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let context = LoopContext {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
        pid: TARGET_PID,
    };

    // Act
    let outcome = post_events_until_stopped(&boundary, &context, &[event]);

    // Assert
    assert_eq!(outcome, Err(PlatformError::Denied));
}

#[test]
fn test_input_loop_deadline_stops_before_posting_remaining_events() {
    // Arrange
    let cancel = Cancellation::new();
    let first = InputEvent::Key { code: 1 };
    let second = InputEvent::Key { code: 2 };
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid()
        .with(eq(TARGET_PID), eq(first))
        .times(1)
        .returning(|_, _| Ok(()));
    boundary
        .expect_post_to_pid()
        .with(eq(TARGET_PID), eq(second))
        .times(0)
        .returning(|_, _| Ok(()));
    boundary
        .expect_post_global()
        .with(eq(first))
        .times(0)
        .returning(|_| Ok(()));
    boundary
        .expect_post_global()
        .with(eq(second))
        .times(0)
        .returning(|_| Ok(()));
    let mut clock = MockClock::new();
    clock.expect_now().times(2).returning(clock_sequence(vec![
        Duration::from_secs(1),
        Duration::from_secs(10),
    ]));
    let context = LoopContext {
        cancel: &cancel,
        clock: &clock,
        deadline: Some(Duration::from_secs(10)),
        pid: TARGET_PID,
    };

    // Act
    let outcome = post_events_until_stopped(&boundary, &context, &[first, second]);

    // Assert
    assert_eq!(outcome, Ok((1, Some(StopReason::Deadline))));
}

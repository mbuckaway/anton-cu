// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the recording time limit (RT83).

use std::time::Duration;

use super::{DEFAULT_RECORDING_LIMIT, DEFAULT_RECORDING_LIMIT_SECS, EndReason, RecordingTimeLimit};

#[test]
fn test_limit_new_and_limit_return_configured_duration() {
    // Arrange
    let limit = RecordingTimeLimit::new(Duration::from_secs(60));

    // Act
    let actual = limit.limit();

    // Assert
    assert_eq!(actual, Duration::from_secs(60));
}

#[test]
fn test_limit_default_is_1800_seconds() {
    // Act
    let seconds = DEFAULT_RECORDING_LIMIT_SECS;
    let duration = DEFAULT_RECORDING_LIMIT;

    // Assert
    assert_eq!(seconds, 1800);
    assert_eq!(duration, Duration::from_secs(1800));
}

#[test]
fn test_limit_check_before_limit_returns_none() {
    // Arrange
    let mut limit = RecordingTimeLimit::new(Duration::from_secs(1800));

    // Act
    let result = limit.check(Duration::from_secs(10), Duration::from_secs(1809));

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_limit_check_at_exact_limit_returns_max_duration() {
    // Arrange
    let mut limit = RecordingTimeLimit::new(Duration::from_secs(1800));

    // Act
    let result = limit.check(Duration::from_secs(10), Duration::from_secs(1810));

    // Assert
    assert_eq!(result, Some(EndReason::MaxDuration));
}

#[test]
fn test_limit_check_after_limit_returns_max_duration() {
    // Arrange
    let mut limit = RecordingTimeLimit::new(Duration::from_secs(60));

    // Act
    let result = limit.check(Duration::from_secs(10), Duration::from_secs(100));

    // Assert
    assert_eq!(result, Some(EndReason::MaxDuration));
}

#[test]
fn test_limit_check_fires_once() {
    // Arrange
    let mut limit = RecordingTimeLimit::new(Duration::from_secs(1800));

    // Act
    let first = limit.check(Duration::ZERO, Duration::from_secs(1800));
    let second = limit.check(Duration::ZERO, Duration::from_secs(1900));
    let third = limit.check(Duration::ZERO, Duration::from_secs(3600));

    // Assert
    assert_eq!(first, Some(EndReason::MaxDuration));
    assert_eq!(second, None);
    assert_eq!(third, None);
}

#[test]
fn test_limit_check_clock_before_start_returns_none() {
    // Arrange
    let mut limit = RecordingTimeLimit::new(Duration::from_secs(1));

    // Act
    let result = limit.check(Duration::from_secs(10), Duration::from_secs(5));

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_limit_check_zero_limit_fires_at_start() {
    // Arrange
    let mut limit = RecordingTimeLimit::new(Duration::ZERO);

    // Act
    let result = limit.check(Duration::from_secs(7), Duration::from_secs(7));

    // Assert
    assert_eq!(result, Some(EndReason::MaxDuration));
}

#[test]
fn test_limit_max_duration_raw_value_is_recovered_literal() {
    // Act
    let raw = EndReason::MaxDuration.as_str();

    // Assert
    assert_eq!(raw, "max_duration");
}

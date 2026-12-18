// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the pid-scoped click delivery helper.

use std::cell::Cell;

use cu_core::platform::PlatformError;

use crate::input::post::{EventSpec, PostError};

use super::{CLICK_STATE_SINGLE, click_spec, deliver_click, deliver_click_with};

#[test]
fn test_click_deliver_spec_builds_one_left_click_spec() {
    // Arrange / Act
    let spec = click_spec(12.5, -3.25, CLICK_STATE_SINGLE);

    // Assert
    assert_eq!(CLICK_STATE_SINGLE, 1);
    assert_eq!(
        spec,
        EventSpec::Click {
            x: 12.5,
            y: -3.25,
            click_state: 1,
        }
    );
}

#[test]
fn test_click_deliver_with_posts_one_spec_to_the_target_pid() {
    // Arrange
    let spec = click_spec(10.0, 20.0, CLICK_STATE_SINGLE);
    let seen = Cell::new(None);

    // Act
    let result = deliver_click_with(42, &spec, |pid, posted| {
        seen.set(Some((pid, *posted)));
        Ok(())
    });

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(seen.get(), Some((42, spec)));
}

#[test]
fn test_click_deliver_with_rejects_non_positive_pid_without_posting() {
    // Arrange
    let spec = click_spec(10.0, 20.0, CLICK_STATE_SINGLE);
    let called = Cell::new(false);

    // Act
    let zero = deliver_click_with(0, &spec, |_, _| {
        called.set(true);
        Ok(())
    });
    let negative = deliver_click_with(-5, &spec, |_, _| {
        called.set(true);
        Ok(())
    });

    // Assert
    assert_eq!(zero, Err(PlatformError::Denied));
    assert_eq!(negative, Err(PlatformError::Denied));
    assert!(!called.get());
}

#[test]
fn test_click_deliver_with_maps_event_creation_failure() {
    // Arrange
    let spec = click_spec(10.0, 20.0, CLICK_STATE_SINGLE);

    // Act
    let result = deliver_click_with(42, &spec, |_, _| Err(PostError::EventCreationFailed));

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
}

#[test]
fn test_click_deliver_public_helper_rejects_non_positive_pid() {
    // Arrange / Act
    let zero = deliver_click(0, 10.0, 20.0);
    let negative = deliver_click(-1, 10.0, 20.0);

    // Assert
    assert_eq!(zero, Err(PlatformError::Denied));
    assert_eq!(negative, Err(PlatformError::Denied));
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for pid-scoped event construction and delivery.

use std::cell::{Cell, RefCell};

use cu_core::platform::{EventBoundary, InputEvent, PlatformError};

use super::{
    CLICK_STATE_SINGLE, EventSpec, KEY_FLAGS_NONE, MacInput, PostError, deliver_with, event_spec,
};

#[test]
fn test_post_event_spec_maps_key_to_key_down_with_no_flags() {
    // Arrange
    let event = InputEvent::Key { code: 0 };

    // Act
    let spec = event_spec(&event);

    // Assert
    assert_eq!(
        spec,
        EventSpec::Key {
            code: 0,
            key_down: true,
            flags: KEY_FLAGS_NONE,
        }
    );
}

#[test]
fn test_post_event_spec_maps_max_key_code() {
    // Arrange
    let event = InputEvent::Key { code: u16::MAX };

    // Act
    let spec = event_spec(&event);

    // Assert
    assert_eq!(
        spec,
        EventSpec::Key {
            code: u16::MAX,
            key_down: true,
            flags: KEY_FLAGS_NONE,
        }
    );
}

#[test]
fn test_post_event_spec_maps_click_to_left_mouse_down() {
    // Arrange
    let event = InputEvent::Click { x: -3, y: 7 };

    // Act
    let spec = event_spec(&event);

    // Assert
    assert_eq!(
        spec,
        EventSpec::Click {
            x: -3.0,
            y: 7.0,
            click_state: CLICK_STATE_SINGLE,
        }
    );
}

#[test]
fn test_post_deliver_with_key_posts_one_key_spec_to_pid() {
    // Arrange
    let event = InputEvent::Key { code: 36 };
    let seen = RefCell::new(None);

    // Act
    let result = deliver_with(42, &event, |pid, spec| {
        *seen.borrow_mut() = Some((pid, *spec));
        Ok(())
    });

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        seen.into_inner(),
        Some((
            42,
            EventSpec::Key {
                code: 36,
                key_down: true,
                flags: 0,
            },
        ))
    );
}

#[test]
fn test_post_deliver_with_click_posts_one_click_spec_to_pid() {
    // Arrange
    let event = InputEvent::Click { x: 10, y: 20 };
    let seen = RefCell::new(None);

    // Act
    let result = deliver_with(7, &event, |pid, spec| {
        *seen.borrow_mut() = Some((pid, *spec));
        Ok(())
    });

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        seen.into_inner(),
        Some((
            7,
            EventSpec::Click {
                x: 10.0,
                y: 20.0,
                click_state: 1,
            },
        ))
    );
}

#[test]
fn test_post_deliver_with_zero_pid_returns_denied_without_posting() {
    // Arrange
    let event = InputEvent::Key { code: 36 };
    let posted = Cell::new(false);

    // Act
    let result = deliver_with(0, &event, |_, _| {
        posted.set(true);
        Ok(())
    });

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
    assert!(!posted.get());
}

#[test]
fn test_post_deliver_with_negative_pid_returns_denied_without_posting() {
    // Arrange
    let event = InputEvent::Key { code: 36 };
    let posted = Cell::new(false);

    // Act
    let result = deliver_with(-1, &event, |_, _| {
        posted.set(true);
        Ok(())
    });

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
    assert!(!posted.get());
}

#[test]
fn test_post_deliver_with_transport_failure_maps_to_unavailable() {
    // Arrange
    let event = InputEvent::Key { code: 36 };

    // Act
    let result = deliver_with(42, &event, |_, _| Err(PostError::EventCreationFailed));

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
}

#[test]
fn test_post_error_display_returns_event_creation_message() {
    // Act
    let message = PostError::EventCreationFailed.to_string();

    // Assert
    assert_eq!(message, "event creation failed");
}

#[test]
fn test_post_error_converts_to_platform_unavailable() {
    // Act
    let error: PlatformError = PostError::EventCreationFailed.into();

    // Assert
    assert_eq!(error, PlatformError::Unavailable);
}

#[test]
fn test_post_mac_input_post_global_is_denied() {
    // Arrange
    let input = MacInput::new();
    let event = InputEvent::Key { code: 36 };

    // Act
    let result = input.post_global(&event);

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
}

#[test]
fn test_post_mac_input_post_to_pid_refuses_zero_pid() {
    // Arrange
    let input = MacInput::new();
    let event = InputEvent::Key { code: 36 };

    // Act
    let result = input.post_to_pid(0, &event);

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
}

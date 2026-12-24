// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for pid-scoped event construction and delivery.

use std::cell::{Cell, RefCell};

use cu_core::platform::{EventBoundary, InputEvent, PlatformError};
use cu_core::tools::click::Button;

use super::{
    EventSpec, KEY_FLAGS_NONE, MacInput, PostError, deliver_events_with, deliver_skylight_with,
    event_specs,
};
use crate::input::click_deliver::CLICK_STATE_SINGLE;

fn deliver_with(
    pid: i32,
    event: &InputEvent,
    post: impl FnMut(i32, &EventSpec) -> Result<(), PostError>,
) -> Result<(), PlatformError> {
    deliver_events_with(pid, event, post, |_| {})
}

#[test]
fn test_post_event_specs_map_key_to_key_down_then_key_up() {
    // Arrange
    let event = InputEvent::Key { code: 0 };

    // Act
    let specs = event_specs(&event);

    // Assert
    assert_eq!(
        specs,
        vec![
            EventSpec::Key {
                code: 0,
                key_down: true,
                flags: KEY_FLAGS_NONE,
            },
            EventSpec::Key {
                code: 0,
                key_down: false,
                flags: KEY_FLAGS_NONE,
            },
        ]
    );
}

#[test]
fn test_post_event_specs_map_max_key_code() {
    // Arrange
    let event = InputEvent::Key { code: u16::MAX };

    // Act
    let specs = event_specs(&event);

    // Assert
    assert_eq!(
        specs,
        vec![
            EventSpec::Key {
                code: u16::MAX,
                key_down: true,
                flags: KEY_FLAGS_NONE,
            },
            EventSpec::Key {
                code: u16::MAX,
                key_down: false,
                flags: KEY_FLAGS_NONE,
            },
        ]
    );
}

#[test]
fn test_post_event_specs_map_click_to_left_down_then_up() {
    // Arrange
    let event = InputEvent::click(-3, 7);

    // Act
    let specs = event_specs(&event);

    // Assert
    assert_eq!(
        specs,
        vec![
            EventSpec::Click {
                x: -3.0,
                y: 7.0,
                button: Button::Left,
                click_state: CLICK_STATE_SINGLE,
                mouse_down: true,
            },
            EventSpec::Click {
                x: -3.0,
                y: 7.0,
                button: Button::Left,
                click_state: CLICK_STATE_SINGLE,
                mouse_down: false,
            },
        ]
    );
}

#[test]
fn test_post_event_specs_honor_full_click_arguments() {
    // Arrange
    let event = InputEvent::Click {
        x: 10,
        y: 20,
        count: 3,
        button: Button::Right,
        hold_ms: 80,
        hover_ms: Some(25),
    };

    // Act
    let specs = event_specs(&event);

    // Assert
    assert_eq!(
        specs,
        vec![
            EventSpec::Click {
                x: 10.0,
                y: 20.0,
                button: Button::Right,
                click_state: 1,
                mouse_down: true,
            },
            EventSpec::Click {
                x: 10.0,
                y: 20.0,
                button: Button::Right,
                click_state: 1,
                mouse_down: false,
            },
            EventSpec::Click {
                x: 10.0,
                y: 20.0,
                button: Button::Right,
                click_state: 2,
                mouse_down: true,
            },
            EventSpec::Click {
                x: 10.0,
                y: 20.0,
                button: Button::Right,
                click_state: 2,
                mouse_down: false,
            },
            EventSpec::Click {
                x: 10.0,
                y: 20.0,
                button: Button::Right,
                click_state: 3,
                mouse_down: true,
            },
            EventSpec::Click {
                x: 10.0,
                y: 20.0,
                button: Button::Right,
                click_state: 3,
                mouse_down: false,
            },
        ]
    );
}

#[test]
fn test_post_event_specs_clamp_zero_click_count_to_one_pair() {
    // Arrange
    let event = InputEvent::Click {
        x: 4,
        y: 5,
        count: 0,
        button: Button::Left,
        hold_ms: 0,
        hover_ms: None,
    };

    // Act
    let specs = event_specs(&event);

    // Assert
    assert_eq!(
        specs,
        vec![
            EventSpec::Click {
                x: 4.0,
                y: 5.0,
                button: Button::Left,
                click_state: 1,
                mouse_down: true,
            },
            EventSpec::Click {
                x: 4.0,
                y: 5.0,
                button: Button::Left,
                click_state: 1,
                mouse_down: false,
            },
        ]
    );
}

#[test]
fn test_post_deliver_with_key_posts_two_ordered_specs_to_pid() {
    // Arrange
    let event = InputEvent::Key { code: 36 };
    let seen = RefCell::new(Vec::new());

    // Act
    let result = deliver_with(42, &event, |pid, spec| {
        seen.borrow_mut().push((pid, *spec));
        Ok(())
    });

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        seen.into_inner(),
        vec![
            (
                42,
                EventSpec::Key {
                    code: 36,
                    key_down: true,
                    flags: 0,
                },
            ),
            (
                42,
                EventSpec::Key {
                    code: 36,
                    key_down: false,
                    flags: 0,
                },
            ),
        ]
    );
}

#[test]
fn test_post_deliver_with_click_posts_down_then_up_to_pid() {
    // Arrange
    let event = InputEvent::click(10, 20);
    let seen = RefCell::new(Vec::new());

    // Act
    let result = deliver_with(7, &event, |pid, spec| {
        seen.borrow_mut().push((pid, *spec));
        Ok(())
    });

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        seen.into_inner(),
        vec![
            (
                7,
                EventSpec::Click {
                    x: 10.0,
                    y: 20.0,
                    button: Button::Left,
                    click_state: 1,
                    mouse_down: true,
                },
            ),
            (
                7,
                EventSpec::Click {
                    x: 10.0,
                    y: 20.0,
                    button: Button::Left,
                    click_state: 1,
                    mouse_down: false,
                },
            ),
        ]
    );
}

#[test]
fn test_post_deliver_events_with_honors_hover_and_hold_delays() {
    // Arrange
    let event = InputEvent::Click {
        x: 1,
        y: 2,
        count: 2,
        button: Button::Left,
        hold_ms: 40,
        hover_ms: Some(15),
    };
    let timeline = RefCell::new(Vec::new());

    // Act
    let result = deliver_events_with(
        7,
        &event,
        |_pid, spec| {
            let (mouse_down, click_state) = match spec {
                EventSpec::Click {
                    click_state,
                    mouse_down,
                    ..
                } => (*mouse_down, *click_state),
                EventSpec::Drag { click_state, .. } => (true, *click_state),
                EventSpec::Key { .. } => (false, 0),
            };
            timeline
                .borrow_mut()
                .push(format!("post down={mouse_down} state={click_state}"));
            Ok(())
        },
        |delay| {
            timeline
                .borrow_mut()
                .push(format!("sleep {}", delay.as_millis()))
        },
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        timeline.into_inner(),
        vec![
            "sleep 15".to_owned(),
            "post down=true state=1".to_owned(),
            "post down=false state=1".to_owned(),
            "sleep 40".to_owned(),
            "post down=true state=2".to_owned(),
            "post down=false state=2".to_owned(),
        ]
    );
}

#[test]
fn test_post_deliver_events_with_ignores_absent_or_zero_click_delays() {
    // Arrange
    let event = InputEvent::Click {
        x: 1,
        y: 2,
        count: 1,
        button: Button::Left,
        hold_ms: 0,
        hover_ms: None,
    };
    let sleeps = Cell::new(0_u32);
    let posts = Cell::new(0_u32);

    // Act
    let result = deliver_events_with(
        7,
        &event,
        |_, _| {
            posts.set(posts.get() + 1);
            Ok(())
        },
        |_| sleeps.set(sleeps.get() + 1),
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!((posts.get(), sleeps.get()), (2, 0));
}

#[test]
fn test_post_deliver_events_with_key_never_sleeps() {
    // Arrange
    let event = InputEvent::Key { code: 36 };
    let sleeps = Cell::new(0_u32);
    let posts = Cell::new(0_u32);

    // Act
    let result = deliver_events_with(
        7,
        &event,
        |_, _| {
            posts.set(posts.get() + 1);
            Ok(())
        },
        |_| sleeps.set(sleeps.get() + 1),
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!((posts.get(), sleeps.get()), (2, 0));
}

#[test]
fn test_post_deliver_events_with_click_stops_after_first_transport_failure() {
    // Arrange
    let event = InputEvent::Click {
        x: 1,
        y: 2,
        count: 2,
        button: Button::Left,
        hold_ms: 40,
        hover_ms: None,
    };
    let sleeps = Cell::new(0_u32);
    let posts = Cell::new(0_u32);

    // Act
    let result = deliver_events_with(
        7,
        &event,
        |_, _| {
            posts.set(posts.get() + 1);
            Err(PostError::EventCreationFailed)
        },
        |_| sleeps.set(sleeps.get() + 1),
    );

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    assert_eq!((posts.get(), sleeps.get()), (1, 0));
}

#[test]
fn test_post_deliver_with_stops_after_first_transport_failure() {
    // Arrange
    let event = InputEvent::Key { code: 36 };
    let posts = Cell::new(0_u32);

    // Act
    let result = deliver_with(42, &event, |_, _| {
        posts.set(posts.get() + 1);
        Err(PostError::EventCreationFailed)
    });

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    assert_eq!(posts.get(), 1);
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
fn test_post_deliver_skylight_rejects_non_positive_pid() {
    // Arrange
    let event = InputEvent::Key { code: 36 };

    // Act
    let zero = deliver_skylight_with(0, &event, None);
    let negative = deliver_skylight_with(-1, &event, Some("0"));

    // Assert
    assert_eq!(zero, Err(PlatformError::Denied));
    assert_eq!(negative, Err(PlatformError::Denied));
}

#[test]
fn test_post_deliver_skylight_missing_bundle_returns_unavailable() {
    // Arrange
    let event = InputEvent::click(1, 2);

    // Act
    let disabled = deliver_skylight_with(42, &event, Some("0"));
    let missing_signer = deliver_skylight_with(42, &event, None);

    // Assert
    assert_eq!(disabled, Err(PlatformError::Unavailable));
    assert_eq!(missing_signer, Err(PlatformError::Unavailable));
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

#[test]
fn test_post_mac_input_skylight_channel_refuses_zero_pid_and_unavailable() {
    // Arrange
    let input = MacInput::new();
    let event = InputEvent::Key { code: 36 };

    // Act
    let zero = input.post_to_pid_skylight(0, &event);
    let positive = input.post_to_pid_skylight(42, &event);

    // Assert
    assert_eq!(zero, Err(PlatformError::Denied));
    assert_eq!(positive, Err(PlatformError::Unavailable));
}

#[test]
fn test_post_click_specs_single_click_is_one_pair() {
    // Arrange
    let event = InputEvent::Click {
        x: 10,
        y: 20,
        count: 1,
        button: Button::Left,
        hold_ms: 90,
        hover_ms: None,
    };

    // Act
    let specs = event_specs(&event);

    // Assert
    assert_eq!(
        specs,
        vec![
            EventSpec::Click {
                x: 10.0,
                y: 20.0,
                button: Button::Left,
                click_state: CLICK_STATE_SINGLE,
                mouse_down: true,
            },
            EventSpec::Click {
                x: 10.0,
                y: 20.0,
                button: Button::Left,
                click_state: CLICK_STATE_SINGLE,
                mouse_down: false,
            },
        ]
    );
    assert_eq!(specs.len(), 2);
}

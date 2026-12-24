// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the pid-scoped click event pair builder.

use cu_core::tools::click::Button;

use crate::input::post::EventSpec;

use super::{CLICK_STATE_SINGLE, click_specs};

#[test]
fn test_click_deliver_specs_build_ordered_left_down_then_up() {
    // Arrange / Act
    let specs = click_specs(12.5, -3.25, Button::Left, CLICK_STATE_SINGLE);

    // Assert
    assert_eq!(CLICK_STATE_SINGLE, 1);
    assert_eq!(
        specs,
        [
            EventSpec::Click {
                x: 12.5,
                y: -3.25,
                button: Button::Left,
                click_state: 1,
                mouse_down: true,
            },
            EventSpec::Click {
                x: 12.5,
                y: -3.25,
                button: Button::Left,
                click_state: 1,
                mouse_down: false,
            },
        ]
    );
}

#[test]
fn test_click_deliver_specs_preserve_button_and_count() {
    // Arrange / Act
    let right = click_specs(1.0, 2.0, Button::Right, 2);
    let middle = click_specs(3.0, 4.0, Button::Middle, 3);

    // Assert
    assert_eq!(
        right.map(|spec| match spec {
            EventSpec::Click {
                button,
                click_state,
                mouse_down,
                ..
            } => (button, click_state, mouse_down),
            EventSpec::Drag { .. } | EventSpec::Key { .. } => (Button::Left, 0, false),
        }),
        [(Button::Right, 2, true), (Button::Right, 2, false)]
    );
    assert_eq!(
        middle.map(|spec| match spec {
            EventSpec::Click {
                button,
                click_state,
                mouse_down,
                ..
            } => (button, click_state, mouse_down),
            EventSpec::Drag { .. } | EventSpec::Key { .. } => (Button::Left, 0, false),
        }),
        [(Button::Middle, 3, true), (Button::Middle, 3, false)]
    );
}

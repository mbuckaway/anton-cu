// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the RT76 `RecordedEvent` skeleton.

use crate::uds::is_uuid;

use super::{
    AXPayload, EventApp, EventKind, EventSource, EventWindow, RecordedEvent, TargetIdentity,
    TextRange,
};

#[test]
fn test_event_recorded_event_new_sets_identity_and_defaults() {
    // Arrange
    let kind = EventKind::MouseDown;
    let source = EventSource::Mouse;

    // Act
    let event = RecordedEvent::new(kind, source, 42);

    // Assert
    assert!(is_uuid(&event.id));
    assert_eq!(
        (event.kind, event.source, event.timestamp_ms, event.noise),
        (EventKind::MouseDown, EventSource::Mouse, 42, false)
    );
    assert_eq!(event.target, None);
    assert_eq!(event.app, None);
    assert_eq!(event.window, None);
    assert_eq!(event.value, None);
    assert_eq!(event.key, None);
    assert_eq!(event.url, None);
    assert_eq!(event.x, None);
    assert_eq!(event.y, None);
    assert_eq!(event.ax, None);
    assert_eq!(event.mouse_button, None);
    assert_eq!(event.click_count, None);
    assert_eq!(event.keyboard_modifiers, None);
    assert_eq!(event.selected_items, None);
    assert_eq!(event.selected_range, None);
}

#[test]
fn test_event_new_ids_are_unique() {
    // Arrange
    let first = RecordedEvent::new(EventKind::KeyDown, EventSource::Keyboard, 1);

    // Act
    let second = RecordedEvent::new(EventKind::KeyUp, EventSource::Keyboard, 2);

    // Assert
    assert_ne!(first.id, second.id);
}

#[test]
fn test_event_target_identity_default_is_empty() {
    // Arrange
    let identity = TargetIdentity::default();

    // Act
    let fields = (
        identity.pid,
        identity.window_id,
        identity.ax_path,
        identity.identifier,
        identity.role,
        identity.subrole,
        identity.title,
        identity.placeholder,
        identity.frame,
        identity.web_area_url,
    );

    // Assert
    assert_eq!(
        fields,
        (None, None, None, None, None, None, None, None, None, None)
    );
}

#[test]
fn test_event_payload_types_hold_their_fields() {
    // Arrange
    let app = EventApp {
        bundle_identifier: Some("com.example.app".to_owned()),
        name: Some("Example".to_owned()),
    };
    let window = EventWindow {
        title: Some("Main".to_owned()),
        url: Some("https://example.com".to_owned()),
    };
    let payload = AXPayload {
        mode: "full".to_owned(),
        text: "AXWindow Main".to_owned(),
    };
    let range = TextRange {
        location: 1,
        length: 2,
    };

    // Act
    let values = (
        app.bundle_identifier.clone(),
        window.title.clone(),
        payload.mode.clone(),
        range.location,
    );

    // Assert
    assert_eq!(
        values,
        (
            Some("com.example.app".to_owned()),
            Some("Main".to_owned()),
            "full".to_owned(),
            1,
        )
    );
    assert_eq!(range.length, 2);
}

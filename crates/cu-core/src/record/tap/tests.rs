// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the event-tap recorder contract.

use std::sync::Arc;
use std::sync::mpsc::TryRecvError;

use super::{EventTapRecorder, RECORDED_EVENT_MASK, SyntheticEvent, TapEventType};
use crate::record::event::{EventKind, EventSource, RecordedEvent};
use crate::record::source::{EventSink, RecordingSource};

fn map_event(event_type: TapEventType, event: &SyntheticEvent) -> Option<RecordedEvent> {
    let (sink, _receiver) = EventSink::channel();
    EventTapRecorder::with_recorder_pid(sink, 4_242).map(event_type, event)
}

fn pointer_event() -> SyntheticEvent {
    SyntheticEvent {
        pid: 100,
        window_id: Some(7),
        x: Some(12.5),
        y: Some(34.5),
        click_count: Some(2),
        timestamp_ms: 500,
        ..SyntheticEvent::default()
    }
}

fn key_event() -> SyntheticEvent {
    SyntheticEvent {
        pid: 100,
        window_id: Some(7),
        key: Some("a".to_owned()),
        value: Some("A".to_owned()),
        keyboard_modifiers: Some(vec!["shift".to_owned()]),
        timestamp_ms: 600,
        ..SyntheticEvent::default()
    }
}

fn assert_mouse(mapped: Option<RecordedEvent>, kind: EventKind, button: Option<&str>) {
    let event =
        mapped.unwrap_or_else(|| RecordedEvent::new(EventKind::KeyDown, EventSource::EventTap, 0));
    assert_eq!(
        (
            event.kind,
            event.source,
            event.mouse_button.as_deref(),
            event.x,
            event.y,
            event.click_count,
            event.timestamp_ms,
            event.target.as_ref().and_then(|target| target.pid),
            event.target.as_ref().and_then(|target| target.window_id),
        ),
        (
            kind,
            EventSource::EventTap,
            button,
            Some(12.5),
            Some(34.5),
            Some(2),
            500,
            Some(100),
            Some(7),
        )
    );
}

#[test]
fn test_tap_event_type_raw_values() {
    // Arrange
    let values = [
        TapEventType::LEFT_MOUSE_DOWN.raw(),
        TapEventType::LEFT_MOUSE_UP.raw(),
        TapEventType::RIGHT_MOUSE_DOWN.raw(),
        TapEventType::RIGHT_MOUSE_UP.raw(),
        TapEventType::MOUSE_MOVED.raw(),
        TapEventType::LEFT_MOUSE_DRAGGED.raw(),
        TapEventType::RIGHT_MOUSE_DRAGGED.raw(),
        TapEventType::KEY_DOWN.raw(),
        TapEventType::KEY_UP.raw(),
        TapEventType::FLAGS_CHANGED.raw(),
        TapEventType::SCROLL_WHEEL.raw(),
        TapEventType::OTHER_MOUSE_DOWN.raw(),
        TapEventType::OTHER_MOUSE_UP.raw(),
        TapEventType::OTHER_MOUSE_DRAGGED.raw(),
    ];

    // Act
    let round_trip = TapEventType::from_raw(0x99).raw();

    // Assert
    assert_eq!(values, [1, 2, 3, 4, 5, 6, 7, 10, 11, 12, 22, 25, 26, 27]);
    assert_eq!(round_trip, 0x99);
}

#[test]
fn test_tap_recorded_event_mask_exact() {
    // Arrange
    let expected: u64 = (1 << 1)
        | (1 << 2)
        | (1 << 3)
        | (1 << 4)
        | (1 << 5)
        | (1 << 6)
        | (1 << 7)
        | (1 << 10)
        | (1 << 11)
        | (1 << 12)
        | (1 << 22)
        | (1 << 25)
        | (1 << 26)
        | (1 << 27);

    // Act
    let mask = RECORDED_EVENT_MASK;

    // Assert
    assert_eq!(mask, expected);
}

#[test]
fn test_tap_init_uses_current_process_pid() {
    // Arrange
    let (sink, _receiver) = EventSink::channel();
    let expected = i32::try_from(std::process::id()).unwrap_or(i32::MAX);

    // Act
    let recorder = EventTapRecorder::init(sink);

    // Assert
    assert_eq!(recorder.recorder_pid(), expected);
}

#[test]
fn test_tap_with_recorder_pid_sets_recorder_pid() {
    // Arrange
    let (sink, _receiver) = EventSink::channel();

    // Act
    let recorder = EventTapRecorder::with_recorder_pid(sink, 77);

    // Assert
    assert_eq!(recorder.recorder_pid(), 77);
}

#[test]
fn test_tap_recording_source_reports_active() {
    // Arrange
    let (sink, _receiver) = EventSink::channel();
    let mut recorder = EventTapRecorder::with_recorder_pid(sink, 1);

    // Act
    let started = recorder.start();
    let active = recorder.is_active();
    recorder.stop();

    // Assert
    assert_eq!(started, Ok(()));
    assert!(active);
    assert!(!recorder.is_active());
}

#[test]
fn test_tap_map_left_mouse_down() {
    // Arrange
    let event = pointer_event();

    // Act
    let mapped = map_event(TapEventType::LEFT_MOUSE_DOWN, &event);

    // Assert
    assert_mouse(mapped, EventKind::MouseClick, Some("left"));
}

#[test]
fn test_tap_map_left_mouse_up() {
    // Arrange
    let event = pointer_event();

    // Act
    let mapped = map_event(TapEventType::LEFT_MOUSE_UP, &event);

    // Assert
    assert_mouse(mapped, EventKind::MouseUp, Some("left"));
}

#[test]
fn test_tap_map_right_mouse_down() {
    // Arrange
    let event = pointer_event();

    // Act
    let mapped = map_event(TapEventType::RIGHT_MOUSE_DOWN, &event);

    // Assert
    assert_mouse(mapped, EventKind::MouseClick, Some("right"));
}

#[test]
fn test_tap_map_right_mouse_up() {
    // Arrange
    let event = pointer_event();

    // Act
    let mapped = map_event(TapEventType::RIGHT_MOUSE_UP, &event);

    // Assert
    assert_mouse(mapped, EventKind::MouseUp, Some("right"));
}

#[test]
fn test_tap_map_other_mouse_down() {
    // Arrange
    let event = pointer_event();

    // Act
    let mapped = map_event(TapEventType::OTHER_MOUSE_DOWN, &event);

    // Assert
    assert_mouse(mapped, EventKind::MouseClick, Some("other"));
}

#[test]
fn test_tap_map_other_mouse_up() {
    // Arrange
    let event = pointer_event();

    // Act
    let mapped = map_event(TapEventType::OTHER_MOUSE_UP, &event);

    // Assert
    assert_mouse(mapped, EventKind::MouseUp, Some("other"));
}

#[test]
fn test_tap_map_mouse_moved_none() {
    // Arrange
    let event = pointer_event();

    // Act
    let mapped = map_event(TapEventType::MOUSE_MOVED, &event);

    // Assert
    assert_eq!(mapped, None);
}

#[test]
fn test_tap_map_left_mouse_dragged() {
    // Arrange
    let event = pointer_event();

    // Act
    let mapped = map_event(TapEventType::LEFT_MOUSE_DRAGGED, &event);

    // Assert
    assert_mouse(mapped, EventKind::MouseDrag, Some("left"));
}

#[test]
fn test_tap_map_right_mouse_dragged() {
    // Arrange
    let event = pointer_event();

    // Act
    let mapped = map_event(TapEventType::RIGHT_MOUSE_DRAGGED, &event);

    // Assert
    assert_mouse(mapped, EventKind::MouseDrag, Some("right"));
}

#[test]
fn test_tap_map_other_mouse_dragged() {
    // Arrange
    let event = pointer_event();

    // Act
    let mapped = map_event(TapEventType::OTHER_MOUSE_DRAGGED, &event);

    // Assert
    assert_mouse(mapped, EventKind::MouseDrag, Some("other"));
}

#[test]
fn test_tap_map_scroll_wheel_none() {
    // Arrange
    let event = SyntheticEvent {
        value: Some("3".to_owned()),
        ..pointer_event()
    };

    // Act
    let mapped = map_event(TapEventType::SCROLL_WHEEL, &event);

    // Assert
    assert_eq!(mapped, None);
}

#[test]
fn test_tap_map_key_down() {
    // Arrange
    let event = key_event();

    // Act
    let mapped = map_event(TapEventType::KEY_DOWN, &event);

    // Assert
    assert_eq!(
        mapped.map(|event| (
            event.kind,
            event.source,
            event.key,
            event.value,
            event.keyboard_modifiers,
            event.timestamp_ms,
            event.target.and_then(|target| target.pid),
        )),
        Some((
            EventKind::KeyDown,
            EventSource::EventTap,
            Some("a".to_owned()),
            Some("A".to_owned()),
            Some(vec!["shift".to_owned()]),
            600,
            Some(100),
        ))
    );
}

#[test]
fn test_tap_map_key_up() {
    // Arrange
    let event = key_event();

    // Act
    let mapped = map_event(TapEventType::KEY_UP, &event);

    // Assert
    assert_eq!(
        mapped.map(|event| (event.kind, event.source)),
        Some((EventKind::KeyUp, EventSource::EventTap))
    );
}

#[test]
fn test_tap_map_flags_changed_none() {
    // Arrange
    let event = key_event();

    // Act
    let mapped = map_event(TapEventType::FLAGS_CHANGED, &event);

    // Assert
    assert_eq!(mapped, None);
}

#[test]
fn test_tap_map_noise_is_copied() {
    // Arrange
    let event = SyntheticEvent {
        noise: true,
        ..pointer_event()
    };

    // Act
    let mapped = map_event(TapEventType::LEFT_MOUSE_DOWN, &event);

    // Assert
    assert_eq!(mapped.map(|event| event.noise), Some(true));
}

#[test]
fn test_tap_map_unrecorded_type_none() {
    // Arrange
    let event = pointer_event();

    // Act
    let mapped = map_event(TapEventType::from_raw(0x99), &event);

    // Assert
    assert_eq!(mapped, None);
}

#[test]
fn test_tap_map_recorder_pid_none() {
    // Arrange
    let event = SyntheticEvent {
        pid: 4_242,
        ..pointer_event()
    };

    // Act
    let mapped = map_event(TapEventType::LEFT_MOUSE_DOWN, &event);

    // Assert
    assert_eq!(mapped, None);
}

#[test]
fn test_tap_handle_event_with_enriches_mapped_event() -> Result<(), Box<dyn std::error::Error>> {
    use crate::record::event::EventApp;

    // Arrange
    let (sink, receiver) = EventSink::channel();
    let recorder = EventTapRecorder::with_recorder_pid(sink, 4_242);
    let event = pointer_event();

    // Act
    let handled = recorder.handle_event_with(TapEventType::LEFT_MOUSE_DOWN, &event, |recorded| {
        recorded.app = Some(EventApp {
            bundle_identifier: Some("com.example.app".to_owned()),
            name: Some("Example".to_owned()),
        });
        recorded.value = Some("enriched".to_owned());
    });
    let received = receiver.recv()?;

    // Assert
    assert!(handled);
    assert_eq!(
        (
            received.kind,
            received.app.and_then(|app| app.bundle_identifier),
            received.value.as_deref(),
        ),
        (
            EventKind::MouseClick,
            Some("com.example.app".to_owned()),
            Some("enriched"),
        )
    );
    Ok(())
}

#[test]
fn test_tap_handle_event_with_skips_enrich_for_unrecorded_event() {
    use std::sync::atomic::{AtomicBool, Ordering};

    // Arrange
    let (sink, receiver) = EventSink::channel();
    let recorder = EventTapRecorder::with_recorder_pid(sink, 4_242);
    let event = pointer_event();
    let enriched = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&enriched);

    // Act
    let handled = recorder.handle_event_with(TapEventType::MOUSE_MOVED, &event, |_| {
        flag.store(true, Ordering::SeqCst);
    });

    // Assert
    assert!(!handled);
    assert!(!enriched.load(Ordering::SeqCst));
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn test_tap_handle_event_with_closed_sink_returns_false() {
    // Arrange
    let (sink, receiver) = EventSink::channel();
    drop(receiver);
    let recorder = EventTapRecorder::with_recorder_pid(sink, 4_242);
    let event = pointer_event();

    // Act
    let handled = recorder.handle_event_with(TapEventType::LEFT_MOUSE_DOWN, &event, |_| {});

    // Assert
    assert!(!handled);
}

#[test]
fn test_tap_handle_event_sends_mapped_event() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (sink, receiver) = EventSink::channel();
    let recorder = EventTapRecorder::with_recorder_pid(sink, 4_242);
    let event = pointer_event();

    // Act
    let handled = recorder.handle_event(TapEventType::LEFT_MOUSE_DOWN, &event);
    let received = receiver.recv()?;

    // Assert
    assert!(handled);
    assert_eq!(received.kind, EventKind::MouseClick);
    Ok(())
}

#[test]
fn test_tap_handle_event_unrecorded_returns_false() {
    // Arrange
    let (sink, receiver) = EventSink::channel();
    let recorder = EventTapRecorder::with_recorder_pid(sink, 4_242);
    let event = pointer_event();

    // Act
    let handled = recorder.handle_event(TapEventType::from_raw(0x99), &event);

    // Assert
    assert!(!handled);
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn test_tap_handle_event_closed_sink_returns_false() {
    // Arrange
    let (sink, receiver) = EventSink::channel();
    drop(receiver);
    let recorder = EventTapRecorder::with_recorder_pid(sink, 4_242);
    let event = pointer_event();

    // Act
    let handled = recorder.handle_event(TapEventType::LEFT_MOUSE_DOWN, &event);

    // Assert
    assert!(!handled);
}

#[test]
fn test_tap_recorder_arm_replaces_sink_and_stop_releases_it()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (old_sink, old_receiver) = EventSink::channel();
    let (new_sink, new_receiver) = EventSink::channel();
    let mut recorder = EventTapRecorder::with_recorder_pid(old_sink, 4_242);
    recorder.arm(new_sink);
    let started = recorder.start();
    let event = pointer_event();

    // Act
    let handled_after_arm = recorder.handle_event(TapEventType::LEFT_MOUSE_DOWN, &event);
    let received = new_receiver.recv()?;
    let old_empty = old_receiver.try_recv();
    recorder.stop();
    let handled_after_stop = recorder.handle_event(TapEventType::LEFT_MOUSE_DOWN, &event);

    // Assert
    assert_eq!(started, Ok(()));
    assert!(handled_after_arm);
    assert_eq!(received.kind, EventKind::MouseClick);
    assert!(matches!(old_empty, Err(TryRecvError::Disconnected)));
    assert!(!handled_after_stop);
    Ok(())
}

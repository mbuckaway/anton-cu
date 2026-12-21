// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the capture-source sink and error types.

use std::sync::mpsc;

use super::{EventSink, RecordingSource, SinkClosed, SourceError};
use crate::record::event::{EventKind, EventSource, RecordedEvent};
use crate::record::tap::{EventTapRecorder, SyntheticEvent, TapEventType};

fn sample_event() -> RecordedEvent {
    RecordedEvent::new(EventKind::KeyDown, EventSource::Keyboard, 9)
}

#[test]
fn test_source_event_sink_channel_delivers_events() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (sink, receiver) = EventSink::channel();
    let event = sample_event();

    // Act
    let sent = sink.send(event.clone());
    let received = receiver.recv()?;

    // Assert
    assert_eq!(sent, Ok(()));
    assert_eq!(received, event);
    Ok(())
}

#[test]
fn test_source_event_sink_new_wraps_a_sender() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (sender, receiver) = mpsc::channel();
    let sink = EventSink::new(sender);
    let event = sample_event();

    // Act
    let sent = sink.send(event.clone());
    let received = receiver.recv()?;

    // Assert
    assert_eq!(sent, Ok(()));
    assert_eq!(received, event);
    Ok(())
}

#[test]
fn test_source_event_sink_send_fails_when_receiver_dropped() {
    // Arrange
    let (sink, receiver) = EventSink::channel();
    drop(receiver);
    let event = sample_event();

    // Act
    let result = sink.send(event);

    // Assert
    assert_eq!(result, Err(SinkClosed));
}

#[test]
fn test_source_error_unavailable_display_and_error_trait() {
    // Arrange
    let error = SourceError::Unavailable;

    // Act
    let message = error.to_string();
    let as_error: &dyn std::error::Error = &error;

    // Assert
    assert_eq!(message, "capture source unavailable");
    assert_eq!(as_error.to_string(), "capture source unavailable");
}

#[test]
fn test_source_recording_source_trait_starts_and_stops_core_recorder() {
    // Arrange
    let (sink, _receiver) = EventSink::channel();
    let mut recorder = EventTapRecorder::with_recorder_pid(sink, 1);

    // Act
    let started = recorder.start();
    recorder.stop();

    // Assert
    assert_eq!(started, Ok(()));
}

#[test]
fn test_source_recording_source_trait_is_object_safe() {
    // Arrange
    let (sink, _receiver) = EventSink::channel();
    let mut recorder = EventTapRecorder::with_recorder_pid(sink, 1);
    let source: &mut dyn RecordingSource = &mut recorder;
    let event = SyntheticEvent {
        pid: 2,
        ..SyntheticEvent::default()
    };

    // Act
    let started = source.start();
    source.stop();
    let mapped = recorder.map(TapEventType::KEY_DOWN, &event);

    // Assert
    assert_eq!(started, Ok(()));
    assert_eq!(mapped.map(|event| event.kind), Some(EventKind::KeyDown));
}

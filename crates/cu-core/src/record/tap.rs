// SPDX-License-Identifier: LicenseRef-Proprietary

//! The global event-tap recorder contract (RT76).
//!
//! The platform adapter decodes one CoreGraphics event into a
//! [`SyntheticEvent`] and calls [`EventTapRecorder::handle_event`]. The
//! recorder drops its own process events, maps the recorded event types to a
//! [`RecordedEvent`], and pushes the result to the shared [`EventSink`]. It
//! never posts an event and never moves the cursor.

use super::event::{EventKind, EventSource, RecordedEvent, TargetIdentity};
use super::source::{EventSink, RecordingSource, SourceError};

/// Name one CoreGraphics event type by its raw `CGEventType` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TapEventType(u32);

impl TapEventType {
    /// The left mouse-down event type.
    pub const LEFT_MOUSE_DOWN: Self = Self(1);
    /// The left mouse-up event type.
    pub const LEFT_MOUSE_UP: Self = Self(2);
    /// The right mouse-down event type.
    pub const RIGHT_MOUSE_DOWN: Self = Self(3);
    /// The right mouse-up event type.
    pub const RIGHT_MOUSE_UP: Self = Self(4);
    /// The mouse-moved event type.
    pub const MOUSE_MOVED: Self = Self(5);
    /// The left mouse-dragged event type.
    pub const LEFT_MOUSE_DRAGGED: Self = Self(6);
    /// The right mouse-dragged event type.
    pub const RIGHT_MOUSE_DRAGGED: Self = Self(7);
    /// The key-down event type.
    pub const KEY_DOWN: Self = Self(10);
    /// The key-up event type.
    pub const KEY_UP: Self = Self(11);
    /// The modifier-flags-changed event type.
    pub const FLAGS_CHANGED: Self = Self(12);
    /// The scroll-wheel event type.
    pub const SCROLL_WHEEL: Self = Self(22);
    /// The other mouse-down event type.
    pub const OTHER_MOUSE_DOWN: Self = Self(25);
    /// The other mouse-up event type.
    pub const OTHER_MOUSE_UP: Self = Self(26);
    /// The other mouse-dragged event type.
    pub const OTHER_MOUSE_DRAGGED: Self = Self(27);

    /// Build an event type from its raw `CGEventType` value.
    #[must_use]
    pub const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    /// Return the raw `CGEventType` value.
    #[must_use]
    pub const fn raw(self) -> u32 {
        self.0
    }
}

/// The event-interest mask for every recorded event type.
pub const RECORDED_EVENT_MASK: u64 = (1_u64 << TapEventType::LEFT_MOUSE_DOWN.raw())
    | (1_u64 << TapEventType::LEFT_MOUSE_UP.raw())
    | (1_u64 << TapEventType::RIGHT_MOUSE_DOWN.raw())
    | (1_u64 << TapEventType::RIGHT_MOUSE_UP.raw())
    | (1_u64 << TapEventType::MOUSE_MOVED.raw())
    | (1_u64 << TapEventType::LEFT_MOUSE_DRAGGED.raw())
    | (1_u64 << TapEventType::RIGHT_MOUSE_DRAGGED.raw())
    | (1_u64 << TapEventType::KEY_DOWN.raw())
    | (1_u64 << TapEventType::KEY_UP.raw())
    | (1_u64 << TapEventType::FLAGS_CHANGED.raw())
    | (1_u64 << TapEventType::SCROLL_WHEEL.raw())
    | (1_u64 << TapEventType::OTHER_MOUSE_DOWN.raw())
    | (1_u64 << TapEventType::OTHER_MOUSE_UP.raw())
    | (1_u64 << TapEventType::OTHER_MOUSE_DRAGGED.raw());

/// Hold the decoded fields of one CoreGraphics event.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SyntheticEvent {
    /// The source process id.
    pub pid: i32,
    /// The window-server id, when known.
    pub window_id: Option<u32>,
    /// The horizontal screen coordinate.
    pub x: Option<f64>,
    /// The vertical screen coordinate.
    pub y: Option<f64>,
    /// The key identity or key code text.
    pub key: Option<String>,
    /// The text or scroll-delta payload.
    pub value: Option<String>,
    /// The mouse button name.
    pub mouse_button: Option<String>,
    /// The click count.
    pub click_count: Option<i64>,
    /// The active keyboard modifiers.
    pub keyboard_modifiers: Option<Vec<String>>,
    /// The event time in milliseconds.
    pub timestamp_ms: i64,
    /// Whether the event carries no user-visible target effect.
    pub noise: bool,
}

/// Hold the event-tap recorder state shared by the core and platform layers.
#[derive(Debug, Clone)]
pub struct EventTapRecorder {
    sink: Option<EventSink>,
    recorder_pid: i32,
    active: bool,
}

impl EventTapRecorder {
    /// Create a recorder that drops events from the current process.
    #[must_use]
    pub fn init(sink: EventSink) -> Self {
        Self::with_recorder_pid(sink, current_pid())
    }

    /// Create a recorder that drops events from `recorder_pid`.
    #[must_use]
    pub const fn with_recorder_pid(sink: EventSink, recorder_pid: i32) -> Self {
        Self {
            sink: Some(sink),
            recorder_pid,
            active: false,
        }
    }

    /// Return the recorder process id whose events are dropped.
    #[must_use]
    pub const fn recorder_pid(&self) -> i32 {
        self.recorder_pid
    }

    /// Return whether the recorder is active.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Map one event type and synthetic event to a recorded event.
    ///
    /// Return `None` for an unrecorded event type and for an event from the
    /// recorder's own process id.
    #[must_use]
    pub fn map(&self, event_type: TapEventType, event: &SyntheticEvent) -> Option<RecordedEvent> {
        if event.pid == self.recorder_pid {
            return None;
        }
        match event_type {
            TapEventType::LEFT_MOUSE_DOWN => {
                Some(mouse_event(EventKind::MouseClick, Some("left"), event))
            }
            TapEventType::LEFT_MOUSE_UP => {
                Some(mouse_event(EventKind::MouseUp, Some("left"), event))
            }
            TapEventType::RIGHT_MOUSE_DOWN => {
                Some(mouse_event(EventKind::MouseClick, Some("right"), event))
            }
            TapEventType::RIGHT_MOUSE_UP => {
                Some(mouse_event(EventKind::MouseUp, Some("right"), event))
            }
            TapEventType::OTHER_MOUSE_DOWN => {
                Some(mouse_event(EventKind::MouseClick, Some("other"), event))
            }
            TapEventType::OTHER_MOUSE_UP => {
                Some(mouse_event(EventKind::MouseUp, Some("other"), event))
            }
            TapEventType::LEFT_MOUSE_DRAGGED => {
                Some(mouse_event(EventKind::MouseDrag, Some("left"), event))
            }
            TapEventType::RIGHT_MOUSE_DRAGGED => {
                Some(mouse_event(EventKind::MouseDrag, Some("right"), event))
            }
            TapEventType::OTHER_MOUSE_DRAGGED => {
                Some(mouse_event(EventKind::MouseDrag, Some("other"), event))
            }
            TapEventType::KEY_DOWN => Some(key_event(EventKind::KeyDown, event)),
            TapEventType::KEY_UP => Some(key_event(EventKind::KeyUp, event)),
            _ => None,
        }
    }

    /// Map one synthetic event, apply `enrich`, and push it to the sink.
    ///
    /// Return true when the event mapped and the sink accepted it. The
    /// enrichment closure runs only for a mapped event.
    pub fn handle_event_with(
        &self,
        event_type: TapEventType,
        event: &SyntheticEvent,
        enrich: impl FnOnce(&mut RecordedEvent),
    ) -> bool {
        let Some(mut recorded) = self.map(event_type, event) else {
            return false;
        };
        enrich(&mut recorded);
        self.sink
            .as_ref()
            .is_some_and(|sink| sink.send(recorded).is_ok())
    }

    /// Map and push one synthetic event to the sink.
    ///
    /// Return true when the event mapped and the sink accepted it.
    pub fn handle_event(&self, event_type: TapEventType, event: &SyntheticEvent) -> bool {
        self.handle_event_with(event_type, event, |_| {})
    }
}

impl RecordingSource for EventTapRecorder {
    fn start(&mut self) -> Result<(), SourceError> {
        self.active = true;
        Ok(())
    }

    fn stop(&mut self) {
        self.active = false;
        self.sink = None;
    }

    fn arm(&mut self, sink: EventSink) {
        self.sink = Some(sink);
    }
}

fn current_pid() -> i32 {
    i32::try_from(std::process::id()).unwrap_or(i32::MAX)
}

fn target_for(event: &SyntheticEvent) -> TargetIdentity {
    TargetIdentity {
        pid: Some(event.pid),
        window_id: event.window_id,
        ..TargetIdentity::default()
    }
}

fn mouse_event(kind: EventKind, button: Option<&str>, event: &SyntheticEvent) -> RecordedEvent {
    let mut recorded = RecordedEvent::new(kind, EventSource::EventTap, event.timestamp_ms);
    recorded.target = Some(target_for(event));
    recorded.x = event.x;
    recorded.y = event.y;
    recorded.mouse_button = button
        .map(str::to_owned)
        .or_else(|| event.mouse_button.clone());
    recorded.click_count = event.click_count;
    recorded.value = event.value.clone();
    recorded.noise = event.noise;
    recorded
}

fn key_event(kind: EventKind, event: &SyntheticEvent) -> RecordedEvent {
    let mut recorded = RecordedEvent::new(kind, EventSource::EventTap, event.timestamp_ms);
    recorded.target = Some(target_for(event));
    recorded.key = event.key.clone();
    recorded.value = event.value.clone();
    recorded.keyboard_modifiers = event.keyboard_modifiers.clone();
    recorded.noise = event.noise;
    recorded
}

#[cfg(test)]
mod tests;

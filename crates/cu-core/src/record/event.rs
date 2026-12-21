// SPDX-License-Identifier: LicenseRef-Proprietary

//! The recording event skeleton for the capture sources (RT76).
//!
//! RT76 lands only the fields that the event-tap and accessibility selectors
//! need. RT78 completes the 25-field `RecordedEvent` without renaming these
//! fields.

use crate::platform::WindowBounds;

/// Name the kind of one recorded event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// A mouse button was pressed.
    MouseDown,
    /// A mouse button was released.
    MouseUp,
    /// The pointer moved without a button pressed.
    MouseMove,
    /// The pointer moved with a button pressed.
    MouseDrag,
    /// A scroll wheel changed.
    Scroll,
    /// A key was pressed.
    KeyDown,
    /// A key was released.
    KeyUp,
    /// A modifier flag changed.
    ModifierChange,
    /// A window content snapshot was emitted.
    WindowChanged,
    /// A text selection changed.
    SelectionChanged,
}

/// Name which capture source produced one recorded event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventSource {
    /// The global mouse event tap.
    Mouse,
    /// The global keyboard event tap.
    Keyboard,
    /// The accessibility observer.
    Accessibility,
}

/// Hold the application label attached to an event.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EventApp {
    /// The bundle identifier, when present.
    pub bundle_identifier: Option<String>,
    /// The localized application name, when present.
    pub name: Option<String>,
}

/// Hold the window label attached to an event.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EventWindow {
    /// The window title, when present.
    pub title: Option<String>,
    /// The page URL for an external browser window, when present.
    pub url: Option<String>,
}

/// Hold the resolved accessibility target of an event.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TargetIdentity {
    /// The owning process id.
    pub pid: Option<i32>,
    /// The window-server id.
    pub window_id: Option<u32>,
    /// The accessibility child-index path from the application root.
    pub ax_path: Option<Vec<i64>>,
    /// The `AXIdentifier` value.
    pub identifier: Option<String>,
    /// The `AXRole` value.
    pub role: Option<String>,
    /// The `AXSubrole` value.
    pub subrole: Option<String>,
    /// The `AXTitle` value.
    pub title: Option<String>,
    /// The placeholder value.
    pub placeholder: Option<String>,
    /// The element frame in screen points.
    pub frame: Option<WindowBounds>,
    /// The enclosing web-area URL, when present.
    pub web_area_url: Option<String>,
}

/// Hold a bounded accessibility tree payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AXPayload {
    /// The payload mode: `full` or `diff`.
    pub mode: String,
    /// The tree lines or diff lines.
    pub text: String,
}

/// Hold a UTF-16-style text selection range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextRange {
    /// The zero-based range start.
    pub location: i64,
    /// The range length.
    pub length: i64,
}

/// Hold one recorded capture event.
///
/// RT76 defines the fields the capture selectors produce; RT78 adds the
/// remaining fields of the 25-field contract without renaming these.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedEvent {
    /// The event UUID in hyphenated form.
    pub id: String,
    /// The event time in milliseconds from the injected clock.
    pub timestamp_ms: i64,
    /// The event kind.
    pub kind: EventKind,
    /// The capture source.
    pub source: EventSource,
    /// The resolved accessibility target.
    pub target: Option<TargetIdentity>,
    /// The application context.
    pub app: Option<EventApp>,
    /// The window context.
    pub window: Option<EventWindow>,
    /// The text payload, such as input text or scroll delta.
    pub value: Option<String>,
    /// The key identity for a keyboard event.
    pub key: Option<String>,
    /// The URL for a navigation or page event.
    pub url: Option<String>,
    /// The horizontal screen coordinate.
    pub x: Option<f64>,
    /// The vertical screen coordinate.
    pub y: Option<f64>,
    /// The bounded accessibility tree payload.
    pub ax: Option<AXPayload>,
    /// The mouse button name.
    pub mouse_button: Option<String>,
    /// The click count.
    pub click_count: Option<i64>,
    /// The active keyboard modifiers.
    pub keyboard_modifiers: Option<Vec<String>>,
    /// Whether the event carries no user-visible target effect.
    pub noise: bool,
    /// The bounded selected item labels.
    pub selected_items: Option<Vec<String>>,
    /// The selected text range.
    pub selected_range: Option<TextRange>,
}

impl RecordedEvent {
    /// Create an event with a fresh UUID and empty optional fields.
    #[must_use]
    pub fn new(kind: EventKind, source: EventSource, timestamp_ms: i64) -> Self {
        Self {
            id: crate::uds::new_uuid(),
            timestamp_ms,
            kind,
            source,
            target: None,
            app: None,
            window: None,
            value: None,
            key: None,
            url: None,
            x: None,
            y: None,
            ax: None,
            mouse_button: None,
            click_count: None,
            keyboard_modifiers: None,
            noise: false,
            selected_items: None,
            selected_range: None,
        }
    }
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The canonical recording event and the persisted JSONL row (RT78).
//!
//! [`RecordedEvent`] is the 25-field normalised event. [`PersistedEvent`] is
//! the one-object-per-line persisted form with `schemaVersion: 2`, a string
//! `timestamp` and nested mouse, keyboard, selection and diagnostic records.
//! [`EventProjector`] maps between the two: `project` is the write path and
//! applies URL redaction, the redactor rules and the secure-input no-text
//! rule; `restore` is the read path and returns stored values as-is.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::platform::WindowBounds;

use super::redact::Redactor;
use super::secure_input::{secure_input_key_payload, secure_input_text_payload};

/// The persisted row schema version.
pub const EVENT_SCHEMA_VERSION: u32 = 2;

/// Report why a recording event or persisted row was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventError {
    /// A raw enum string is not one of the recovered values.
    UnknownRawValue {
        /// The enum name.
        enum_name: &'static str,
        /// The refused raw string.
        raw: String,
    },
    /// The persisted row schema version is not supported.
    UnsupportedSchemaVersion {
        /// The version named by the row.
        found: u32,
    },
    /// The persisted timestamp is not an integer millisecond string.
    InvalidTimestamp {
        /// The refused timestamp string.
        raw: String,
    },
}

impl fmt::Display for EventError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownRawValue { enum_name, raw } => {
                write!(formatter, "unknown raw value `{raw}` for {enum_name}")
            }
            Self::UnsupportedSchemaVersion { found } => {
                write!(formatter, "unsupported recording schema version {found}")
            }
            Self::InvalidTimestamp { raw } => {
                write!(formatter, "invalid recording timestamp `{raw}`")
            }
        }
    }
}

impl std::error::Error for EventError {}

macro_rules! raw_value_enum {
    (
        $(#[$meta:meta])*
        $name:ident, $enum_name:literal, {
            $( $(#[$variant_meta:meta])* $variant:ident => $raw:literal ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $( $(#[$variant_meta])* $variant, )+
        }

        impl $name {
            /// Every variant in declaration order.
            pub const ALL: &'static [Self] = &[ $( Self::$variant, )+ ];

            /// Return the exact raw wire string.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    $( Self::$variant => $raw, )+
                }
            }
        }

        impl FromStr for $name {
            type Err = EventError;

            fn from_str(raw: &str) -> Result<Self, Self::Err> {
                match raw {
                    $( $raw => Ok(Self::$variant), )+
                    _ => Err(EventError::UnknownRawValue {
                        enum_name: $enum_name,
                        raw: raw.to_owned(),
                    }),
                }
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let raw = String::deserialize(deserializer)?;
                Self::from_str(&raw).map_err(serde::de::Error::custom)
            }
        }
    };
}

raw_value_enum! {
    /// Name the kind of one recorded event.
    EventKind, "EventKind", {
        /// A single mouse click.
        MouseClick => "mouse.click",
        /// A mouse context-menu click.
        MouseContextMenu => "mouse.context_menu",
        /// A double mouse click.
        MouseDoubleClick => "mouse.double_click",
        /// Coalesced keyboard text input.
        KeyboardTextInput => "keyboard.text_input",
        /// A keyboard shortcut.
        KeyboardShortcut => "keyboard.shortcut",
        /// A keyboard submit action.
        KeyboardSubmit => "keyboard.submit",
        /// A mouse drag.
        MouseDrag => "mouse.drag",
        /// A text or item selection change.
        SelectionChanged => "selection.changed",
        /// A window content change.
        WindowChanged => "window.changed",
        /// A recording session started.
        SessionStarted => "session.started",
        /// A recording session ended.
        SessionEnded => "session.ended",
        /// A debug diagnostic error.
        DebugError => "debug.error",
        /// A browser event.
        BrowserEvent => "browser.event",
        /// A legacy key-down event.
        KeyDown => "keyDown",
        /// A legacy key-up event.
        KeyUp => "keyUp",
        /// A legacy navigation event.
        Navigation => "navigation",
        /// A legacy mouse-up event.
        MouseUp => "mouseUp",
    }
}

raw_value_enum! {
    /// Name which capture source produced one recorded event.
    EventSource, "EventSource", {
        /// The accessibility observer.
        Accessibility => "accessibility",
        /// The global event tap.
        EventTap => "eventTap",
        /// The application layer.
        Application => "application",
        /// The browser capture layer.
        Browser => "browser",
        /// An unresolved source.
        Unknown => "unknown",
    }
}

raw_value_enum! {
    /// Name the surface a recorded event belongs to.
    EventSurface, "EventSurface", {
        /// A web page inside the in-app browser.
        WebInApp => "web-inapp",
        /// A native application surface.
        Native => "native",
        /// An external browser page.
        WebExternal => "web-external",
    }
}

raw_value_enum! {
    /// Name why a recording session ended.
    RecordingEndReason, "RecordingEndReason", {
        /// The recording was stopped by a tool call.
        ToolStopped => "tool_stopped",
        /// The recording time limit expired.
        MaxDuration => "max_duration",
        /// The service terminated.
        ServiceTerminated => "service_terminated",
        /// The user cancelled from the recording controls.
        RecordingControlsCancelled => "recording_controls_cancelled",
        /// The user stopped from the recording controls.
        RecordingControlsStopped => "recording_controls_stopped",
    }
}

raw_value_enum! {
    /// Name why one event was suppressed.
    SuppressionReason, "SuppressionReason", {
        /// The application is excluded by the filter.
        ApplicationExcluded => "application_excluded",
        /// Private browsing is excluded by the filter.
        PrivateBrowsingExcluded => "private_browsing_excluded",
        /// The URL domain is excluded by the filter.
        UrlExcluded => "url_excluded",
        /// The URL domain is blocked by policy.
        UrlPolicyBlocked => "url_policy_blocked",
        /// Private browser capture pages are excluded.
        BrowserCapturePrivatePageExcluded => "browser_capture_private_page_excluded",
    }
}

raw_value_enum! {
    /// Name the recording state.
    RecordingStatus, "RecordingStatus", {
        /// No session is live.
        Idle => "idle",
        /// One session is recording.
        Recording => "recording",
        /// The live session is paused.
        Paused => "paused",
        /// The session is stopped.
        Stopped => "stopped",
    }
}

raw_value_enum! {
    /// Name the journal phase of `RecordedAction.Phase`.
    RecordedActionPhase, "RecordedAction.Phase", {
        /// The action request was accepted.
        Accepted => "accepted",
        /// The action started.
        Started => "started",
        /// The action finished.
        Finished => "finished",
        /// The action was cut off.
        Cutoff => "cutoff",
        /// The journal recorded a gap.
        Gap => "gap",
    }
}

/// Hold the application label attached to an event.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventApp {
    /// The bundle identifier, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_identifier: Option<String>,
    /// The localized application name, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// Hold the window label attached to an event.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventWindow {
    /// The window title, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The page URL for an external browser window, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Hold the resolved accessibility target of an event.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TargetIdentity {
    /// The owning process id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<i32>,
    /// The window-server id.
    #[serde(rename = "windowID", default, skip_serializing_if = "Option::is_none")]
    pub window_id: Option<u32>,
    /// The accessibility child-index path from the application root.
    #[serde(rename = "axPath", default, skip_serializing_if = "Option::is_none")]
    pub ax_path: Option<Vec<i64>>,
    /// The `AXIdentifier` value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identifier: Option<String>,
    /// The `AXRole` value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// The `AXSubrole` value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subrole: Option<String>,
    /// The `AXTitle` value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The placeholder value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    /// The element frame in screen points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<WindowBounds>,
    /// The enclosing web-area URL, when present.
    #[serde(
        rename = "webAreaURL",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub web_area_url: Option<String>,
}

/// Hold a bounded accessibility tree payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AXPayload {
    /// The payload mode: `full` or `diff`.
    pub mode: String,
    /// The tree lines or diff lines.
    pub text: String,
}

/// Hold a UTF-16-style text selection range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextRange {
    /// The zero-based range start.
    pub location: i64,
    /// The range length.
    pub length: i64,
}

/// Hold the application, window and target at one drag endpoint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DragEndpoint {
    /// The resolved accessibility target, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetIdentity>,
    /// The application context, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<EventApp>,
    /// The window context, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<EventWindow>,
}

/// Hold the pointer offset relative to a window or screen anchor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PointerOffset {
    /// The horizontal offset.
    pub x: i64,
    /// The vertical offset.
    pub y: i64,
    /// The reference width.
    pub width: i64,
    /// The reference height.
    pub height: i64,
    /// The anchor raw string.
    pub relative_to: String,
    /// The window point, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<PointerWindowPoint>,
}

/// Hold one window point inside a pointer offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PointerWindowPoint {
    /// The horizontal coordinate.
    pub x: i64,
    /// The vertical coordinate.
    pub y: i64,
    /// The width.
    pub width: i64,
    /// The height.
    pub height: i64,
}

/// Hold the opaque browser evidence attached to a browser event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BrowserEvidence(pub serde_json::Value);

/// Hold one recorded capture event.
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
    /// The classified surface.
    pub surface: Option<EventSurface>,
    /// Whether secure input owned the keyboard.
    pub secure_input: Option<bool>,
    /// The active mouse modifiers.
    pub mouse_modifiers: Option<Vec<String>>,
    /// The destination of a drag.
    pub drag_destination: Option<DragEndpoint>,
    /// The bounded selected item labels.
    pub selected_items: Option<Vec<String>>,
    /// The selected text range.
    pub selected_range: Option<TextRange>,
    /// The pointer offset relative to its anchor.
    pub pointer_offset: Option<PointerOffset>,
    /// The opaque browser evidence.
    pub browser: Option<BrowserEvidence>,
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
            surface: None,
            secure_input: None,
            mouse_modifiers: None,
            drag_destination: None,
            selected_items: None,
            selected_range: None,
            pointer_offset: None,
            browser: None,
        }
    }
}

/// Hold one persisted JSONL row with `schemaVersion: 2`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersistedEvent {
    /// The row schema version.
    #[serde(rename = "schemaVersion")]
    pub schema_version: u32,
    /// The event UUID in hyphenated form.
    pub id: String,
    /// The event time as a millisecond integer string.
    pub timestamp: String,
    /// The event kind.
    pub kind: EventKind,
    /// The application context.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<EventApp>,
    /// The window context.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<EventWindow>,
    /// The accessibility tree payload.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ax: Option<AXPayload>,
    /// The persisted mouse record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mouse: Option<PersistedMouse>,
    /// The persisted keyboard record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyboard: Option<PersistedKeyboard>,
    /// The persisted selection record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection: Option<PersistedSelection>,
    /// The persisted diagnostic record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagnostic: Option<PersistedDiagnostic>,
    /// Whether the event carries no user-visible target effect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub noise: Option<bool>,
    /// The classified surface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<EventSurface>,
    /// The opaque browser evidence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser: Option<BrowserEvidence>,
}

/// Hold the persisted mouse record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersistedMouse {
    /// The mouse button name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button: Option<String>,
    /// The click count.
    #[serde(
        rename = "clickCount",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub click_count: Option<i64>,
    /// The active mouse modifiers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modifiers: Option<Vec<String>>,
    /// The horizontal screen coordinate, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<f64>,
    /// The vertical screen coordinate, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    /// The resolved target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetIdentity>,
    /// The drag origin, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<DragEndpoint>,
    /// The drag destination, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination: Option<DragEndpoint>,
    /// The pointer offset, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<PointerOffset>,
}

/// Hold the persisted keyboard record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersistedKeyboard {
    /// The text payload.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The key identity.
    #[serde(
        rename = "keyEquivalent",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub key_equivalent: Option<String>,
    /// The active keyboard modifiers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modifiers: Option<Vec<String>>,
    /// Whether secure input owned the keyboard.
    #[serde(
        rename = "secureInput",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub secure_input: Option<bool>,
    /// The resolved target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetIdentity>,
}

/// Hold the persisted selection record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersistedSelection {
    /// The selected text.
    #[serde(
        rename = "selectedText",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub selected_text: Option<String>,
    /// The selected text range.
    #[serde(
        rename = "selectedRange",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub selected_range: Option<TextRange>,
    /// The selected item labels.
    #[serde(
        rename = "selectedItems",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub selected_items: Option<Vec<String>>,
    /// The resolved target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetIdentity>,
}

/// Hold the persisted diagnostic record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedDiagnostic {
    /// The diagnostic code.
    pub code: String,
    /// The diagnostic message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

fn is_mouse_kind(kind: EventKind) -> bool {
    matches!(
        kind,
        EventKind::MouseClick
            | EventKind::MouseContextMenu
            | EventKind::MouseDoubleClick
            | EventKind::MouseDrag
            | EventKind::MouseUp
    )
}

pub(crate) fn is_keyboard_kind(kind: EventKind) -> bool {
    matches!(
        kind,
        EventKind::KeyDown
            | EventKind::KeyUp
            | EventKind::KeyboardTextInput
            | EventKind::KeyboardShortcut
            | EventKind::KeyboardSubmit
    )
}

fn source_for_kind(kind: EventKind) -> EventSource {
    match kind {
        EventKind::MouseClick
        | EventKind::MouseContextMenu
        | EventKind::MouseDoubleClick
        | EventKind::MouseDrag
        | EventKind::MouseUp
        | EventKind::KeyDown
        | EventKind::KeyUp
        | EventKind::KeyboardTextInput
        | EventKind::KeyboardShortcut
        | EventKind::KeyboardSubmit => EventSource::EventTap,
        EventKind::SelectionChanged | EventKind::WindowChanged => EventSource::Accessibility,
        EventKind::Navigation | EventKind::BrowserEvent => EventSource::Browser,
        EventKind::SessionStarted | EventKind::SessionEnded | EventKind::DebugError => {
            EventSource::Application
        }
    }
}

fn redact_url_with(redactor: &Redactor, url: &str) -> String {
    redactor.redact(&EventProjector::redact_url(url))
}

fn redact_target(target: &TargetIdentity, redactor: &Redactor) -> TargetIdentity {
    TargetIdentity {
        title: redactor.redact_opt(target.title.clone()),
        placeholder: redactor.redact_opt(target.placeholder.clone()),
        web_area_url: target
            .web_area_url
            .as_deref()
            .map(|url| redact_url_with(redactor, url)),
        ..target.clone()
    }
}

fn redact_opt_target(
    target: Option<&TargetIdentity>,
    redactor: &Redactor,
) -> Option<TargetIdentity> {
    target.map(|target| redact_target(target, redactor))
}

fn redact_event_window(window: &EventWindow, redactor: &Redactor) -> EventWindow {
    EventWindow {
        title: redactor.redact_opt(window.title.clone()),
        url: window
            .url
            .as_deref()
            .map(|url| redact_url_with(redactor, url)),
    }
}

fn redact_endpoint(endpoint: &DragEndpoint, redactor: &Redactor) -> DragEndpoint {
    DragEndpoint {
        target: redact_opt_target(endpoint.target.as_ref(), redactor),
        app: endpoint.app.clone(),
        window: endpoint
            .window
            .as_ref()
            .map(|window| redact_event_window(window, redactor)),
    }
}

fn project_window(event: &RecordedEvent, redactor: &Redactor) -> Option<EventWindow> {
    let source_url = event.url.as_deref().or_else(|| {
        event
            .window
            .as_ref()
            .and_then(|window| window.url.as_deref())
    });
    let url = source_url.map(|url| redact_url_with(redactor, url));
    if event.window.is_none() && url.is_none() {
        return None;
    }
    let title = event
        .window
        .as_ref()
        .and_then(|window| window.title.as_deref())
        .map(|title| redactor.redact(title));
    Some(EventWindow { title, url })
}

fn project_ax(event: &RecordedEvent, redactor: &Redactor) -> Option<AXPayload> {
    event.ax.as_ref().map(|ax| AXPayload {
        mode: ax.mode.clone(),
        text: redactor.redact_lines(&ax.text),
    })
}

fn drag_origin(event: &RecordedEvent, redactor: &Redactor) -> Option<DragEndpoint> {
    if event.kind != EventKind::MouseDrag {
        return None;
    }
    let has_context = event.target.is_some() || event.app.is_some() || event.window.is_some();
    has_context.then(|| DragEndpoint {
        target: redact_opt_target(event.target.as_ref(), redactor),
        app: event.app.clone(),
        window: event
            .window
            .as_ref()
            .map(|window| redact_event_window(window, redactor)),
    })
}

fn project_mouse(event: &RecordedEvent, redactor: &Redactor) -> Option<PersistedMouse> {
    let has_fields = event.mouse_button.is_some()
        || event.click_count.is_some()
        || event.mouse_modifiers.is_some()
        || event.x.is_some()
        || event.y.is_some()
        || event.drag_destination.is_some()
        || event.pointer_offset.is_some()
        || (is_mouse_kind(event.kind) && event.target.is_some());
    has_fields.then(|| PersistedMouse {
        button: event.mouse_button.clone(),
        click_count: event.click_count,
        modifiers: event.mouse_modifiers.clone(),
        x: event.x,
        y: event.y,
        target: redact_opt_target(event.target.as_ref(), redactor),
        origin: drag_origin(event, redactor),
        destination: event
            .drag_destination
            .as_ref()
            .map(|destination| redact_endpoint(destination, redactor)),
        offset: event.pointer_offset.clone(),
    })
}

fn project_keyboard(event: &RecordedEvent, redactor: &Redactor) -> Option<PersistedKeyboard> {
    let text = match event.kind {
        EventKind::SelectionChanged | EventKind::DebugError => None,
        _ => redactor.redact_opt(secure_input_text_payload(
            event.kind,
            event.secure_input,
            event.value.clone(),
        )),
    };
    let key_equivalent = match event.kind {
        EventKind::DebugError => None,
        _ => secure_input_key_payload(event.kind, event.secure_input, event.key.clone()),
    };
    let has_fields = text.is_some()
        || key_equivalent.is_some()
        || event.keyboard_modifiers.is_some()
        || event.secure_input.is_some()
        || (is_keyboard_kind(event.kind) && event.target.is_some());
    has_fields.then(|| PersistedKeyboard {
        text,
        key_equivalent,
        modifiers: event.keyboard_modifiers.clone(),
        secure_input: event.secure_input,
        target: redact_opt_target(event.target.as_ref(), redactor),
    })
}

fn project_selection(event: &RecordedEvent, redactor: &Redactor) -> Option<PersistedSelection> {
    let selected_text = match event.kind {
        EventKind::SelectionChanged => redactor.redact_opt(event.value.clone()),
        _ => None,
    };
    let selected_items = event.selected_items.as_ref().map(|items| {
        items
            .iter()
            .map(|item| redactor.redact(item))
            .collect::<Vec<_>>()
    });
    let has_fields = selected_text.is_some()
        || event.selected_range.is_some()
        || selected_items.is_some()
        || (event.kind == EventKind::SelectionChanged && event.target.is_some());
    has_fields.then(|| PersistedSelection {
        selected_text,
        selected_range: event.selected_range,
        selected_items,
        target: redact_opt_target(event.target.as_ref(), redactor),
    })
}

fn project_diagnostic(event: &RecordedEvent, redactor: &Redactor) -> Option<PersistedDiagnostic> {
    let present =
        event.kind == EventKind::DebugError && (event.key.is_some() || event.value.is_some());
    present.then(|| PersistedDiagnostic {
        code: event.key.clone().unwrap_or_default(),
        message: redactor.redact_opt(event.value.clone()),
    })
}

/// Project recorded events to persisted rows and restore them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventProjector;

impl EventProjector {
    /// Project one recorded event to its persisted JSONL row.
    ///
    /// The write path applies URL redaction, the redactor's ordered rules and
    /// the secure-input no-text rule.
    #[must_use]
    pub fn project(event: &RecordedEvent) -> PersistedEvent {
        Self::project_with(event, &Redactor::new())
    }

    /// Project one recorded event with a shared pipeline redactor.
    ///
    /// The write path applies URL redaction, the redactor's ordered rules and
    /// the secure-input no-text rule.
    #[must_use]
    pub fn project_with(event: &RecordedEvent, redactor: &Redactor) -> PersistedEvent {
        PersistedEvent {
            schema_version: EVENT_SCHEMA_VERSION,
            id: event.id.clone(),
            timestamp: event.timestamp_ms.to_string(),
            kind: event.kind,
            app: event.app.clone(),
            window: project_window(event, redactor),
            ax: project_ax(event, redactor),
            mouse: project_mouse(event, redactor),
            keyboard: project_keyboard(event, redactor),
            selection: project_selection(event, redactor),
            diagnostic: project_diagnostic(event, redactor),
            noise: Some(event.noise),
            surface: event.surface,
            browser: event.browser.clone(),
        }
    }

    /// Restore one recorded event from its persisted JSONL row.
    ///
    /// The read path does not redact URLs; it returns stored values as-is.
    /// The source is derived from the restored kind, and unpersisted optional
    /// coordinates are restored as `None`.
    ///
    /// # Errors
    ///
    /// Return [`EventError::UnsupportedSchemaVersion`] when the row version is
    /// not 2 and [`EventError::InvalidTimestamp`] when the timestamp is not an
    /// integer millisecond string.
    pub fn restore(row: &PersistedEvent) -> Result<RecordedEvent, EventError> {
        if row.schema_version != EVENT_SCHEMA_VERSION {
            return Err(EventError::UnsupportedSchemaVersion {
                found: row.schema_version,
            });
        }
        let timestamp_ms =
            row.timestamp
                .parse::<i64>()
                .map_err(|_| EventError::InvalidTimestamp {
                    raw: row.timestamp.clone(),
                })?;
        let target = row
            .mouse
            .as_ref()
            .and_then(|mouse| mouse.target.clone())
            .or_else(|| {
                row.keyboard
                    .as_ref()
                    .and_then(|keyboard| keyboard.target.clone())
            })
            .or_else(|| {
                row.selection
                    .as_ref()
                    .and_then(|selection| selection.target.clone())
            });
        let value = match row.kind {
            EventKind::SelectionChanged => row
                .selection
                .as_ref()
                .and_then(|selection| selection.selected_text.clone()),
            EventKind::DebugError => row
                .diagnostic
                .as_ref()
                .and_then(|diagnostic| diagnostic.message.clone()),
            _ => row
                .keyboard
                .as_ref()
                .and_then(|keyboard| keyboard.text.clone()),
        };
        let key = match row.kind {
            EventKind::DebugError => row
                .diagnostic
                .as_ref()
                .map(|diagnostic| diagnostic.code.clone())
                .filter(|code| !code.is_empty()),
            _ => row
                .keyboard
                .as_ref()
                .and_then(|keyboard| keyboard.key_equivalent.clone()),
        };
        let url = row.window.as_ref().and_then(|window| window.url.clone());
        Ok(RecordedEvent {
            id: row.id.clone(),
            timestamp_ms,
            kind: row.kind,
            source: source_for_kind(row.kind),
            target,
            app: row.app.clone(),
            window: row.window.clone(),
            value,
            key,
            url,
            x: row.mouse.as_ref().and_then(|mouse| mouse.x),
            y: row.mouse.as_ref().and_then(|mouse| mouse.y),
            ax: row.ax.clone(),
            mouse_button: row.mouse.as_ref().and_then(|mouse| mouse.button.clone()),
            click_count: row.mouse.as_ref().and_then(|mouse| mouse.click_count),
            keyboard_modifiers: row
                .keyboard
                .as_ref()
                .and_then(|keyboard| keyboard.modifiers.clone()),
            noise: row.noise.unwrap_or(false),
            surface: row.surface,
            secure_input: row
                .keyboard
                .as_ref()
                .and_then(|keyboard| keyboard.secure_input),
            mouse_modifiers: row.mouse.as_ref().and_then(|mouse| mouse.modifiers.clone()),
            drag_destination: row
                .mouse
                .as_ref()
                .and_then(|mouse| mouse.destination.clone()),
            selected_items: row
                .selection
                .as_ref()
                .and_then(|selection| selection.selected_items.clone()),
            selected_range: row
                .selection
                .as_ref()
                .and_then(|selection| selection.selected_range),
            pointer_offset: row.mouse.as_ref().and_then(|mouse| mouse.offset.clone()),
            browser: row.browser.clone(),
        })
    }

    /// Remove userinfo, query and fragment from a URL.
    #[must_use]
    pub fn redact_url(url: &str) -> String {
        let without_fragment = match url.split_once('#') {
            Some((base, _fragment)) => base,
            None => url,
        };
        let without_query = match without_fragment.split_once('?') {
            Some((base, _query)) => base,
            None => without_fragment,
        };
        strip_userinfo(without_query)
    }
}

fn strip_userinfo(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let (authority, path) = match rest.split_once('/') {
        Some((authority, path)) => (authority, Some(path)),
        None => (rest, None),
    };
    let host = match authority.rsplit_once('@') {
        Some((_userinfo, host)) => host,
        None => authority,
    };
    match path {
        Some(path) => format!("{scheme}://{host}/{path}"),
        None => format!("{scheme}://{host}"),
    }
}

#[cfg(test)]
mod tests;

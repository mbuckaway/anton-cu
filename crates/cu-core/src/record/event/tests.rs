// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the canonical recording event and persisted row (RT78).

use std::collections::BTreeMap;
use std::path::Path;
use std::str::FromStr;

use serde_json::{Value, json};

use crate::platform::WindowBounds;
use crate::record::ConsentDecision;
use crate::record::redact::Redactor;
use crate::uds::is_uuid;

use super::{
    AXPayload, BrowserEvidence, DragEndpoint, EventApp, EventError, EventKind, EventProjector,
    EventSource, EventSurface, EventWindow, PersistedEvent, PointerOffset, RecordedActionPhase,
    RecordedEvent, RecordingEndReason, RecordingStatus, SuppressionReason, TargetIdentity,
    TextRange,
};

const GOLDEN_ID: &str = "00000000-0000-4000-8000-000000000001";
const GOLDEN_TIMESTAMP_MS: i64 = 1_700_000_000_000;
const GOLDEN_TIMESTAMP: &str = "1700000000000";
const CLEAN_URL: &str = "https://example.com/clean";
const SENSITIVE_URL: &str = "https://user:pass@example.com/path?token=secret#frag";
const REDACTED_URL: &str = "https://example.com/path";

fn load_golden_row() -> Result<String, Box<dyn std::error::Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/kimicu-0.7.10/recording/golden-row.jsonl");
    let text = std::fs::read_to_string(path)?;
    Ok(text.trim_end_matches('\n').to_owned())
}

type FixtureEnums = BTreeMap<String, Vec<String>>;

fn golden_target() -> TargetIdentity {
    TargetIdentity {
        pid: Some(42),
        window_id: Some(7),
        ax_path: Some(vec![0, 2]),
        identifier: Some("id-1".to_owned()),
        role: Some("AXButton".to_owned()),
        subrole: Some("AXPress".to_owned()),
        title: Some("Save".to_owned()),
        placeholder: Some("Hint".to_owned()),
        frame: None,
        web_area_url: Some(CLEAN_URL.to_owned()),
    }
}

fn golden_event() -> RecordedEvent {
    RecordedEvent {
        id: GOLDEN_ID.to_owned(),
        timestamp_ms: GOLDEN_TIMESTAMP_MS,
        kind: EventKind::DebugError,
        source: EventSource::Application,
        target: Some(golden_target()),
        app: Some(EventApp {
            bundle_identifier: Some("com.example.app".to_owned()),
            name: Some("Example".to_owned()),
        }),
        window: Some(EventWindow {
            title: Some("Main".to_owned()),
            url: Some(CLEAN_URL.to_owned()),
        }),
        value: Some("boom".to_owned()),
        key: Some("E_BOOM".to_owned()),
        url: Some(CLEAN_URL.to_owned()),
        x: None,
        y: None,
        ax: Some(AXPayload {
            mode: "full".to_owned(),
            text: "AXWindow Main".to_owned(),
        }),
        mouse_button: Some("left".to_owned()),
        click_count: Some(1),
        keyboard_modifiers: Some(vec!["cmd".to_owned()]),
        noise: false,
        surface: Some(EventSurface::Native),
        secure_input: Some(false),
        mouse_modifiers: Some(vec!["ctrl".to_owned()]),
        drag_destination: Some(DragEndpoint {
            target: None,
            app: Some(EventApp {
                bundle_identifier: Some("com.drop".to_owned()),
                name: None,
            }),
            window: None,
        }),
        selected_items: Some(vec!["row-1".to_owned()]),
        selected_range: Some(TextRange {
            location: 0,
            length: 4,
        }),
        pointer_offset: Some(PointerOffset {
            x: 10,
            y: 20,
            width: 100,
            height: 40,
            relative_to: "window".to_owned(),
            window: None,
        }),
        browser: Some(BrowserEvidence(json!({ "association": "matched" }))),
    }
}

fn minimal_row(kind: EventKind) -> PersistedEvent {
    PersistedEvent {
        schema_version: 2,
        id: GOLDEN_ID.to_owned(),
        timestamp: GOLDEN_TIMESTAMP.to_owned(),
        kind,
        app: None,
        window: None,
        ax: None,
        mouse: None,
        keyboard: None,
        selection: None,
        diagnostic: None,
        noise: None,
        surface: None,
        browser: None,
    }
}

fn expected_source(kind: EventKind) -> EventSource {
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

fn load_event_kinds_fixture() -> Result<FixtureEnums, Box<dyn std::error::Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/kimicu-0.7.10/recording/event-kinds.json");
    let text = std::fs::read_to_string(path)?;
    let value: Value = serde_json::from_str(&text)?;
    let enums = value
        .get("observed")
        .and_then(|observed| observed.get("enums"))
        .and_then(Value::as_object)
        .ok_or("fixture has no observed.enums object")?;
    let mut parsed = BTreeMap::new();
    for (name, entries) in enums {
        let list = entries
            .as_array()
            .ok_or_else(|| format!("fixture enum {name} is not an array"))?
            .iter()
            .map(|entry| {
                entry
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| format!("fixture enum {name} holds a non-string"))
            })
            .collect::<Result<Vec<String>, String>>()?;
        parsed.insert(name.clone(), list);
    }
    Ok(parsed)
}

fn expected<'a>(fixture: &'a FixtureEnums, name: &str) -> Result<&'a [String], String> {
    fixture
        .get(name)
        .map(Vec::as_slice)
        .ok_or_else(|| format!("fixture lacks enum {name}"))
}

fn assert_raw_enum<T: Copy + PartialEq + std::fmt::Debug>(
    enum_name: &str,
    values: &[T],
    expected_strings: &[String],
    as_str: fn(T) -> &'static str,
    from_str: fn(&str) -> Result<T, EventError>,
) -> Result<(), String> {
    let actual: Vec<String> = values
        .iter()
        .map(|value| as_str(*value).to_owned())
        .collect();
    if actual != expected_strings {
        Err(format!(
            "{enum_name}: raw strings {actual:?} differ from fixture {expected_strings:?}"
        ))
    } else {
        assert_round_trip_pairs(enum_name, values, expected_strings, from_str)
            .and_then(|()| assert_unknown_refused(enum_name, from_str))
    }
}

fn assert_round_trip_pairs<T: Copy + PartialEq + std::fmt::Debug>(
    enum_name: &str,
    values: &[T],
    expected_strings: &[String],
    from_str: fn(&str) -> Result<T, EventError>,
) -> Result<(), String> {
    values
        .iter()
        .zip(expected_strings)
        .try_for_each(|(value, raw)| match from_str(raw) {
            Ok(parsed) if parsed == *value => Ok(()),
            other => Err(format!("{enum_name}: from_str({raw:?}) returned {other:?}")),
        })
}

fn assert_unknown_refused<T: std::fmt::Debug>(
    enum_name: &str,
    from_str: fn(&str) -> Result<T, EventError>,
) -> Result<(), String> {
    let unknown = format!("not-a-{enum_name}");
    match from_str(&unknown) {
        Err(EventError::UnknownRawValue {
            enum_name: name,
            raw,
        }) if name == enum_name && raw == unknown => Ok(()),
        other => Err(format!(
            "{enum_name}: unknown raw was not refused with the typed error: {other:?}"
        )),
    }
}

fn minimal_event(kind: EventKind) -> RecordedEvent {
    let mut event = RecordedEvent::new(kind, expected_source(kind), 11);
    event.id = GOLDEN_ID.to_owned();
    event
}

#[test]
fn test_event_recorded_event_new_sets_identity_and_defaults() {
    // Arrange
    let kind = EventKind::MouseClick;
    let source = EventSource::EventTap;

    // Act
    let event = RecordedEvent::new(kind, source, 42);

    // Assert
    assert!(is_uuid(&event.id));
    assert_eq!(
        (event.kind, event.source, event.timestamp_ms, event.noise),
        (EventKind::MouseClick, EventSource::EventTap, 42, false)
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
    assert_eq!(event.surface, None);
    assert_eq!(event.secure_input, None);
    assert_eq!(event.mouse_modifiers, None);
    assert_eq!(event.drag_destination, None);
    assert_eq!(event.selected_items, None);
    assert_eq!(event.selected_range, None);
    assert_eq!(event.pointer_offset, None);
    assert_eq!(event.browser, None);
}

#[test]
fn test_event_new_ids_are_unique() {
    // Arrange
    let first = RecordedEvent::new(EventKind::KeyDown, EventSource::EventTap, 1);

    // Act
    let second = RecordedEvent::new(EventKind::KeyUp, EventSource::EventTap, 2);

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

#[test]
fn rec04_recorded_event_and_persisted_row() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let event = golden_event();

    // Act: project the full event to one persisted JSONL row and restore it.
    let golden = load_golden_row()?;
    let row = EventProjector::project(&event);
    let serialized = serde_json::to_string(&row)?;
    let parsed: Value = serde_json::from_str(&serialized)?;
    let restored = EventProjector::restore(&row)?;
    let reparsed: PersistedEvent = serde_json::from_str(&golden)?;
    let reread = EventProjector::restore(&reparsed)?;

    // Assert: the golden row byte-compares and re-reads equal.
    assert_eq!(serialized, golden);
    assert_eq!(reparsed, row);
    assert_eq!(reread, event);
    assert_eq!(row.schema_version, 2);
    assert_eq!(parsed.get("schemaVersion"), Some(&json!(2)));
    assert_eq!(parsed.get("timestamp"), Some(&json!(GOLDEN_TIMESTAMP)));
    assert!(matches!(parsed.get("timestamp"), Some(Value::String(_))));
    assert_eq!(restored, event);

    // Act: project a sensitive URL, then restore a row that still holds it.
    let mut sensitive = golden_event();
    sensitive.url = Some(SENSITIVE_URL.to_owned());
    sensitive.window = Some(EventWindow {
        title: Some("Main".to_owned()),
        url: Some(SENSITIVE_URL.to_owned()),
    });
    let projected = EventProjector::project(&sensitive);
    let projected_json = serde_json::to_string(&projected)?;
    let mut raw_row = minimal_row(EventKind::Navigation);
    raw_row.window = Some(EventWindow {
        title: Some("Main".to_owned()),
        url: Some(SENSITIVE_URL.to_owned()),
    });
    let read = EventProjector::restore(&raw_row)?;

    // Assert: the write path redacts the URL; the read path returns it as stored.
    assert_eq!(
        projected
            .window
            .as_ref()
            .and_then(|window| window.url.as_deref()),
        Some(REDACTED_URL)
    );
    assert!(!projected_json.contains("secret"));
    assert_eq!(
        read.window
            .as_ref()
            .and_then(|window| window.url.as_deref()),
        Some(SENSITIVE_URL)
    );
    assert_eq!(read.url.as_deref(), Some(SENSITIVE_URL));
    Ok(())
}

#[test]
fn rec05_event_kind_literals() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let fixture = load_event_kinds_fixture()?;

    // Act and Assert: every recovered raw string round-trips and an unknown one is refused.
    assert_raw_enum(
        "EventKind",
        EventKind::ALL,
        expected(&fixture, "EventKind")?,
        EventKind::as_str,
        <EventKind as FromStr>::from_str,
    )?;
    assert_raw_enum(
        "EventSource",
        EventSource::ALL,
        expected(&fixture, "EventSource")?,
        EventSource::as_str,
        <EventSource as FromStr>::from_str,
    )?;
    assert_raw_enum(
        "EventSurface",
        EventSurface::ALL,
        expected(&fixture, "EventSurface")?,
        EventSurface::as_str,
        <EventSurface as FromStr>::from_str,
    )?;
    assert_raw_enum(
        "RecordingEndReason",
        RecordingEndReason::ALL,
        expected(&fixture, "RecordingEndReason")?,
        RecordingEndReason::as_str,
        <RecordingEndReason as FromStr>::from_str,
    )?;
    assert_raw_enum(
        "SuppressionReason",
        SuppressionReason::ALL,
        expected(&fixture, "SuppressionReason")?,
        SuppressionReason::as_str,
        <SuppressionReason as FromStr>::from_str,
    )?;
    assert_raw_enum(
        "RecordingStatus",
        RecordingStatus::ALL,
        expected(&fixture, "RecordingStatus")?,
        RecordingStatus::as_str,
        <RecordingStatus as FromStr>::from_str,
    )?;
    assert_raw_enum(
        "ConsentDecision",
        ConsentDecision::ALL,
        expected(&fixture, "ConsentDecision")?,
        ConsentDecision::as_str,
        <ConsentDecision as FromStr>::from_str,
    )?;
    assert_raw_enum(
        "RecordedAction.Phase",
        RecordedActionPhase::ALL,
        expected(&fixture, "RecordedAction.Phase")?,
        RecordedActionPhase::as_str,
        <RecordedActionPhase as FromStr>::from_str,
    )?;
    Ok(())
}

#[test]
fn test_event_restore_rejects_unsupported_schema_version() {
    // Arrange
    let mut row = minimal_row(EventKind::SessionStarted);
    row.schema_version = 1;

    // Act
    let result = EventProjector::restore(&row);

    // Assert
    assert_eq!(
        result,
        Err(EventError::UnsupportedSchemaVersion { found: 1 })
    );
}

#[test]
fn test_event_restore_rejects_invalid_timestamp() {
    // Arrange
    let mut row = minimal_row(EventKind::SessionStarted);
    row.timestamp = "not-a-number".to_owned();

    // Act
    let result = EventProjector::restore(&row);

    // Assert
    assert_eq!(
        result,
        Err(EventError::InvalidTimestamp {
            raw: "not-a-number".to_owned()
        })
    );
}

#[test]
fn test_event_restore_rejects_unknown_kind_raw_value() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let line = concat!(
        r#"{"schemaVersion":2,"id":"00000000-0000-4000-8000-000000000001","#,
        r#""timestamp":"1700000000000","kind":"not.a.kind"}"#,
    );

    // Act
    let result = serde_json::from_str::<PersistedEvent>(line);

    // Assert
    let error = result
        .err()
        .ok_or("an unknown kind raw string was accepted")?;
    assert!(error.to_string().contains("unknown raw value"));
    Ok(())
}

#[test]
fn test_event_redact_url_keeps_clean_url() {
    // Act
    let redacted = EventProjector::redact_url(CLEAN_URL);

    // Assert
    assert_eq!(redacted, CLEAN_URL);
}

#[test]
fn test_event_redact_url_strips_query() {
    // Act
    let redacted = EventProjector::redact_url("https://example.com/path?token=secret");

    // Assert
    assert_eq!(redacted, "https://example.com/path");
}

#[test]
fn test_event_redact_url_strips_fragment() {
    // Act
    let redacted = EventProjector::redact_url("https://example.com/path#section");

    // Assert
    assert_eq!(redacted, "https://example.com/path");
}

#[test]
fn test_event_redact_url_strips_userinfo() {
    // Act
    let redacted = EventProjector::redact_url("https://user:pass@example.com/path");

    // Assert
    assert_eq!(redacted, "https://example.com/path");
}

#[test]
fn test_event_redact_url_handles_authority_without_path() {
    // Act
    let redacted = EventProjector::redact_url("https://user:pass@example.com");

    // Assert
    assert_eq!(redacted, "https://example.com");
}

#[test]
fn test_event_redact_url_handles_url_without_scheme() {
    // Act
    let redacted = EventProjector::redact_url("/relative/path?token=secret");

    // Assert
    assert_eq!(redacted, "/relative/path");
}

#[test]
fn test_event_redact_url_handles_query_before_fragment() {
    // Act
    let redacted = EventProjector::redact_url(SENSITIVE_URL);

    // Assert
    assert_eq!(redacted, REDACTED_URL);
}

#[test]
fn test_event_project_restore_preserves_target_frame() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let frame = WindowBounds {
        x: 1.5,
        y: 2.5,
        width: 300.0,
        height: 200.0,
    };
    let mut event = RecordedEvent::new(EventKind::MouseClick, EventSource::EventTap, 7);
    event.target = Some(TargetIdentity {
        pid: Some(9),
        frame: Some(frame),
        ..TargetIdentity::default()
    });
    event.mouse_button = Some("left".to_owned());

    // Act
    let row = EventProjector::project(&event);
    let restored = EventProjector::restore(&row)?;

    // Assert
    assert_eq!(
        restored.target.as_ref().and_then(|target| target.frame),
        Some(frame)
    );
    assert_eq!(restored, event);
    Ok(())
}

#[test]
fn test_event_project_restore_spans_every_kind() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let cases: Vec<RecordedEvent> = EventKind::ALL
        .iter()
        .map(|kind| minimal_event(*kind))
        .collect();

    // Act
    let restored: Vec<RecordedEvent> = cases
        .iter()
        .map(|event| EventProjector::restore(&EventProjector::project(event)))
        .collect::<Result<Vec<_>, _>>()?;

    // Assert
    assert_eq!(restored, cases);
    Ok(())
}

#[test]
fn test_event_project_restore_keyboard_text_routes_value() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let mut event = minimal_event(EventKind::KeyboardTextInput);
    event.value = Some("hello".to_owned());
    event.key = Some("h".to_owned());
    event.keyboard_modifiers = Some(vec!["shift".to_owned()]);
    event.secure_input = Some(false);

    // Act
    let row = EventProjector::project(&event);
    let restored = EventProjector::restore(&row)?;

    // Assert
    assert_eq!(
        row.keyboard.as_ref().map(|keyboard| (
            keyboard.text.as_deref(),
            keyboard.key_equivalent.as_deref(),
            keyboard.modifiers.clone(),
            keyboard.secure_input,
        )),
        Some((
            Some("hello"),
            Some("h"),
            Some(vec!["shift".to_owned()]),
            Some(false),
        ))
    );
    assert_eq!(restored, event);
    Ok(())
}

#[test]
fn test_event_project_secure_text_input_omits_text() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut event = minimal_event(EventKind::KeyboardTextInput);
    event.value = Some("hunter2".to_owned());
    event.secure_input = Some(true);

    // Act
    let row = EventProjector::project(&event);
    let restored = EventProjector::restore(&row)?;

    // Assert
    assert_eq!(
        row.keyboard
            .as_ref()
            .map(|keyboard| (keyboard.text.as_deref(), keyboard.secure_input)),
        Some((None, Some(true)))
    );
    assert_eq!(restored.value, None);
    assert_eq!(restored.secure_input, Some(true));
    Ok(())
}

#[test]
fn test_event_project_redacts_keyboard_text_and_target_on_write()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut event = minimal_event(EventKind::KeyboardTextInput);
    event.value = Some("password=hunter2".to_owned());
    event.secure_input = Some(false);
    event.target = Some(TargetIdentity {
        title: Some("Bearer abcdefgh12345678".to_owned()),
        placeholder: Some("api_key=secret".to_owned()),
        web_area_url: Some("https://alice:pw@example.com/page?token=secret#frag".to_owned()),
        ..TargetIdentity::default()
    });

    // Act
    let row = EventProjector::project_with(&event, &Redactor::new());
    let serialized = serde_json::to_string(&row)?;

    // Assert
    assert_eq!(
        row.keyboard
            .as_ref()
            .and_then(|keyboard| keyboard.text.as_deref()),
        Some("password=[REDACTED_SECRET]")
    );
    let target = row
        .keyboard
        .as_ref()
        .and_then(|keyboard| keyboard.target.as_ref())
        .ok_or("keyboard target missing")?;
    assert_eq!(target.title.as_deref(), Some(" [REDACTED_BEARER_TOKEN]"));
    assert_eq!(
        target.placeholder.as_deref(),
        Some("api_key=[REDACTED_SECRET]")
    );
    assert_eq!(
        target.web_area_url.as_deref(),
        Some("https://example.com/page")
    );
    assert!(!serialized.contains("hunter2"));
    assert!(!serialized.contains("abcdefgh12345678"));
    assert!(!serialized.contains("secret"));
    Ok(())
}

#[test]
fn test_event_project_redacts_window_ax_drag_and_selection_on_write()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut event = minimal_event(EventKind::SelectionChanged);
    event.window = Some(EventWindow {
        title: Some("token=title-secret".to_owned()),
        url: Some("https://user:pass@example.com/path?token=query-secret#frag".to_owned()),
    });
    event.ax = Some(AXPayload {
        mode: "full".to_owned(),
        text: "Bearer abcdefgh12345678\nclean line".to_owned(),
    });
    event.value = Some("password=selection-secret".to_owned());
    event.selected_items = Some(vec![
        "token=item-secret".to_owned(),
        "plain item".to_owned(),
    ]);
    event.drag_destination = Some(DragEndpoint {
        target: Some(TargetIdentity {
            title: Some("secret=target-secret".to_owned()),
            ..TargetIdentity::default()
        }),
        app: None,
        window: Some(EventWindow {
            title: Some("pwd=window-secret".to_owned()),
            url: Some("https://user:pass@example.com/drag?token=secret#frag".to_owned()),
        }),
    });

    // Act
    let row = EventProjector::project(&event);
    let serialized = serde_json::to_string(&row)?;

    // Assert
    assert_eq!(
        row.window
            .as_ref()
            .map(|window| (window.title.as_deref(), window.url.as_deref())),
        Some((
            Some("token=[REDACTED_SECRET]"),
            Some("https://example.com/path"),
        ))
    );
    assert_eq!(
        row.ax.as_ref().map(|ax| ax.text.as_str()),
        Some(" [REDACTED_BEARER_TOKEN]\nclean line")
    );
    assert_eq!(
        row.selection
            .as_ref()
            .and_then(|selection| selection.selected_text.as_deref()),
        Some("password=[REDACTED_SECRET]")
    );
    assert_eq!(
        row.selection
            .as_ref()
            .and_then(|selection| selection.selected_items.clone()),
        Some(vec![
            "token=[REDACTED_SECRET]".to_owned(),
            "plain item".to_owned(),
        ])
    );
    let destination = row
        .mouse
        .as_ref()
        .and_then(|mouse| mouse.destination.as_ref())
        .ok_or("drag destination missing")?;
    assert_eq!(
        destination
            .target
            .as_ref()
            .and_then(|target| target.title.as_deref()),
        Some("secret=[REDACTED_SECRET]")
    );
    assert_eq!(
        destination
            .window
            .as_ref()
            .map(|window| (window.title.as_deref(), window.url.as_deref())),
        Some((
            Some("pwd=[REDACTED_SECRET]"),
            Some("https://example.com/drag"),
        ))
    );
    assert!(!serialized.contains("title-secret"));
    assert!(!serialized.contains("query-secret"));
    assert!(!serialized.contains("selection-secret"));
    assert!(!serialized.contains("item-secret"));
    assert!(!serialized.contains("target-secret"));
    assert!(!serialized.contains("window-secret"));
    assert!(!serialized.contains("abcdefgh12345678"));
    Ok(())
}

#[test]
fn test_event_project_redacts_diagnostic_message_on_write() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let mut event = minimal_event(EventKind::DebugError);
    event.key = Some("E_BOOM".to_owned());
    event.value = Some("Bearer abcdefgh12345678".to_owned());

    // Act
    let row = EventProjector::project(&event);

    // Assert
    assert_eq!(
        row.diagnostic
            .as_ref()
            .and_then(|diagnostic| diagnostic.message.as_deref()),
        Some(" [REDACTED_BEARER_TOKEN]")
    );
    Ok(())
}

#[test]
fn test_event_project_debug_error_with_code_only_omits_message()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut event = minimal_event(EventKind::DebugError);
    event.key = Some("E_BOOM".to_owned());

    // Act
    let row = EventProjector::project(&event);

    // Assert
    assert_eq!(
        row.diagnostic
            .as_ref()
            .map(|diagnostic| (diagnostic.code.as_str(), diagnostic.message.as_deref())),
        Some(("E_BOOM", None))
    );
    Ok(())
}

#[test]
fn test_event_restore_does_not_redact_text_on_read() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut row = minimal_row(EventKind::KeyboardTextInput);
    row.keyboard = Some(super::PersistedKeyboard {
        text: Some("Bearer abcdefgh12345678".to_owned()),
        key_equivalent: None,
        modifiers: None,
        secure_input: Some(false),
        target: None,
    });

    // Act
    let restored = EventProjector::restore(&row)?;

    // Assert
    assert_eq!(restored.value.as_deref(), Some("Bearer abcdefgh12345678"));
    Ok(())
}

#[test]
fn test_event_project_restore_selection_text_routes_value() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let mut event = minimal_event(EventKind::SelectionChanged);
    event.value = Some("selected".to_owned());
    event.selected_range = Some(TextRange {
        location: 3,
        length: 8,
    });
    event.selected_items = Some(vec!["one".to_owned()]);

    // Act
    let row = EventProjector::project(&event);
    let restored = EventProjector::restore(&row)?;

    // Assert
    assert_eq!(
        row.selection
            .as_ref()
            .and_then(|selection| selection.selected_text.as_deref()),
        Some("selected")
    );
    assert_eq!(restored, event);
    Ok(())
}

#[test]
fn test_event_project_debug_error_without_key_round_trips() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let mut event = minimal_event(EventKind::DebugError);
    event.value = Some("message".to_owned());

    // Act
    let row = EventProjector::project(&event);
    let restored = EventProjector::restore(&row)?;

    // Assert
    assert_eq!(
        row.diagnostic
            .as_ref()
            .map(|diagnostic| (diagnostic.code.as_str(), diagnostic.message.clone())),
        Some(("", Some("message".to_owned())))
    );
    assert_eq!(restored, event);
    Ok(())
}

#[test]
fn test_event_project_debug_error_without_payload_omits_diagnostic() {
    // Arrange
    let event = minimal_event(EventKind::DebugError);

    // Act
    let row = EventProjector::project(&event);

    // Assert
    assert_eq!(row.diagnostic, None);
}

#[test]
fn test_event_project_session_kind_omits_nested_records() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let event = minimal_event(EventKind::SessionStarted);

    // Act
    let row = EventProjector::project(&event);
    let serialized = serde_json::to_string(&row)?;

    // Assert
    assert_eq!(row.app, None);
    assert_eq!(row.window, None);
    assert_eq!(row.ax, None);
    assert_eq!(row.mouse, None);
    assert_eq!(row.keyboard, None);
    assert_eq!(row.selection, None);
    assert_eq!(row.diagnostic, None);
    assert_eq!(row.noise, Some(false));
    assert_eq!(row.surface, None);
    assert_eq!(row.browser, None);
    assert_eq!(
        serialized,
        concat!(
            r#"{"schemaVersion":2,"id":"00000000-0000-4000-8000-000000000001","#,
            r#""timestamp":"11","kind":"session.started","noise":false}"#,
        )
    );
    Ok(())
}

#[test]
fn test_event_project_mouse_kind_with_target_only_keeps_target()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut event = minimal_event(EventKind::MouseClick);
    event.target = Some(golden_target());

    // Act
    let row = EventProjector::project(&event);
    let restored = EventProjector::restore(&row)?;

    // Assert
    assert_eq!(
        row.mouse
            .as_ref()
            .and_then(|mouse| mouse.target.as_ref())
            .and_then(|target| target.pid),
        Some(42)
    );
    assert_eq!(restored, event);
    Ok(())
}

#[test]
fn test_event_restore_defaults_missing_noise_to_false() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let line = concat!(
        r#"{"schemaVersion":2,"id":"00000000-0000-4000-8000-000000000001","#,
        r#""timestamp":"1700000000000","kind":"session.ended"}"#,
    );

    // Act
    let row: PersistedEvent = serde_json::from_str(line)?;
    let restored = EventProjector::restore(&row)?;

    // Assert
    assert_eq!(row.noise, None);
    assert!(!restored.noise);
    assert_eq!(restored.kind, EventKind::SessionEnded);
    Ok(())
}

#[test]
fn test_event_raw_enums_serde_round_trip() -> Result<(), String> {
    assert_serde_round_trip(EventKind::ALL, EventKind::as_str)?;
    assert_serde_round_trip(EventSource::ALL, EventSource::as_str)?;
    assert_serde_round_trip(EventSurface::ALL, EventSurface::as_str)?;
    assert_serde_round_trip(RecordingEndReason::ALL, RecordingEndReason::as_str)?;
    assert_serde_round_trip(SuppressionReason::ALL, SuppressionReason::as_str)?;
    assert_serde_round_trip(RecordingStatus::ALL, RecordingStatus::as_str)?;
    assert_serde_round_trip(RecordedActionPhase::ALL, RecordedActionPhase::as_str)?;
    Ok(())
}

fn assert_serde_round_trip<T>(values: &[T], as_str: fn(T) -> &'static str) -> Result<(), String>
where
    T: Copy + PartialEq + std::fmt::Debug + serde::Serialize + serde::de::DeserializeOwned,
{
    values.iter().try_for_each(|value| {
        let json =
            serde_json::to_string(value).map_err(|error| format!("serialize failed: {error}"))?;
        let parsed: T =
            serde_json::from_str(&json).map_err(|error| format!("deserialize failed: {error}"))?;
        let text = format!("\"{}\"", as_str(*value));
        if parsed == *value && json == text {
            Ok(())
        } else {
            Err(format!(
                "serde round-trip failed: {json} parsed {parsed:?} for {value:?}"
            ))
        }
    })
}

#[test]
fn test_event_error_display_formats_each_variant() {
    // Arrange
    let unknown = EventError::UnknownRawValue {
        enum_name: "EventKind",
        raw: "x".to_owned(),
    };
    let version = EventError::UnsupportedSchemaVersion { found: 3 };
    let timestamp = EventError::InvalidTimestamp {
        raw: "bad".to_owned(),
    };

    // Act
    let messages = (
        unknown.to_string(),
        version.to_string(),
        timestamp.to_string(),
    );

    // Assert
    assert_eq!(
        messages,
        (
            "unknown raw value `x` for EventKind".to_owned(),
            "unsupported recording schema version 3".to_owned(),
            "invalid recording timestamp `bad`".to_owned(),
        )
    );
}

#[test]
fn test_event_project_window_title_without_url_round_trips()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut event = minimal_event(EventKind::WindowChanged);
    event.window = Some(EventWindow {
        title: Some("Main".to_owned()),
        url: None,
    });

    // Act
    let row = EventProjector::project(&event);
    let restored = EventProjector::restore(&row)?;

    // Assert
    assert_eq!(row.window, event.window);
    assert_eq!(restored, event);
    Ok(())
}

#[test]
fn test_event_project_url_without_window_creates_window_url()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut event = minimal_event(EventKind::Navigation);
    event.url = Some(CLEAN_URL.to_owned());

    // Act
    let row = EventProjector::project(&event);
    let restored = EventProjector::restore(&row)?;

    // Assert
    assert_eq!(
        row.window,
        Some(EventWindow {
            title: None,
            url: Some(CLEAN_URL.to_owned()),
        })
    );
    assert_eq!(restored.url.as_deref(), Some(CLEAN_URL));
    assert_eq!(restored.window, row.window);
    Ok(())
}

#[test]
fn test_event_project_restore_selection_target_only_round_trips()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut event = minimal_event(EventKind::SelectionChanged);
    event.target = Some(golden_target());

    // Act
    let row = EventProjector::project(&event);
    let restored = EventProjector::restore(&row)?;

    // Assert
    assert_eq!(
        row.selection
            .as_ref()
            .and_then(|selection| selection.target.as_ref())
            .and_then(|target| target.pid),
        Some(42)
    );
    assert_eq!(restored, event);
    Ok(())
}

#[test]
fn test_event_project_restore_keyboard_target_only_round_trips()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut event = minimal_event(EventKind::KeyboardTextInput);
    event.target = Some(golden_target());

    // Act
    let row = EventProjector::project(&event);
    let restored = EventProjector::restore(&row)?;

    // Assert
    assert_eq!(
        row.keyboard
            .as_ref()
            .and_then(|keyboard| keyboard.target.as_ref())
            .and_then(|target| target.pid),
        Some(42)
    );
    assert_eq!(restored, event);
    Ok(())
}

fn assert_secure_keyboard_kind_drops_value_and_key(kind: EventKind) {
    let mut event = minimal_event(kind);
    event.value = Some("hunter2".to_owned());
    event.key = Some("h".to_owned());
    event.secure_input = Some(true);
    let row = EventProjector::project(&event);
    assert_eq!(
        row.keyboard.as_ref().map(|keyboard| (
            keyboard.text.as_deref(),
            keyboard.key_equivalent.as_deref(),
            keyboard.secure_input,
        )),
        Some((None, None, Some(true)))
    );
}

#[test]
fn test_event_project_secure_submit_drops_value_and_key() {
    assert_secure_keyboard_kind_drops_value_and_key(EventKind::KeyboardSubmit);
}

#[test]
fn test_event_project_secure_shortcut_drops_value_and_key() {
    assert_secure_keyboard_kind_drops_value_and_key(EventKind::KeyboardShortcut);
}

#[test]
fn test_event_project_secure_key_down_drops_value_and_key() {
    assert_secure_keyboard_kind_drops_value_and_key(EventKind::KeyDown);
}

#[test]
fn test_event_project_secure_key_up_drops_value_and_key() {
    assert_secure_keyboard_kind_drops_value_and_key(EventKind::KeyUp);
}

#[test]
fn test_event_project_mouse_xy_round_trips() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut event = minimal_event(EventKind::MouseClick);
    event.x = Some(12.5);
    event.y = Some(34.5);

    // Act
    let row = EventProjector::project(&event);
    let restored = EventProjector::restore(&row)?;

    // Assert
    let mouse = row.mouse.as_ref().ok_or("mouse record missing")?;
    assert_eq!((mouse.x, mouse.y), (Some(12.5), Some(34.5)));
    assert_eq!(mouse.origin, None);
    assert_eq!(restored.x, Some(12.5));
    assert_eq!(restored.y, Some(34.5));
    assert_eq!(restored, event);
    Ok(())
}

#[test]
fn test_event_project_mouse_drag_origin_round_trips() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let origin = DragEndpoint {
        target: Some(golden_target()),
        app: Some(EventApp {
            bundle_identifier: Some("com.example.app".to_owned()),
            name: Some("Example".to_owned()),
        }),
        window: Some(EventWindow {
            title: Some("Main".to_owned()),
            url: Some(CLEAN_URL.to_owned()),
        }),
    };
    let destination = DragEndpoint {
        target: None,
        app: Some(EventApp {
            bundle_identifier: Some("com.drop".to_owned()),
            name: None,
        }),
        window: None,
    };
    let mut event = minimal_event(EventKind::MouseDrag);
    event.target = origin.target.clone();
    event.app = origin.app.clone();
    event.window = origin.window.clone();
    event.url = Some(CLEAN_URL.to_owned());
    event.drag_destination = Some(destination.clone());

    // Act
    let row = EventProjector::project(&event);
    let restored = EventProjector::restore(&row)?;

    // Assert
    let mouse = row.mouse.as_ref().ok_or("mouse record missing")?;
    assert_eq!(mouse.origin, Some(origin));
    assert_eq!(mouse.destination, Some(destination));
    assert_eq!(restored, event);
    Ok(())
}

#[test]
fn test_event_project_mouse_drag_without_context_has_no_origin()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut event = minimal_event(EventKind::MouseDrag);
    event.x = Some(1.0);
    event.y = Some(2.0);

    // Act
    let row = EventProjector::project(&event);
    let restored = EventProjector::restore(&row)?;

    // Assert
    let mouse = row.mouse.as_ref().ok_or("mouse record missing")?;
    assert_eq!(mouse.origin, None);
    assert_eq!((mouse.x, mouse.y), (Some(1.0), Some(2.0)));
    assert_eq!(restored, event);
    Ok(())
}

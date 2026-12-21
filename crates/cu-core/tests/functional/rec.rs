// SPDX-License-Identifier: LicenseRef-Proprietary

//! Functional tests for the recording normaliser and keyboard reducer
//! (RE8 RT77).
//!
//! `rec03_normalizer_windows` drives the U-37 fixture values through the
//! normaliser suppression rules, the keyboard reducer flush contract and the
//! suppressed event counts carried into `session.json`.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use cu_core::record::event::{
    EventApp, EventKind, EventProjector, EventSource, EventWindow, PersistedEvent,
    PersistedKeyboard, RecordedEvent, TargetIdentity,
};
use cu_core::record::normalise::{
    EventNormalizer, KeyboardReducer, KeyboardReducerOptions, KeyboardReducerOutput,
    NormalizerDecision, NormalizerOptions, SuppressionReason,
};
use cu_core::record::secure_input::SECURE_INPUT_PID_KEY;
use cu_core::record::session::{SESSION_META_FILE, SessionMeta};
use cu_core::record::store::{JSONLStore, RecordingService, SessionStore};
use serde_json::{Map, Value, json};

const SESSION_ID: &str = "11111111-1111-4111-8111-111111111111";

type TestError = Box<dyn std::error::Error>;

fn fixture_values() -> Result<Map<String, Value>, TestError> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/kimicu-0.7.10/recording/normalizer-tuning.json");
    let text = std::fs::read_to_string(path)?;
    let value: Value = serde_json::from_str(&text)?;
    value["observed"]["values"]
        .as_object()
        .cloned()
        .ok_or_else(|| io::Error::other("fixture has no observed.values object").into())
}

fn fixture_i64(values: &Map<String, Value>, key: &str) -> Result<i64, TestError> {
    values
        .get(key)
        .and_then(Value::as_i64)
        .ok_or_else(|| io::Error::other(format!("fixture value {key} is missing")).into())
}

fn fixture_f64(values: &Map<String, Value>, key: &str) -> Result<f64, TestError> {
    values
        .get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| io::Error::other(format!("fixture value {key} is missing")).into())
}

fn options_from_fixture(values: &Map<String, Value>) -> Result<NormalizerOptions, TestError> {
    Ok(NormalizerOptions {
        repeated_key_window_ms: fixture_i64(values, "repeated_key_window_ms")?,
        duplicate_click_window_ms: fixture_i64(values, "duplicate_click_window_ms")?,
        duplicate_input_window_ms: fixture_i64(values, "duplicate_input_window_ms")?,
        multi_click_chain_window_ms: fixture_i64(values, "multi_click_chain_window_ms")?,
        ineffective_click_radius_px: fixture_f64(values, "ineffective_click_radius_px")?,
        ineffective_click_window_ms: fixture_i64(values, "ineffective_click_window_ms")?,
        duplicate_navigation_window_ms: fixture_i64(values, "duplicate_navigation_window_ms")?,
    })
}

fn target() -> TargetIdentity {
    TargetIdentity {
        pid: Some(42),
        window_id: Some(7),
        identifier: Some("field-1".to_owned()),
        role: Some("AXTextField".to_owned()),
        ..TargetIdentity::default()
    }
}

fn app() -> EventApp {
    EventApp {
        bundle_identifier: Some("com.example.app".to_owned()),
        name: Some("Example".to_owned()),
    }
}

fn window() -> EventWindow {
    EventWindow {
        title: Some("Main".to_owned()),
        url: None,
    }
}

fn base_event(kind: EventKind, timestamp_ms: i64) -> RecordedEvent {
    let mut event = RecordedEvent::new(kind, EventSource::EventTap, timestamp_ms);
    event.target = Some(target());
    event.app = Some(app());
    event.window = Some(window());
    event
}

fn key_down(timestamp_ms: i64, key: &str) -> RecordedEvent {
    let mut event = base_event(EventKind::KeyDown, timestamp_ms);
    event.key = Some(key.to_owned());
    event
}

fn click(timestamp_ms: i64, x: f64, y: f64, noise: bool) -> RecordedEvent {
    let mut event = base_event(EventKind::MouseClick, timestamp_ms);
    event.mouse_button = Some("left".to_owned());
    event.x = Some(x);
    event.y = Some(y);
    event.noise = noise;
    event
}

fn text_input(timestamp_ms: i64, value: &str) -> RecordedEvent {
    let mut event = base_event(EventKind::KeyboardTextInput, timestamp_ms);
    event.value = Some(value.to_owned());
    event
}

fn navigation(timestamp_ms: i64, url: &str) -> RecordedEvent {
    let mut event = base_event(EventKind::Navigation, timestamp_ms);
    event.url = Some(url.to_owned());
    event
}

fn selection_items(timestamp_ms: i64, items: Vec<String>) -> RecordedEvent {
    let mut event = base_event(EventKind::SelectionChanged, timestamp_ms);
    event.selected_items = Some(items);
    event
}

fn selection_value(timestamp_ms: i64, value: &str) -> RecordedEvent {
    let mut event = base_event(EventKind::SelectionChanged, timestamp_ms);
    event.value = Some(value.to_owned());
    event
}

fn recorded(decision: NormalizerDecision) -> Result<RecordedEvent, TestError> {
    match decision {
        NormalizerDecision::Record(event) => Ok(*event),
        NormalizerDecision::Suppress { reason } => {
            Err(io::Error::other(format!("unexpected suppression {}", reason.as_str())).into())
        }
    }
}

fn suppression_reason(decision: NormalizerDecision) -> Result<SuppressionReason, TestError> {
    match decision {
        NormalizerDecision::Suppress { reason } => Ok(reason),
        NormalizerDecision::Record(event) => {
            Err(io::Error::other(format!("unexpected record {}", event.kind.as_str())).into())
        }
    }
}

fn emitted_events(output: KeyboardReducerOutput) -> Vec<RecordedEvent> {
    match output {
        KeyboardReducerOutput::Buffered => Vec::new(),
        KeyboardReducerOutput::Emit(events) => events,
    }
}

fn apply_decision(meta: &mut SessionMeta, decision: NormalizerDecision) {
    if let NormalizerDecision::Suppress { reason } = decision {
        meta.record_suppression(reason);
    }
}

fn temp_dir(label: &str) -> Result<PathBuf, TestError> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "anton-cu-rec03-{label}-{}-{serial}",
        std::process::id()
    ));
    std::fs::create_dir_all(&path)?;
    Ok(path)
}

fn assert_defaults_match_fixture(values: &Map<String, Value>) -> Result<(), TestError> {
    // Arrange
    let expected = options_from_fixture(values)?;

    // Act
    let defaults = NormalizerOptions::default();
    let coalesce = KeyboardReducerOptions::default().text_input_coalesce_ms;

    // Assert
    assert_eq!(defaults, expected);
    assert_eq!(defaults.repeated_key_window_ms, 300);
    assert_eq!(defaults.duplicate_click_window_ms, 400);
    assert_eq!(defaults.duplicate_input_window_ms, 750);
    assert_eq!(defaults.multi_click_chain_window_ms, 5000);
    assert_eq!(defaults.ineffective_click_radius_px, 24.0);
    assert_eq!(defaults.ineffective_click_window_ms, 1500);
    assert_eq!(defaults.duplicate_navigation_window_ms, 1000);
    assert_eq!(coalesce, fixture_i64(values, "text_input_coalesce_ms")?);
    assert_eq!(coalesce, 1200);
    Ok(())
}

fn assert_repeated_key(options: NormalizerOptions) -> Result<(), TestError> {
    // Arrange
    let mut normalizer = EventNormalizer::new(options);
    assert_eq!(normalizer.options(), options);
    let start_ms = 1000;

    // Act
    let first = recorded(normalizer.ingest(key_down(start_ms, "a")))?;
    let repeated = normalizer.ingest(key_down(start_ms + options.repeated_key_window_ms, "a"));
    let after_start = start_ms + options.repeated_key_window_ms * 2 + 1;
    let after = recorded(normalizer.ingest(key_down(after_start, "a")))?;

    // Assert
    assert_eq!(first.key.as_deref(), Some("a"));
    assert_eq!(
        suppression_reason(repeated)?,
        SuppressionReason::RepeatedKey
    );
    assert_eq!(after.key.as_deref(), Some("a"));
    assert_eq!(normalizer.events().len(), 2);
    Ok(())
}

fn assert_duplicate_click(options: NormalizerOptions) -> Result<(), TestError> {
    // Arrange
    let mut normalizer = EventNormalizer::new(options);
    let start_ms = 2000;

    // Act
    let first = recorded(normalizer.ingest(click(start_ms, 10.0, 20.0, false)))?;
    let duplicate = normalizer.ingest(click(
        start_ms + options.duplicate_click_window_ms,
        10.0,
        20.0,
        false,
    ));
    let chain_ms = start_ms + options.duplicate_click_window_ms + 1;
    let chained = recorded(normalizer.ingest(click(chain_ms, 10.0, 20.0, false)))?;
    let new_chain_ms = chain_ms + options.multi_click_chain_window_ms + 1;
    let restarted = recorded(normalizer.ingest(click(new_chain_ms, 10.0, 20.0, false)))?;

    // Assert
    assert_eq!(first.click_count, Some(1));
    assert_eq!(
        suppression_reason(duplicate)?,
        SuppressionReason::DuplicateClick
    );
    assert_eq!(chained.click_count, Some(2));
    assert_eq!(restarted.click_count, Some(1));
    Ok(())
}

fn assert_duplicate_input(options: NormalizerOptions) -> Result<(), TestError> {
    // Arrange
    let mut normalizer = EventNormalizer::new(options);
    let start_ms = 30_000;

    // Act
    let first = recorded(normalizer.ingest(text_input(start_ms, "hello")))?;
    let duplicate = normalizer.ingest(text_input(
        start_ms + options.duplicate_input_window_ms,
        "hello",
    ));
    let after = recorded(normalizer.ingest(text_input(
        start_ms + options.duplicate_input_window_ms + 1,
        "hello",
    )))?;

    // Assert
    assert_eq!(first.value.as_deref(), Some("hello"));
    assert_eq!(
        suppression_reason(duplicate)?,
        SuppressionReason::DuplicateInput
    );
    assert_eq!(after.value.as_deref(), Some("hello"));
    Ok(())
}

fn assert_ineffective_click(options: NormalizerOptions) -> Result<(), TestError> {
    // Arrange
    let mut normalizer = EventNormalizer::new(options);
    let start_ms = 40_000;
    let radius = options.ineffective_click_radius_px;

    // Act
    let first = recorded(normalizer.ingest(click(start_ms, 100.0, 100.0, true)))?;
    let inside = normalizer.ingest(click(
        start_ms + options.ineffective_click_window_ms,
        100.0 + radius,
        100.0,
        true,
    ));
    let outside = recorded(normalizer.ingest(click(
        start_ms + options.ineffective_click_window_ms,
        100.0,
        100.0 + radius + 1.0,
        true,
    )))?;

    // Assert
    assert!(first.noise);
    assert_eq!(
        suppression_reason(inside)?,
        SuppressionReason::IneffectiveClick
    );
    assert!(outside.noise);
    Ok(())
}

fn assert_duplicate_navigation(options: NormalizerOptions) -> Result<(), TestError> {
    // Arrange
    let mut normalizer = EventNormalizer::new(options);
    let start_ms = 50_000;
    let url = "https://example.com/page";

    // Act
    let first = recorded(normalizer.ingest(navigation(start_ms, url)))?;
    let duplicate = normalizer.ingest(navigation(
        start_ms + options.duplicate_navigation_window_ms,
        url,
    ));
    let after = recorded(normalizer.ingest(navigation(
        start_ms + options.duplicate_navigation_window_ms + 1,
        url,
    )))?;

    // Assert
    assert_eq!(first.url.as_deref(), Some(url));
    assert_eq!(
        suppression_reason(duplicate)?,
        SuppressionReason::DuplicateNavigation
    );
    assert_eq!(after.url.as_deref(), Some(url));
    Ok(())
}

fn assert_selection_reemissions(options: NormalizerOptions) -> Result<(), TestError> {
    // Arrange
    let mut normalizer = EventNormalizer::new(options);
    let items = vec!["row-1".to_owned()];

    // Act
    let first_items = recorded(normalizer.ingest(selection_items(60_000, items.clone())))?;
    let repeated_items = normalizer.ingest(selection_items(60_001, items));
    let first_value = recorded(normalizer.ingest(selection_value(60_002, "hello")))?;
    let repeated_value = normalizer.ingest(selection_value(60_003, "hello"));

    // Assert
    assert_eq!(first_items.selected_items, Some(vec!["row-1".to_owned()]));
    assert_eq!(
        suppression_reason(repeated_items)?,
        SuppressionReason::SelectionReemission
    );
    assert_eq!(first_value.value.as_deref(), Some("hello"));
    assert_eq!(
        suppression_reason(repeated_value)?,
        SuppressionReason::SelectionReemission
    );
    Ok(())
}

fn assert_keyboard_flush_once(values: &Map<String, Value>) -> Result<(), TestError> {
    // Arrange
    let coalesce_ms = fixture_i64(values, "text_input_coalesce_ms")?;
    let options = KeyboardReducerOptions {
        text_input_coalesce_ms: coalesce_ms,
    };
    let mut reducer = KeyboardReducer::new(options);
    let target = target();
    let app = app();
    let window = window();
    let start_ms = 70_000;

    // Act: two printable keys at the coalesce boundary stay pending.
    let first = reducer.key_down(
        "a",
        Some("a"),
        &[],
        start_ms,
        Some(&target),
        Some(&app),
        Some(&window),
        false,
    );
    let second = reducer.key_down(
        "b",
        Some("b"),
        &[],
        start_ms + options.text_input_coalesce_ms,
        Some(&target),
        Some(&app),
        Some(&window),
        false,
    );
    let flushed = reducer.flush();
    let second_flush = reducer.flush();

    // Assert
    let first_events = emitted_events(first);
    let second_events = emitted_events(second);
    assert_eq!(first_events.len(), 0);
    assert_eq!(second_events.len(), 0);
    assert_eq!(reducer.options(), options);
    let event = flushed.ok_or_else(|| io::Error::other("flush emitted no event"))?;
    assert_eq!(event.kind, EventKind::KeyboardTextInput);
    assert_eq!(event.value.as_deref(), Some("ab"));
    assert_eq!(event.timestamp_ms, start_ms);
    assert_eq!(event.secure_input, Some(false));
    assert_eq!(event.target, Some(target));
    assert_eq!(second_flush, None);
    Ok(())
}

fn assert_suppressed_counts_persist(options: NormalizerOptions) -> Result<(), TestError> {
    // Arrange
    let mut normalizer = EventNormalizer::new(options);
    let mut meta = SessionMeta {
        id: SESSION_ID.to_owned(),
        started_at_ms: 1_700_000_000_000,
        suppressed_event_count: 0,
        suppressed_event_counts: BTreeMap::new(),
        task_only: false,
    };

    // Act: one suppression of every reason in one session.
    apply_decision(&mut meta, normalizer.ingest(key_down(100_000, "x")));
    apply_decision(
        &mut meta,
        normalizer.ingest(key_down(100_000 + options.repeated_key_window_ms, "x")),
    );
    apply_decision(
        &mut meta,
        normalizer.ingest(click(110_000, 10.0, 20.0, false)),
    );
    apply_decision(
        &mut meta,
        normalizer.ingest(click(
            110_000 + options.duplicate_click_window_ms,
            10.0,
            20.0,
            false,
        )),
    );
    apply_decision(&mut meta, normalizer.ingest(text_input(120_000, "hello")));
    apply_decision(
        &mut meta,
        normalizer.ingest(text_input(
            120_000 + options.duplicate_input_window_ms,
            "hello",
        )),
    );
    apply_decision(
        &mut meta,
        normalizer.ingest(click(130_000, 100.0, 100.0, true)),
    );
    apply_decision(
        &mut meta,
        normalizer.ingest(click(
            130_000 + options.ineffective_click_window_ms,
            100.0,
            100.0,
            true,
        )),
    );
    apply_decision(
        &mut meta,
        normalizer.ingest(navigation(140_000, "https://example.com/a")),
    );
    apply_decision(
        &mut meta,
        normalizer.ingest(navigation(
            140_000 + options.duplicate_navigation_window_ms,
            "https://example.com/a",
        )),
    );
    apply_decision(
        &mut meta,
        normalizer.ingest(selection_items(150_000, vec!["row-1".to_owned()])),
    );
    apply_decision(
        &mut meta,
        normalizer.ingest(selection_items(150_001, vec!["row-1".to_owned()])),
    );
    let directory = temp_dir("counts")?;
    let path = directory.join(SESSION_META_FILE);
    meta.write_to(&path)?;
    let bytes = std::fs::read(&path)?;
    let value: Value = serde_json::from_slice(&bytes)?;

    // Assert
    assert_eq!(meta.suppressed_event_count, 6);
    assert_eq!(meta.suppressed_event_counts.len(), 6);
    assert_eq!(value["id"], json!(SESSION_ID));
    assert_eq!(value["suppressed_event_count"], json!(6));
    assert_eq!(
        value["suppressed_event_counts"],
        json!({
            "repeated_key": 1,
            "duplicate_click": 1,
            "duplicate_input": 1,
            "ineffective_click": 1,
            "duplicate_navigation": 1,
            "selection_reemission": 1,
        })
    );
    std::fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn rec03_normalizer_windows() -> Result<(), TestError> {
    let values = fixture_values()?;
    let options = options_from_fixture(&values)?;

    assert_defaults_match_fixture(&values)?;
    assert_repeated_key(options)?;
    assert_duplicate_click(options)?;
    assert_duplicate_input(options)?;
    assert_ineffective_click(options)?;
    assert_duplicate_navigation(options)?;
    assert_selection_reemissions(options)?;
    assert_keyboard_flush_once(&values)?;
    assert_suppressed_counts_persist(options)?;
    Ok(())
}

fn secure_input_fixture() -> Result<Value, TestError> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/kimicu-0.7.10/recording/secure-input.json");
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn secure_event(timestamp_ms: i64, value: &str) -> RecordedEvent {
    let mut event = base_event(EventKind::KeyboardTextInput, timestamp_ms);
    event.value = Some(value.to_owned());
    event.secure_input = Some(true);
    event.key = Some("x".to_owned());
    event.keyboard_modifiers = Some(vec!["shift".to_owned()]);
    event
}

#[test]
fn rec10_secure_input_payload() -> Result<(), TestError> {
    // Arrange: the committed secure-input fixture pins the probe key and rule.
    let fixture = secure_input_fixture()?;

    // Act and Assert: the probe key and event field match the fixture.
    assert_eq!(
        fixture["observed"]["probe_key"],
        json!(SECURE_INPUT_PID_KEY)
    );
    assert_eq!(
        fixture["observed"]["event_field"],
        json!("RecordedEvent.secureInput: Bool?")
    );
    assert!(
        fixture["observed"]["privacy_rule"]
            .as_str()
            .is_some_and(|rule| rule.contains("carries no text value"))
    );

    // Arrange: a secure text-input event carrying plaintext.
    let secret = "hunter2-secure-plaintext";
    let event = secure_event(90_000, secret);

    // Act: project the event to the persisted row and restore it.
    let row = EventProjector::project(&event);
    let serialized = serde_json::to_string(&row)?;
    let restored = EventProjector::restore(&row)?;

    // Assert: no plaintext is written and the flag and structure survive.
    assert!(!serialized.contains(secret));
    assert_eq!(row.kind, EventKind::KeyboardTextInput);
    assert_eq!(row.id, event.id);
    assert_eq!(row.timestamp, "90000");
    assert_eq!(row.app, event.app);
    let keyboard = row
        .keyboard
        .as_ref()
        .ok_or_else(|| io::Error::other("missing persisted keyboard record"))?;
    assert_eq!(keyboard.text, None);
    assert_eq!(keyboard.secure_input, Some(true));
    assert_eq!(keyboard.key_equivalent.as_deref(), Some("x"));
    assert_eq!(keyboard.modifiers, Some(vec!["shift".to_owned()]));
    assert_eq!(keyboard.target, event.target);
    assert_eq!(restored.value, None);
    assert_eq!(restored.secure_input, Some(true));
    assert_eq!(restored.key.as_deref(), Some("x"));
    assert_eq!(restored.id, event.id);

    // Act: a non-secure text input is redacted on the write path.
    let mut plain = base_event(EventKind::KeyboardTextInput, 91_000);
    plain.secure_input = Some(false);
    plain.value = Some("Bearer abcdefgh12345678 password=hunter2".to_owned());
    let plain_row = EventProjector::project(&plain);
    let plain_text = plain_row
        .keyboard
        .as_ref()
        .and_then(|row| row.text.as_deref());

    // Assert: the write path replaces the token and the secret key value.
    assert_eq!(
        plain_text,
        Some(" [REDACTED_BEARER_TOKEN] password=[REDACTED_SECRET]")
    );
    let plain_json = serde_json::to_string(&plain_row)?;
    assert!(!plain_json.contains("abcdefgh12345678"));
    assert!(!plain_json.contains("hunter2"));

    // Arrange: a persisted row that still holds sensitive text and a URL.
    let sensitive_url = "https://user:pass@example.com/path?token=secret#frag";
    let raw = PersistedEvent {
        schema_version: 2,
        id: "00000000-0000-4000-8000-000000000001".to_owned(),
        timestamp: "92000".to_owned(),
        kind: EventKind::KeyboardTextInput,
        app: Some(app()),
        window: Some(EventWindow {
            title: Some("Main".to_owned()),
            url: Some(sensitive_url.to_owned()),
        }),
        ax: None,
        mouse: None,
        keyboard: Some(PersistedKeyboard {
            text: Some("Bearer abcdefgh12345678".to_owned()),
            key_equivalent: None,
            modifiers: None,
            secure_input: Some(false),
            target: Some(target()),
        }),
        selection: None,
        diagnostic: None,
        noise: Some(false),
        surface: None,
        browser: None,
    };

    // Act: restore the row on the read path.
    let read = EventProjector::restore(&raw)?;

    // Assert: the read path returns stored values as-is, never redacting.
    assert_eq!(read.value.as_deref(), Some("Bearer abcdefgh12345678"));
    assert_eq!(read.url.as_deref(), Some(sensitive_url));

    // Act: project a navigation event with a sensitive URL.
    let nav = navigation(93_000, sensitive_url);
    let nav_row = EventProjector::project(&nav);
    let nav_json = serde_json::to_string(&nav_row)?;

    // Assert: the write path strips query, fragment and userinfo.
    assert_eq!(
        nav_row
            .window
            .as_ref()
            .and_then(|window| window.url.as_deref()),
        Some("https://example.com/path")
    );
    assert!(!nav_json.contains("secret"));
    Ok(())
}

fn stored_event(timestamp_ms: i64, key: &str) -> RecordedEvent {
    let mut event = base_event(EventKind::KeyDown, timestamp_ms);
    event.key = Some(key.to_owned());
    event
}

fn session_meta(session_id: &str) -> SessionMeta {
    SessionMeta {
        id: session_id.to_owned(),
        started_at_ms: 1_700_000_000_000,
        suppressed_event_count: 0,
        suppressed_event_counts: BTreeMap::new(),
        task_only: false,
    }
}

fn jsonl_fixture(root: &Path) -> Result<(SessionStore, PathBuf), TestError> {
    let store = SessionStore::new(root);
    store.write_meta(&session_meta(SESSION_ID))?;
    let events_url = store.events_url(SESSION_ID)?;
    Ok((store, events_url))
}

fn assert_append_offsets_round_trip() -> Result<(), TestError> {
    // Arrange
    let root = temp_dir("store-append")?;
    let (_store, events_url) = jsonl_fixture(&root)?;
    let jsonl = JSONLStore::new(&events_url);
    let first = stored_event(10_000, "a");
    let second = stored_event(10_001, "b");

    // Act
    let first_offset = jsonl.append(first.clone())?;
    let first_row_len = std::fs::metadata(&events_url)?.len();
    let second_offset = jsonl.append(second.clone())?;
    let bytes = std::fs::read(&events_url)?;
    let tail = bytes
        .get(second_offset as usize..)
        .ok_or_else(|| io::Error::other("the append offset is past the file end"))?;
    let line = tail
        .split(|byte| *byte == b'\n')
        .next()
        .ok_or_else(|| io::Error::other("the appended row has no line"))?;
    let persisted: PersistedEvent = serde_json::from_slice(line)?;
    let events = jsonl.read_all()?;

    // Assert
    assert_eq!(first_offset, 0);
    assert_eq!(second_offset, first_row_len);
    assert_eq!(persisted.schema_version, 2);
    assert_eq!(persisted.id, second.id);
    assert_eq!(persisted.timestamp, "10001");
    assert_eq!(events.len(), 2);
    assert_eq!(
        events
            .iter()
            .map(|event| event.id.clone())
            .collect::<Vec<_>>(),
        vec![first.id.clone(), second.id.clone()]
    );
    std::fs::remove_dir_all(&root)?;
    Ok(())
}

fn assert_partial_tail_truncates() -> Result<(), TestError> {
    // Arrange
    let root = temp_dir("store-tail")?;
    let (_store, events_url) = jsonl_fixture(&root)?;
    let jsonl = JSONLStore::new(&events_url);
    let first = stored_event(20_000, "a");
    let second = stored_event(20_001, "b");
    jsonl.append(first.clone())?;
    jsonl.append(second.clone())?;
    let complete_len = std::fs::metadata(&events_url)?.len();
    let mut file = std::fs::OpenOptions::new().append(true).open(&events_url)?;
    file.write_all(b"{\"schemaVersion\":2,")?;
    drop(file);

    // Act
    let events = jsonl.read_all()?;

    // Assert
    assert_eq!(events.len(), 2);
    assert_eq!(events.first().map(|event| event.id.clone()), Some(first.id));
    assert_eq!(events.get(1).map(|event| event.id.clone()), Some(second.id));
    assert_eq!(std::fs::metadata(&events_url)?.len(), complete_len);
    std::fs::remove_dir_all(&root)?;
    Ok(())
}

fn assert_replace_and_truncate() -> Result<(), TestError> {
    // Arrange
    let root = temp_dir("store-replace")?;
    let (_store, events_url) = jsonl_fixture(&root)?;
    let jsonl = JSONLStore::new(&events_url);
    jsonl.append(stored_event(30_000, "old"))?;
    let first = stored_event(30_001, "a");
    let second = stored_event(30_002, "b");
    let expected_second_offset =
        serde_json::to_vec(&EventProjector::project(&first))?.len() as u64 + 1;

    // Act
    let offsets = jsonl.replace_all(&[first.clone(), second.clone()])?;
    let after_replace = jsonl.read_all()?;
    let drop_offset = offsets
        .get(1)
        .copied()
        .ok_or_else(|| io::Error::other("replace_all returned too few offsets"))?;
    jsonl.truncate(drop_offset)?;
    let after_truncate = jsonl.read_all()?;
    jsonl.truncate_to_zero()?;
    let after_zero = jsonl.read_all()?;
    let final_len = std::fs::metadata(&events_url)?.len();

    // Assert
    assert_eq!(offsets.len(), 2);
    assert_eq!(offsets.first().copied(), Some(0));
    assert_eq!(offsets.get(1).copied(), Some(expected_second_offset));
    assert_eq!(after_replace.len(), 2);
    assert_eq!(
        after_replace.first().map(|event| event.id.clone()),
        Some(first.id.clone())
    );
    assert_eq!(
        after_replace.get(1).map(|event| event.id.clone()),
        Some(second.id)
    );
    assert_eq!(after_truncate.len(), 1);
    assert_eq!(
        after_truncate.first().map(|event| event.id.clone()),
        Some(first.id)
    );
    assert_eq!(after_zero.len(), 0);
    assert_eq!(final_len, 0);
    std::fs::remove_dir_all(&root)?;
    Ok(())
}

fn assert_mismatched_session_dropped() -> Result<(), TestError> {
    // Arrange
    let root = temp_dir("store-mismatch")?;
    let store = SessionStore::new(&root);
    store.write_meta(&session_meta(SESSION_ID))?;
    let events_url = store.events_url(SESSION_ID)?;
    let jsonl = JSONLStore::new(&events_url);
    let mut service = RecordingService::new(store, SESSION_ID)?;
    let dropped = stored_event(40_000, "drop");
    let kept = stored_event(40_001, "keep");

    // Act
    let dropped_offset = service.ingest(
        dropped.clone(),
        Some("22222222-2222-4222-8222-222222222222"),
    )?;
    let kept_offset = service.ingest(kept.clone(), Some(SESSION_ID))?;
    let events = jsonl.read_all()?;

    // Assert
    assert_eq!(dropped_offset, None);
    assert_eq!(service.suppressed_event_count(), 1);
    assert_eq!(kept_offset, Some(0));
    assert_eq!(events.len(), 1);
    assert_eq!(events.first().map(|event| event.id.clone()), Some(kept.id));
    assert!(!events.iter().any(|event| event.id == dropped.id));
    std::fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn rec12_jsonl_store() -> Result<(), TestError> {
    assert_append_offsets_round_trip()?;
    assert_partial_tail_truncates()?;
    assert_replace_and_truncate()?;
    assert_mismatched_session_dropped()?;
    Ok(())
}

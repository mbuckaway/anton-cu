// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the normaliser and keyboard reducer (RT77).

use std::io;
use std::path::Path;

use serde_json::{Map, Value};

use super::{
    EventNormalizer, KeyboardReducer, KeyboardReducerOptions, KeyboardReducerOutput,
    NormalizerDecision, NormalizerOptions, SuppressionReason,
};
use crate::record::event::{
    EventApp, EventKind, EventSource, EventWindow, RecordedEvent, TargetIdentity,
};

type TestError = Box<dyn std::error::Error>;
type TestResult = Result<(), TestError>;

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

fn target() -> TargetIdentity {
    TargetIdentity {
        pid: Some(42),
        window_id: Some(7),
        identifier: Some("field-1".to_owned()),
        role: Some("AXTextField".to_owned()),
        ..TargetIdentity::default()
    }
}

fn other_target() -> TargetIdentity {
    TargetIdentity {
        identifier: Some("field-2".to_owned()),
        ..target()
    }
}

fn app() -> EventApp {
    EventApp {
        bundle_identifier: Some("com.example.app".to_owned()),
        name: Some("Example".to_owned()),
    }
}

fn other_app() -> EventApp {
    EventApp {
        bundle_identifier: Some("com.example.other".to_owned()),
        name: Some("Other".to_owned()),
    }
}

fn window() -> EventWindow {
    EventWindow {
        title: Some("Main".to_owned()),
        url: None,
    }
}

fn other_window() -> EventWindow {
    EventWindow {
        title: Some("Other".to_owned()),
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

fn key_event(kind: EventKind, timestamp_ms: i64, key: &str) -> RecordedEvent {
    let mut event = base_event(kind, timestamp_ms);
    event.key = Some(key.to_owned());
    event
}

fn key_down(timestamp_ms: i64, key: &str) -> RecordedEvent {
    key_event(EventKind::KeyDown, timestamp_ms, key)
}

fn click_event(timestamp_ms: i64, x: f64, y: f64, noise: bool) -> RecordedEvent {
    let mut event = base_event(EventKind::MouseClick, timestamp_ms);
    event.mouse_button = Some("left".to_owned());
    event.x = Some(x);
    event.y = Some(y);
    event.noise = noise;
    event
}

fn text_input_event(timestamp_ms: i64, value: &str) -> RecordedEvent {
    let mut event = base_event(EventKind::KeyboardTextInput, timestamp_ms);
    event.value = Some(value.to_owned());
    event
}

fn navigation_event(timestamp_ms: i64, url: &str) -> RecordedEvent {
    let mut event = base_event(EventKind::Navigation, timestamp_ms);
    event.url = Some(url.to_owned());
    event
}

fn selection_items_event(timestamp_ms: i64, items: &[&str]) -> RecordedEvent {
    let mut event = base_event(EventKind::SelectionChanged, timestamp_ms);
    event.selected_items = Some(items.iter().map(|item| (*item).to_owned()).collect());
    event
}

fn selection_value_event(timestamp_ms: i64, value: &str) -> RecordedEvent {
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

fn suppressed(decision: NormalizerDecision) -> Result<SuppressionReason, TestError> {
    match decision {
        NormalizerDecision::Suppress { reason } => Ok(reason),
        NormalizerDecision::Record(event) => {
            Err(io::Error::other(format!("unexpected record {}", event.kind.as_str())).into())
        }
    }
}

fn modifiers(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn emitted_events(output: KeyboardReducerOutput) -> Result<Vec<RecordedEvent>, TestError> {
    match output {
        KeyboardReducerOutput::Buffered => Ok(Vec::new()),
        KeyboardReducerOutput::Emit(events) => Ok(events),
    }
}

#[test]
fn test_normalise_options_default_matches_fixture() -> TestResult {
    // Arrange
    let values = fixture_values()?;
    let expected = NormalizerOptions {
        repeated_key_window_ms: fixture_i64(&values, "repeated_key_window_ms")?,
        duplicate_click_window_ms: fixture_i64(&values, "duplicate_click_window_ms")?,
        duplicate_input_window_ms: fixture_i64(&values, "duplicate_input_window_ms")?,
        multi_click_chain_window_ms: fixture_i64(&values, "multi_click_chain_window_ms")?,
        ineffective_click_radius_px: fixture_f64(&values, "ineffective_click_radius_px")?,
        ineffective_click_window_ms: fixture_i64(&values, "ineffective_click_window_ms")?,
        duplicate_navigation_window_ms: fixture_i64(&values, "duplicate_navigation_window_ms")?,
    };
    let coalesce = fixture_i64(&values, "text_input_coalesce_ms")?;

    // Act
    let defaults = NormalizerOptions::default();
    let reducer_defaults = KeyboardReducerOptions::default();

    // Assert
    assert_eq!(defaults, expected);
    assert_eq!(reducer_defaults.text_input_coalesce_ms, coalesce);
    Ok(())
}

#[test]
fn test_normalise_suppression_reason_strings_are_stable() {
    // Arrange and Act
    let names = [
        SuppressionReason::RepeatedKey.as_str(),
        SuppressionReason::DuplicateClick.as_str(),
        SuppressionReason::DuplicateInput.as_str(),
        SuppressionReason::IneffectiveClick.as_str(),
        SuppressionReason::DuplicateNavigation.as_str(),
        SuppressionReason::SelectionReemission.as_str(),
    ];

    // Assert
    assert_eq!(
        names,
        [
            "repeated_key",
            "duplicate_click",
            "duplicate_input",
            "ineffective_click",
            "duplicate_navigation",
            "selection_reemission",
        ]
    );
}

#[test]
fn test_normalizer_options_accessor_returns_configured_options() {
    // Arrange
    let options = NormalizerOptions {
        repeated_key_window_ms: 11,
        ..NormalizerOptions::default()
    };

    // Act
    let normalizer = EventNormalizer::new(options);

    // Assert
    assert_eq!(normalizer.options(), options);
}

#[test]
fn test_normalizer_repeated_key_within_window_is_suppressed() -> TestResult {
    // Arrange
    let options = NormalizerOptions::default();
    let mut normalizer = EventNormalizer::new(options);
    let first = recorded(normalizer.ingest(key_down(1000, "a")))?;

    // Act
    let decision = normalizer.ingest(key_down(1100, "a"));

    // Assert
    assert_eq!(first.key.as_deref(), Some("a"));
    assert_eq!(suppressed(decision)?, SuppressionReason::RepeatedKey);
    assert_eq!(normalizer.events().len(), 1);
    Ok(())
}

#[test]
fn test_normalizer_repeated_key_at_window_boundary_is_suppressed() -> TestResult {
    // Arrange
    let options = NormalizerOptions::default();
    let mut normalizer = EventNormalizer::new(options);
    let _first = recorded(normalizer.ingest(key_down(1000, "a")))?;

    // Act
    let decision = normalizer.ingest(key_down(1000 + options.repeated_key_window_ms, "a"));

    // Assert
    assert_eq!(suppressed(decision)?, SuppressionReason::RepeatedKey);
    Ok(())
}

#[test]
fn test_normalizer_repeated_key_after_window_is_recorded() -> TestResult {
    // Arrange
    let options = NormalizerOptions::default();
    let mut normalizer = EventNormalizer::new(options);
    let _first = recorded(normalizer.ingest(key_down(1000, "a")))?;

    // Act
    let decision = normalizer.ingest(key_down(1000 + options.repeated_key_window_ms + 1, "a"));

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    assert_eq!(normalizer.events().len(), 2);
    Ok(())
}

#[test]
fn test_normalizer_repeated_key_uses_configured_window() -> TestResult {
    // Arrange
    let options = NormalizerOptions {
        repeated_key_window_ms: 50,
        ..NormalizerOptions::default()
    };
    let mut normalizer = EventNormalizer::new(options);
    let _first = recorded(normalizer.ingest(key_down(1000, "a")))?;

    // Act
    let suppressed_decision = normalizer.ingest(key_down(1050, "a"));
    let recorded_decision = normalizer.ingest(key_down(1101, "a"));

    // Assert
    assert_eq!(
        suppressed(suppressed_decision)?,
        SuppressionReason::RepeatedKey
    );
    assert!(matches!(recorded_decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_repeated_key_different_key_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(key_down(1000, "a")))?;

    // Act
    let decision = normalizer.ingest(key_down(1010, "b"));

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_repeated_key_different_scope_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(key_down(1000, "a")))?;
    let mut second = key_down(1010, "a");
    second.app = Some(other_app());

    // Act
    let decision = normalizer.ingest(second);

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_repeated_key_backward_timestamp_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(key_down(1000, "a")))?;

    // Act
    let decision = normalizer.ingest(key_down(999, "a"));

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_key_up_same_key_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(key_down(1000, "a")))?;

    // Act
    let decision = normalizer.ingest(key_event(EventKind::KeyUp, 1001, "a"));

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_key_down_without_key_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());

    // Act
    let decision = normalizer.ingest(base_event(EventKind::KeyDown, 1000));

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_duplicate_click_within_window_is_suppressed() -> TestResult {
    // Arrange
    let options = NormalizerOptions::default();
    let mut normalizer = EventNormalizer::new(options);
    let first = recorded(normalizer.ingest(click_event(2000, 10.0, 20.0, false)))?;

    // Act
    let decision = normalizer.ingest(click_event(2100, 10.0, 20.0, false));

    // Assert
    assert_eq!(first.click_count, Some(1));
    assert_eq!(suppressed(decision)?, SuppressionReason::DuplicateClick);
    assert_eq!(normalizer.events().len(), 1);
    Ok(())
}

#[test]
fn test_normalizer_duplicate_click_at_window_boundary_is_suppressed() -> TestResult {
    // Arrange
    let options = NormalizerOptions::default();
    let mut normalizer = EventNormalizer::new(options);
    let _first = recorded(normalizer.ingest(click_event(2000, 10.0, 20.0, false)))?;

    // Act
    let decision = normalizer.ingest(click_event(
        2000 + options.duplicate_click_window_ms,
        10.0,
        20.0,
        false,
    ));

    // Assert
    assert_eq!(suppressed(decision)?, SuppressionReason::DuplicateClick);
    Ok(())
}

#[test]
fn test_normalizer_click_after_duplicate_window_enters_chain() -> TestResult {
    // Arrange
    let options = NormalizerOptions::default();
    let mut normalizer = EventNormalizer::new(options);
    let _first = recorded(normalizer.ingest(click_event(2000, 10.0, 20.0, false)))?;

    // Act
    let decision = normalizer.ingest(click_event(
        2000 + options.duplicate_click_window_ms + 1,
        10.0,
        20.0,
        false,
    ));

    // Assert
    let event = recorded(decision)?;
    assert_eq!(event.click_count, Some(2));
    Ok(())
}

#[test]
fn test_normalizer_click_after_chain_window_starts_new_chain() -> TestResult {
    // Arrange
    let options = NormalizerOptions::default();
    let mut normalizer = EventNormalizer::new(options);
    let _first = recorded(normalizer.ingest(click_event(2000, 10.0, 20.0, false)))?;

    // Act
    let decision = normalizer.ingest(click_event(
        2000 + options.multi_click_chain_window_ms + 1,
        10.0,
        20.0,
        false,
    ));

    // Assert
    let event = recorded(decision)?;
    assert_eq!(event.click_count, Some(1));
    Ok(())
}

#[test]
fn test_normalizer_click_on_different_target_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(click_event(2000, 10.0, 20.0, false)))?;
    let mut second = click_event(2010, 11.0, 20.0, false);
    second.target = Some(other_target());

    // Act
    let decision = normalizer.ingest(second);

    // Assert
    let event = recorded(decision)?;
    assert_eq!(event.click_count, Some(1));
    Ok(())
}

#[test]
fn test_normalizer_click_with_different_button_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(click_event(2000, 10.0, 20.0, false)))?;
    let mut second = click_event(2010, 10.0, 20.0, false);
    second.mouse_button = Some("right".to_owned());

    // Act
    let decision = normalizer.ingest(second);

    // Assert
    let event = recorded(decision)?;
    assert_eq!(event.click_count, Some(1));
    Ok(())
}

#[test]
fn test_normalizer_mouse_double_click_duplicate_is_suppressed() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let mut first = click_event(2000, 10.0, 20.0, false);
    first.kind = EventKind::MouseDoubleClick;
    let _first = recorded(normalizer.ingest(first))?;
    let mut second = click_event(2010, 10.0, 20.0, false);
    second.kind = EventKind::MouseDoubleClick;

    // Act
    let decision = normalizer.ingest(second);

    // Assert
    assert_eq!(suppressed(decision)?, SuppressionReason::DuplicateClick);
    Ok(())
}

#[test]
fn test_normalizer_non_click_event_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());

    // Act
    let decision = normalizer.ingest(base_event(EventKind::SessionStarted, 1000));

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_ineffective_click_inside_radius_and_window_is_suppressed() -> TestResult {
    // Arrange
    let options = NormalizerOptions::default();
    let mut normalizer = EventNormalizer::new(options);
    let _first = recorded(normalizer.ingest(click_event(4000, 100.0, 100.0, true)))?;

    // Act
    let decision = normalizer.ingest(click_event(5000, 110.0, 100.0, true));

    // Assert
    assert_eq!(suppressed(decision)?, SuppressionReason::IneffectiveClick);
    assert_eq!(normalizer.events().len(), 1);
    Ok(())
}

#[test]
fn test_normalizer_ineffective_click_at_radius_and_window_boundary_is_suppressed() -> TestResult {
    // Arrange
    let options = NormalizerOptions::default();
    let mut normalizer = EventNormalizer::new(options);
    let _first = recorded(normalizer.ingest(click_event(4000, 100.0, 100.0, true)))?;

    // Act
    let decision = normalizer.ingest(click_event(
        4000 + options.ineffective_click_window_ms,
        100.0 + options.ineffective_click_radius_px,
        100.0,
        true,
    ));

    // Assert
    assert_eq!(suppressed(decision)?, SuppressionReason::IneffectiveClick);
    Ok(())
}

#[test]
fn test_normalizer_ineffective_click_outside_radius_is_recorded() -> TestResult {
    // Arrange
    let options = NormalizerOptions::default();
    let mut normalizer = EventNormalizer::new(options);
    let _first = recorded(normalizer.ingest(click_event(4000, 100.0, 100.0, true)))?;

    // Act
    let decision = normalizer.ingest(click_event(
        4100,
        100.0 + options.ineffective_click_radius_px + 1.0,
        100.0,
        true,
    ));

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_ineffective_click_after_window_is_recorded() -> TestResult {
    // Arrange
    let options = NormalizerOptions::default();
    let mut normalizer = EventNormalizer::new(options);
    let _first = recorded(normalizer.ingest(click_event(4000, 100.0, 100.0, true)))?;

    // Act
    let decision = normalizer.ingest(click_event(
        4000 + options.ineffective_click_window_ms + 1,
        100.0,
        100.0,
        true,
    ));

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_ineffective_click_uses_custom_radius_and_window() -> TestResult {
    // Arrange
    let options = NormalizerOptions {
        duplicate_click_window_ms: 1,
        ineffective_click_radius_px: 5.0,
        ineffective_click_window_ms: 10,
        ..NormalizerOptions::default()
    };
    let mut normalizer = EventNormalizer::new(options);
    let _first = recorded(normalizer.ingest(click_event(4000, 100.0, 100.0, true)))?;

    // Act
    let outside = normalizer.ingest(click_event(4005, 106.0, 100.0, true));
    let too_late = normalizer.ingest(click_event(4016, 106.0, 100.0, true));

    // Assert
    assert!(matches!(outside, NormalizerDecision::Record(_)));
    assert!(matches!(too_late, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_ineffective_click_missing_coordinates_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let mut first = click_event(4000, 100.0, 100.0, true);
    first.x = None;
    let mut second = click_event(4001, 100.0, 100.0, true);
    second.y = None;

    // Act
    let first_decision = normalizer.ingest(first);
    let second_decision = normalizer.ingest(second);

    // Assert
    assert!(matches!(first_decision, NormalizerDecision::Record(_)));
    assert!(matches!(second_decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_ineffective_click_different_app_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(click_event(4000, 100.0, 100.0, true)))?;
    let mut second = click_event(4001, 100.0, 100.0, true);
    second.app = Some(other_app());

    // Act
    let decision = normalizer.ingest(second);

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_ineffective_click_different_window_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(click_event(4000, 100.0, 100.0, true)))?;
    let mut second = click_event(4001, 100.0, 100.0, true);
    second.window = Some(other_window());

    // Act
    let decision = normalizer.ingest(second);

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_noise_non_click_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let mut event = base_event(EventKind::WindowChanged, 4000);
    event.noise = true;
    event.x = Some(100.0);
    event.y = Some(100.0);

    // Act
    let decision = normalizer.ingest(event);

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_duplicate_input_within_window_is_suppressed() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(text_input_event(3000, "hello")))?;

    // Act
    let decision = normalizer.ingest(text_input_event(3100, "hello"));

    // Assert
    assert_eq!(suppressed(decision)?, SuppressionReason::DuplicateInput);
    assert_eq!(normalizer.events().len(), 1);
    Ok(())
}

#[test]
fn test_normalizer_duplicate_input_at_window_boundary_is_suppressed() -> TestResult {
    // Arrange
    let options = NormalizerOptions::default();
    let mut normalizer = EventNormalizer::new(options);
    let _first = recorded(normalizer.ingest(text_input_event(3000, "hello")))?;

    // Act
    let decision = normalizer.ingest(text_input_event(
        3000 + options.duplicate_input_window_ms,
        "hello",
    ));

    // Assert
    assert_eq!(suppressed(decision)?, SuppressionReason::DuplicateInput);
    Ok(())
}

#[test]
fn test_normalizer_duplicate_input_after_window_is_recorded() -> TestResult {
    // Arrange
    let options = NormalizerOptions::default();
    let mut normalizer = EventNormalizer::new(options);
    let _first = recorded(normalizer.ingest(text_input_event(3000, "hello")))?;

    // Act
    let decision = normalizer.ingest(text_input_event(
        3000 + options.duplicate_input_window_ms + 1,
        "hello",
    ));

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_duplicate_input_different_value_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(text_input_event(3000, "hello")))?;

    // Act
    let decision = normalizer.ingest(text_input_event(3010, "world"));

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_duplicate_input_different_scope_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(text_input_event(3000, "hello")))?;
    let mut second = text_input_event(3010, "hello");
    second.target = Some(other_target());

    // Act
    let decision = normalizer.ingest(second);

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_text_input_without_value_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());

    // Act
    let decision = normalizer.ingest(base_event(EventKind::KeyboardTextInput, 3000));

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_duplicate_navigation_within_window_is_suppressed() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let url = "https://example.com/page";
    let _first = recorded(normalizer.ingest(navigation_event(5000, url)))?;

    // Act
    let decision = normalizer.ingest(navigation_event(5100, url));

    // Assert
    assert_eq!(
        suppressed(decision)?,
        SuppressionReason::DuplicateNavigation
    );
    assert_eq!(normalizer.events().len(), 1);
    Ok(())
}

#[test]
fn test_normalizer_duplicate_navigation_window_url_fallback_is_suppressed() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let url = "https://example.com/fallback";
    let mut first = base_event(EventKind::Navigation, 5000);
    first.window = Some(EventWindow {
        title: Some("Main".to_owned()),
        url: Some(url.to_owned()),
    });
    let _first = recorded(normalizer.ingest(first))?;
    let mut second = base_event(EventKind::Navigation, 5010);
    second.window = Some(EventWindow {
        title: Some("Main".to_owned()),
        url: Some(url.to_owned()),
    });

    // Act
    let decision = normalizer.ingest(second);

    // Assert
    assert_eq!(
        suppressed(decision)?,
        SuppressionReason::DuplicateNavigation
    );
    Ok(())
}

#[test]
fn test_normalizer_duplicate_navigation_at_window_boundary_is_suppressed() -> TestResult {
    // Arrange
    let options = NormalizerOptions::default();
    let mut normalizer = EventNormalizer::new(options);
    let url = "https://example.com/page";
    let _first = recorded(normalizer.ingest(navigation_event(5000, url)))?;

    // Act
    let decision = normalizer.ingest(navigation_event(
        5000 + options.duplicate_navigation_window_ms,
        url,
    ));

    // Assert
    assert_eq!(
        suppressed(decision)?,
        SuppressionReason::DuplicateNavigation
    );
    Ok(())
}

#[test]
fn test_normalizer_duplicate_navigation_after_window_is_recorded() -> TestResult {
    // Arrange
    let options = NormalizerOptions::default();
    let mut normalizer = EventNormalizer::new(options);
    let url = "https://example.com/page";
    let _first = recorded(normalizer.ingest(navigation_event(5000, url)))?;

    // Act
    let decision = normalizer.ingest(navigation_event(
        5000 + options.duplicate_navigation_window_ms + 1,
        url,
    ));

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_duplicate_navigation_different_url_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(navigation_event(5000, "https://example.com/a")))?;

    // Act
    let decision = normalizer.ingest(navigation_event(5010, "https://example.com/b"));

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_duplicate_navigation_different_scope_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let url = "https://example.com/page";
    let _first = recorded(normalizer.ingest(navigation_event(5000, url)))?;
    let mut second = navigation_event(5010, url);
    second.window = Some(other_window());

    // Act
    let decision = normalizer.ingest(second);

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_navigation_without_url_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());

    // Act
    let first = normalizer.ingest(base_event(EventKind::Navigation, 5000));
    let second = normalizer.ingest(base_event(EventKind::Navigation, 5001));

    // Assert
    assert!(matches!(first, NormalizerDecision::Record(_)));
    assert!(matches!(second, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_selection_items_reemission_is_suppressed() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(selection_items_event(6000, &["row-1"])))?;

    // Act
    let decision = normalizer.ingest(selection_items_event(6001, &["row-1"]));

    // Assert
    assert_eq!(
        suppressed(decision)?,
        SuppressionReason::SelectionReemission
    );
    assert_eq!(normalizer.events().len(), 1);
    Ok(())
}

#[test]
fn test_normalizer_selection_items_changed_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(selection_items_event(6000, &["row-1"])))?;

    // Act
    let decision = normalizer.ingest(selection_items_event(6001, &["row-2"]));

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_selection_items_different_scope_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(selection_items_event(6000, &["row-1"])))?;
    let mut second = selection_items_event(6001, &["row-1"]);
    second.app = Some(other_app());

    // Act
    let decision = normalizer.ingest(second);

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_selection_value_reemission_is_suppressed() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(selection_value_event(6000, "hello")))?;

    // Act
    let decision = normalizer.ingest(selection_value_event(6001, "hello"));

    // Assert
    assert_eq!(
        suppressed(decision)?,
        SuppressionReason::SelectionReemission
    );
    Ok(())
}

#[test]
fn test_normalizer_selection_value_changed_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(selection_value_event(6000, "hello")))?;

    // Act
    let decision = normalizer.ingest(selection_value_event(6001, "world"));

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_selection_value_different_scope_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let _first = recorded(normalizer.ingest(selection_value_event(6000, "hello")))?;
    let mut second = selection_value_event(6001, "hello");
    second.window = Some(other_window());

    // Act
    let decision = normalizer.ingest(second);

    // Assert
    assert!(matches!(decision, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_selection_without_payload_is_recorded() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());

    // Act
    let first = normalizer.ingest(base_event(EventKind::SelectionChanged, 6000));
    let second = normalizer.ingest(base_event(EventKind::SelectionChanged, 6001));

    // Assert
    assert!(matches!(first, NormalizerDecision::Record(_)));
    assert!(matches!(second, NormalizerDecision::Record(_)));
    Ok(())
}

#[test]
fn test_normalizer_recorded_events_keep_ingest_order() -> TestResult {
    // Arrange
    let mut normalizer = EventNormalizer::new(NormalizerOptions::default());
    let first = base_event(EventKind::WindowChanged, 1000);
    let second = base_event(EventKind::SessionEnded, 2000);

    // Act
    let first_decision = normalizer.ingest(first.clone());
    let second_decision = normalizer.ingest(second.clone());

    // Assert
    assert_eq!(recorded(first_decision)?, first);
    assert_eq!(recorded(second_decision)?, second);
    assert_eq!(normalizer.events(), &[first, second]);
    Ok(())
}

#[test]
fn test_keyboard_options_default_is_fixture_value() -> TestResult {
    // Arrange
    let values = fixture_values()?;

    // Act
    let options = KeyboardReducerOptions::default();

    // Assert
    assert_eq!(
        options.text_input_coalesce_ms,
        fixture_i64(&values, "text_input_coalesce_ms")?
    );
    Ok(())
}

#[test]
fn test_keyboard_reducer_options_accessor_returns_configured_options() {
    // Arrange
    let options = KeyboardReducerOptions {
        text_input_coalesce_ms: 77,
    };

    // Act
    let reducer = KeyboardReducer::new(options);

    // Assert
    assert_eq!(reducer.options(), options);
}

#[test]
fn test_keyboard_reducer_buffers_printable_run_until_flush() -> TestResult {
    // Arrange
    let mut reducer = KeyboardReducer::new(KeyboardReducerOptions::default());
    let target = target();
    let app = app();
    let window = window();

    // Act
    let first = reducer.key_down(
        "a",
        Some("a"),
        &[],
        1000,
        Some(&target),
        Some(&app),
        Some(&window),
        false,
    );
    let second = reducer.key_down(
        "b",
        Some("b"),
        &[],
        1100,
        Some(&target),
        Some(&app),
        Some(&window),
        false,
    );
    let event = reducer
        .flush()
        .ok_or_else(|| io::Error::other("flush emitted no event"))?;

    // Assert
    assert_eq!(emitted_events(first)?, Vec::new());
    assert_eq!(emitted_events(second)?, Vec::new());
    assert_eq!(event.kind, EventKind::KeyboardTextInput);
    assert_eq!(event.source, EventSource::EventTap);
    assert_eq!(event.value.as_deref(), Some("ab"));
    assert_eq!(event.timestamp_ms, 1000);
    assert_eq!(event.target, Some(target));
    assert_eq!(event.app, Some(app));
    assert_eq!(event.window, Some(window));
    assert_eq!(event.secure_input, Some(false));
    Ok(())
}

#[test]
fn test_keyboard_reducer_coalesces_at_window_boundary() -> TestResult {
    // Arrange
    let options = KeyboardReducerOptions::default();
    let mut reducer = KeyboardReducer::new(options);
    let target = target();

    // Act
    let _first = reducer.key_down("a", Some("a"), &[], 1000, Some(&target), None, None, false);
    let second = reducer.key_down(
        "b",
        Some("b"),
        &[],
        1000 + options.text_input_coalesce_ms,
        Some(&target),
        None,
        None,
        false,
    );
    let event = reducer
        .flush()
        .ok_or_else(|| io::Error::other("flush emitted no event"))?;

    // Assert
    assert_eq!(emitted_events(second)?, Vec::new());
    assert_eq!(event.value.as_deref(), Some("ab"));
    Ok(())
}

#[test]
fn test_keyboard_reducer_shift_printable_coalesces() -> TestResult {
    // Arrange
    let mut reducer = KeyboardReducer::new(KeyboardReducerOptions::default());
    let shift = modifiers(&["shift"]);

    // Act
    let _first = reducer.key_down("a", Some("A"), &shift, 1000, None, None, None, false);
    let second = reducer.key_down("b", Some("B"), &shift, 1010, None, None, None, false);
    let event = reducer
        .flush()
        .ok_or_else(|| io::Error::other("flush emitted no event"))?;

    // Assert
    assert_eq!(emitted_events(second)?, Vec::new());
    assert_eq!(event.value.as_deref(), Some("AB"));
    Ok(())
}

#[test]
fn test_keyboard_reducer_flushes_previous_on_window_expiry() -> TestResult {
    // Arrange
    let options = KeyboardReducerOptions::default();
    let mut reducer = KeyboardReducer::new(options);
    let _first = reducer.key_down("a", Some("a"), &[], 1000, None, None, None, false);

    // Act
    let second = reducer.key_down(
        "b",
        Some("b"),
        &[],
        1000 + options.text_input_coalesce_ms + 1,
        None,
        None,
        None,
        false,
    );
    let events = emitted_events(second)?;
    let pending = reducer
        .flush()
        .ok_or_else(|| io::Error::other("flush emitted no event"))?;

    // Assert
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].value.as_deref(), Some("a"));
    assert_eq!(pending.value.as_deref(), Some("b"));
    Ok(())
}

#[test]
fn test_keyboard_reducer_flushes_previous_on_backward_timestamp() -> TestResult {
    // Arrange
    let mut reducer = KeyboardReducer::new(KeyboardReducerOptions::default());
    let _first = reducer.key_down("a", Some("a"), &[], 1000, None, None, None, false);

    // Act
    let second = reducer.key_down("b", Some("b"), &[], 999, None, None, None, false);
    let events = emitted_events(second)?;

    // Assert
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].value.as_deref(), Some("a"));
    Ok(())
}

#[test]
fn test_keyboard_reducer_flushes_previous_on_target_change() -> TestResult {
    // Arrange
    let mut reducer = KeyboardReducer::new(KeyboardReducerOptions::default());
    let first_target = target();
    let second_target = other_target();
    let _first = reducer.key_down(
        "a",
        Some("a"),
        &[],
        1000,
        Some(&first_target),
        None,
        None,
        false,
    );

    // Act
    let second = reducer.key_down(
        "b",
        Some("b"),
        &[],
        1010,
        Some(&second_target),
        None,
        None,
        false,
    );
    let events = emitted_events(second)?;

    // Assert
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].target, Some(first_target));
    Ok(())
}

#[test]
fn test_keyboard_reducer_flushes_previous_on_app_change() -> TestResult {
    // Arrange
    let mut reducer = KeyboardReducer::new(KeyboardReducerOptions::default());
    let first_app = app();
    let second_app = other_app();
    let _first = reducer.key_down(
        "a",
        Some("a"),
        &[],
        1000,
        None,
        Some(&first_app),
        None,
        false,
    );

    // Act
    let second = reducer.key_down(
        "b",
        Some("b"),
        &[],
        1010,
        None,
        Some(&second_app),
        None,
        false,
    );
    let events = emitted_events(second)?;

    // Assert
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].app, Some(first_app));
    Ok(())
}

#[test]
fn test_keyboard_reducer_flushes_previous_on_window_change() -> TestResult {
    // Arrange
    let mut reducer = KeyboardReducer::new(KeyboardReducerOptions::default());
    let first_window = window();
    let second_window = other_window();
    let _first = reducer.key_down(
        "a",
        Some("a"),
        &[],
        1000,
        None,
        None,
        Some(&first_window),
        false,
    );

    // Act
    let second = reducer.key_down(
        "b",
        Some("b"),
        &[],
        1010,
        None,
        None,
        Some(&second_window),
        false,
    );
    let events = emitted_events(second)?;

    // Assert
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].window, Some(first_window));
    Ok(())
}

#[test]
fn test_keyboard_reducer_flushes_previous_on_secure_change() -> TestResult {
    // Arrange
    let mut reducer = KeyboardReducer::new(KeyboardReducerOptions::default());
    let _first = reducer.key_down("a", Some("a"), &[], 1000, None, None, None, false);

    // Act
    let second = reducer.key_down("b", Some("b"), &[], 1010, None, None, None, true);
    let events = emitted_events(second)?;

    // Assert
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].secure_input, Some(false));
    Ok(())
}

#[test]
fn test_keyboard_reducer_secure_flag_is_persisted_on_flush() -> TestResult {
    // Arrange
    let mut reducer = KeyboardReducer::new(KeyboardReducerOptions::default());

    // Act
    let _pending = reducer.key_down("x", Some("x"), &[], 1000, None, None, None, true);
    let event = reducer
        .flush()
        .ok_or_else(|| io::Error::other("flush emitted no event"))?;

    // Assert
    assert_eq!(event.secure_input, Some(true));
    Ok(())
}

#[test]
fn test_keyboard_reducer_flush_emits_pending_event_once() -> TestResult {
    // Arrange
    let mut reducer = KeyboardReducer::new(KeyboardReducerOptions::default());
    let _pending = reducer.key_down("a", Some("a"), &[], 1000, None, None, None, false);

    // Act
    let first = reducer.flush();
    let second = reducer.flush();

    // Assert
    let event = first.ok_or_else(|| io::Error::other("first flush emitted no event"))?;
    assert_eq!(event.value.as_deref(), Some("a"));
    assert_eq!(second, None);
    Ok(())
}

#[test]
fn test_keyboard_reducer_flush_without_pending_returns_none() {
    // Arrange
    let mut reducer = KeyboardReducer::new(KeyboardReducerOptions::default());

    // Act
    let flushed = reducer.flush();

    // Assert
    assert_eq!(flushed, None);
}

#[test]
fn test_keyboard_reducer_shortcut_with_modifiers_emits_shortcut() -> TestResult {
    // Arrange
    let mut reducer = KeyboardReducer::new(KeyboardReducerOptions::default());
    let cmd = modifiers(&["cmd"]);

    // Act
    let output = reducer.key_down("c", None, &cmd, 1000, None, None, None, false);
    let events = emitted_events(output)?;

    // Assert
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, EventKind::KeyboardShortcut);
    assert_eq!(events[0].key.as_deref(), Some("cmd+c"));
    assert_eq!(events[0].keyboard_modifiers, Some(cmd));
    assert_eq!(events[0].value, None);
    Ok(())
}

#[test]
fn test_keyboard_reducer_command_printable_emits_shortcut() -> TestResult {
    // Arrange
    let mut reducer = KeyboardReducer::new(KeyboardReducerOptions::default());
    let cmd = modifiers(&["cmd"]);

    // Act
    let output = reducer.key_down("c", Some("c"), &cmd, 1000, None, None, None, false);
    let events = emitted_events(output)?;

    // Assert
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, EventKind::KeyboardShortcut);
    assert_eq!(events[0].key.as_deref(), Some("cmd+c"));
    Ok(())
}

#[test]
fn test_keyboard_reducer_return_emits_submit() -> TestResult {
    // Arrange
    let mut reducer = KeyboardReducer::new(KeyboardReducerOptions::default());

    // Act
    let output = reducer.key_down("Return", None, &[], 1000, None, None, None, false);
    let events = emitted_events(output)?;

    // Assert
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, EventKind::KeyboardSubmit);
    assert_eq!(events[0].key.as_deref(), Some("Return"));
    assert_eq!(events[0].keyboard_modifiers, None);
    Ok(())
}

#[test]
fn test_keyboard_reducer_return_with_modifier_emits_shortcut() -> TestResult {
    // Arrange
    let mut reducer = KeyboardReducer::new(KeyboardReducerOptions::default());
    let cmd = modifiers(&["cmd"]);

    // Act
    let output = reducer.key_down("Return", None, &cmd, 1000, None, None, None, false);
    let events = emitted_events(output)?;

    // Assert
    assert_eq!(events[0].kind, EventKind::KeyboardShortcut);
    assert_eq!(events[0].key.as_deref(), Some("cmd+Return"));
    Ok(())
}

#[test]
fn test_keyboard_reducer_non_printable_key_emits_shortcut() -> TestResult {
    // Arrange
    let mut reducer = KeyboardReducer::new(KeyboardReducerOptions::default());

    // Act
    let output = reducer.key_down("Escape", None, &[], 1000, None, None, None, false);
    let events = emitted_events(output)?;

    // Assert
    assert_eq!(events[0].kind, EventKind::KeyboardShortcut);
    assert_eq!(events[0].key.as_deref(), Some("Escape"));
    Ok(())
}

#[test]
fn test_keyboard_reducer_empty_printable_is_immediate() -> TestResult {
    // Arrange
    let mut reducer = KeyboardReducer::new(KeyboardReducerOptions::default());

    // Act
    let output = reducer.key_down("a", Some(""), &[], 1000, None, None, None, false);
    let events = emitted_events(output)?;

    // Assert
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, EventKind::KeyboardShortcut);
    Ok(())
}

#[test]
fn test_keyboard_reducer_shortcut_flushes_pending_before_event() -> TestResult {
    // Arrange
    let mut reducer = KeyboardReducer::new(KeyboardReducerOptions::default());
    let _pending = reducer.key_down("a", Some("a"), &[], 1000, None, None, None, false);

    // Act
    let output = reducer.key_down("Return", None, &[], 1010, None, None, None, false);
    let events = emitted_events(output)?;

    // Assert
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].kind, EventKind::KeyboardTextInput);
    assert_eq!(events[0].value.as_deref(), Some("a"));
    assert_eq!(events[1].kind, EventKind::KeyboardSubmit);
    Ok(())
}

#[test]
fn test_keyboard_reducer_key_equivalent_formats_modifiers() {
    // Arrange
    let cmd_shift = modifiers(&["cmd", "shift"]);

    // Act
    let equivalent = KeyboardReducer::key_equivalent("c", &cmd_shift);

    // Assert
    assert_eq!(equivalent, Some("cmd+shift+c".to_owned()));
}

#[test]
fn test_keyboard_reducer_key_equivalent_empty_key_is_none() {
    // Arrange
    let cmd = modifiers(&["cmd"]);

    // Act
    let equivalent = KeyboardReducer::key_equivalent("", &cmd);

    // Assert
    assert_eq!(equivalent, None);
}

#[test]
fn test_keyboard_reducer_key_equivalent_empty_modifiers_is_none() {
    // Act
    let equivalent = KeyboardReducer::key_equivalent("c", &[]);

    // Assert
    assert_eq!(equivalent, None);
}

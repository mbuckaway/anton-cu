// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the accessibility capture contracts.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::TryRecvError;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::clock::{Clock, MockClock};
use crate::observation::bounds::{CaptureBounds, MAX_ATTR_BYTES, MAX_DEPTH};
use crate::observation::truncation::{TruncationReason, TruncationReasons};
use crate::platform::WindowBounds;
use crate::record::event::{
    AXPayload, EventApp, EventKind, EventSource, EventWindow, RecordedEvent, TargetIdentity,
    TextRange,
};
use crate::record::source::{EventSink, RecordingSource};

use super::{
    AXCaptureObserver, AXNotification, AXNotificationEvent, AXSelectionReader, AXTargetResolver,
    AXTreeCapture, AXTreeDiffer, AXWindowSnapshot, AXWindowWatcher, AXWindowWatcherConfig,
    CapturedTree, MAX_AX_PATH_LENGTH, MAX_ITEM_LABEL_LENGTH, MAX_SELECTED_ITEMS,
    MAX_TARGET_FIELD_LENGTH, SelectionSnapshot,
};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn fixed_clock(now: Duration, calls: usize) -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(calls).returning(move || now);
    clock
}

fn clock_values(values: Vec<Duration>) -> MockClock {
    let calls = values.len();
    let mut values = values.into_iter();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(calls)
        .returning(move || values.next().unwrap_or(Duration::MAX));
    clock
}

fn arc_clock(clock: MockClock) -> Arc<dyn Clock> {
    Arc::new(clock)
}

fn snapshot(pid: i32, title: &str, lines: &[&str]) -> AXWindowSnapshot {
    AXWindowSnapshot {
        pid,
        app: Some(EventApp {
            bundle_identifier: Some("com.example.app".to_owned()),
            name: Some("Example".to_owned()),
        }),
        window: Some(EventWindow {
            title: Some(title.to_owned()),
            url: None,
        }),
        lines: lines.iter().map(|line| (*line).to_owned()).collect(),
    }
}

fn watcher(
    config: AXWindowWatcherConfig,
    values: Vec<Duration>,
) -> (AXWindowWatcher, std::sync::mpsc::Receiver<RecordedEvent>) {
    let (sink, receiver) = EventSink::channel();
    let watcher = AXWindowWatcher::new(
        config,
        arc_clock(clock_values(values)),
        sink,
        Box::new(|_pid, _app, _window| false),
    );
    (watcher, receiver)
}

fn selection_reader(snapshot: SelectionSnapshot) -> AXSelectionReader {
    AXSelectionReader::new(Arc::new(move |_pid| snapshot.clone()))
}

fn observer_with(
    snapshot: SelectionSnapshot,
    recorder_pid: i32,
) -> (AXCaptureObserver, std::sync::mpsc::Receiver<RecordedEvent>) {
    let (sink, receiver) = EventSink::channel();
    let observer = AXCaptureObserver::new(sink, recorder_pid, selection_reader(snapshot));
    (observer, receiver)
}

fn over_bound_items() -> Vec<String> {
    let mut items = vec!["ok".to_owned(); MAX_SELECTED_ITEMS + 2];
    if let Some(first) = items.first_mut() {
        *first = "x".repeat(MAX_ITEM_LABEL_LENGTH + 5);
    }
    items
}

fn full_target() -> TargetIdentity {
    TargetIdentity {
        pid: None,
        window_id: None,
        ax_path: Some(vec![1; MAX_AX_PATH_LENGTH + 4]),
        identifier: Some("i".repeat(MAX_TARGET_FIELD_LENGTH + 2)),
        role: Some("AXButton".to_owned()),
        subrole: None,
        title: Some("t".repeat(MAX_TARGET_FIELD_LENGTH + 5)),
        placeholder: None,
        frame: None,
        web_area_url: None,
    }
}

// --- AXTreeDiffer ---------------------------------------------------------

#[test]
fn test_ax_differ_first_capture_is_full_tree_then_diff() {
    // Arrange
    let mut differ = AXTreeDiffer::new();
    let first = vec!["Window Main".to_owned(), "button Save".to_owned()];
    let second = vec!["Window Main".to_owned(), "button Open".to_owned()];

    // Act
    let full = differ.next(&first);
    let diff = differ.next(&second);

    // Assert
    assert_eq!(
        full,
        AXPayload {
            mode: "full".to_owned(),
            text: "Window Main\nbutton Save".to_owned(),
        }
    );
    assert_eq!(
        diff,
        AXPayload {
            mode: "diff".to_owned(),
            text: "- button Save\n+ button Open".to_owned(),
        }
    );
}

#[test]
fn test_ax_differ_unchanged_lines_produce_empty_diff() {
    // Arrange
    let mut differ = AXTreeDiffer::new();
    let lines = vec!["Window Main".to_owned()];
    let _first = differ.next(&lines);

    // Act
    let second = differ.next(&lines);

    // Assert
    assert_eq!(
        second,
        AXPayload {
            mode: "diff".to_owned(),
            text: String::new(),
        }
    );
}

#[test]
fn test_ax_differ_reset_returns_to_full_tree() {
    // Arrange
    let mut differ = AXTreeDiffer::new();
    let lines = vec!["Window Main".to_owned()];
    let _first = differ.next(&lines);

    // Act
    differ.reset();
    let after_reset = differ.next(&lines);

    // Assert
    assert_eq!(after_reset.mode, "full");
}

#[test]
fn test_ax_differ_static_full_tree_and_diff() {
    // Arrange
    let old = vec!["a".to_owned(), "b".to_owned()];
    let new = vec!["b".to_owned(), "c".to_owned()];

    // Act
    let full = AXTreeDiffer::full_tree(&new);
    let diff = AXTreeDiffer::diff(&old, &new);

    // Assert
    assert_eq!((full.mode.as_str(), full.text.as_str()), ("full", "b\nc"));
    assert_eq!(
        (diff.mode.as_str(), diff.text.as_str()),
        ("diff", "- a\n+ c")
    );
}

// --- AXWindowWatcher ------------------------------------------------------

#[test]
fn test_ax_watcher_debounces_until_debounce_elapsed() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (mut watcher, receiver) = watcher(
        AXWindowWatcherConfig {
            debounce_ms: 100,
            max_wait_ms: None,
            min_content_frame_interval_ms: 0,
        },
        vec![
            Duration::ZERO,
            Duration::from_millis(50),
            Duration::from_millis(100),
        ],
    );
    watcher.start();

    // Act
    watcher.notify_changed(snapshot(42, "Main", &["Window Main"]), 1_000);
    watcher.flush_due();
    let early = receiver.try_recv();
    watcher.flush_due();
    let emitted = receiver.try_recv()?;

    // Assert
    assert!(matches!(early, Err(TryRecvError::Empty)));
    assert_eq!(
        (
            emitted.kind,
            emitted.source,
            emitted.timestamp_ms,
            emitted.target.as_ref().and_then(|target| target.pid),
            emitted.ax.as_ref().map(|ax| ax.mode.as_str()),
        ),
        (
            EventKind::WindowChanged,
            EventSource::Accessibility,
            1_000,
            Some(42),
            Some("full"),
        )
    );
    Ok(())
}

#[test]
fn test_ax_watcher_max_wait_reemits_after_wait() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (mut watcher, receiver) = watcher(
        AXWindowWatcherConfig {
            debounce_ms: 100,
            max_wait_ms: Some(200),
            min_content_frame_interval_ms: 0,
        },
        vec![
            Duration::ZERO,
            Duration::from_millis(80),
            Duration::from_millis(160),
            Duration::from_millis(199),
            Duration::from_millis(200),
        ],
    );
    watcher.start();

    // Act
    watcher.notify_changed(snapshot(42, "A", &["one"]), 1);
    watcher.notify_changed(snapshot(42, "B", &["two"]), 2);
    watcher.notify_changed(snapshot(42, "C", &["three"]), 3);
    watcher.flush_due();
    let before_wait = receiver.try_recv();
    watcher.flush_due();
    let emitted = receiver.try_recv()?;

    // Assert
    assert!(matches!(before_wait, Err(TryRecvError::Empty)));
    assert_eq!(
        (
            emitted.timestamp_ms,
            emitted
                .window
                .as_ref()
                .and_then(|window| window.title.as_deref()),
        ),
        (3, Some("C"))
    );
    Ok(())
}

#[test]
fn test_ax_watcher_content_only_throttled_until_interval() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let (mut watcher, receiver) = watcher(
        AXWindowWatcherConfig {
            debounce_ms: 0,
            max_wait_ms: None,
            min_content_frame_interval_ms: 100,
        },
        vec![
            Duration::ZERO,
            Duration::from_millis(20),
            Duration::from_millis(50),
            Duration::from_millis(100),
        ],
    );
    watcher.start();

    // Act
    watcher.notify_changed(snapshot(42, "Main", &["Window Main", "Save"]), 10);
    let first = receiver.try_recv()?;
    watcher.notify_changed(snapshot(42, "Main", &["Window Main", "Open"]), 11);
    watcher.flush_due();
    let throttled = receiver.try_recv();
    watcher.flush_due();
    let deferred = receiver.try_recv()?;

    // Assert
    assert_eq!(first.ax.as_ref().map(|ax| ax.mode.as_str()), Some("full"));
    assert!(matches!(throttled, Err(TryRecvError::Empty)));
    assert_eq!(
        (
            deferred.timestamp_ms,
            deferred
                .ax
                .as_ref()
                .map(|ax| (ax.mode.as_str(), ax.text.as_str())),
        ),
        (11, Some(("diff", "- Save\n+ Open")))
    );
    Ok(())
}

#[test]
fn test_ax_watcher_non_content_change_is_not_throttled() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (mut watcher, receiver) = watcher(
        AXWindowWatcherConfig {
            debounce_ms: 0,
            max_wait_ms: None,
            min_content_frame_interval_ms: 100,
        },
        vec![Duration::ZERO, Duration::from_millis(20)],
    );
    watcher.start();
    watcher.notify_changed(snapshot(42, "Main", &["Window Main", "Save"]), 10);
    let first = receiver.try_recv()?;

    // Act
    watcher.notify_changed(snapshot(42, "Other", &["Window Other", "Save"]), 11);
    let second = receiver.try_recv()?;

    // Assert
    assert_eq!(first.ax.as_ref().map(|ax| ax.mode.as_str()), Some("full"));
    assert_eq!(
        second
            .ax
            .as_ref()
            .map(|ax| (ax.mode.as_str(), ax.text.as_str())),
        Some(("diff", "- Window Main\n+ Window Other"))
    );
    Ok(())
}

#[test]
fn test_ax_watcher_suppression_precheck_skips_emit() {
    // Arrange
    let (sink, receiver) = EventSink::channel();
    let seen = Arc::new(Mutex::new(None));
    let seen_check = Arc::clone(&seen);
    let mut watcher = AXWindowWatcher::new(
        AXWindowWatcherConfig {
            debounce_ms: 0,
            max_wait_ms: None,
            min_content_frame_interval_ms: 0,
        },
        arc_clock(clock_values(vec![Duration::ZERO])),
        sink,
        Box::new(move |pid, app, window| {
            *lock(&seen_check) = Some((
                pid,
                app.and_then(|value| value.bundle_identifier.clone()),
                window.and_then(|value| value.title.clone()),
            ));
            true
        }),
    );
    watcher.start();

    // Act
    watcher.notify_changed(snapshot(42, "Private", &["Window Private"]), 5);
    watcher.flush_due();

    // Assert
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
    assert_eq!(
        lock(&seen).clone(),
        Some((
            42,
            Some("com.example.app".to_owned()),
            Some("Private".to_owned()),
        ))
    );
}

#[test]
fn test_ax_watcher_inactive_ignores_notify_and_flush() {
    // Arrange
    let (sink, receiver) = EventSink::channel();
    let mut watcher = AXWindowWatcher::new(
        AXWindowWatcherConfig {
            debounce_ms: 0,
            max_wait_ms: None,
            min_content_frame_interval_ms: 0,
        },
        Arc::new(MockClock::new()),
        sink,
        Box::new(|_pid, _app, _window| false),
    );

    // Act
    watcher.notify_changed(snapshot(42, "Main", &["Window Main"]), 1);
    watcher.flush_due();
    let inactive = watcher.is_active();
    watcher.start();
    let active = watcher.is_active();
    watcher.stop();

    // Assert
    assert!(!inactive);
    assert!(active);
    assert!(!watcher.is_active());
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn test_ax_watcher_stop_clears_pending_frame() {
    // Arrange
    let (mut watcher, receiver) = watcher(
        AXWindowWatcherConfig {
            debounce_ms: 100,
            max_wait_ms: None,
            min_content_frame_interval_ms: 0,
        },
        vec![Duration::ZERO, Duration::ZERO],
    );
    watcher.start();
    watcher.notify_changed(snapshot(42, "Main", &["Window Main"]), 1);

    // Act
    watcher.stop();
    watcher.start();
    watcher.flush_due();

    // Assert
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn test_ax_watcher_reset_baseline_reemits_full_tree() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (mut watcher, receiver) = watcher(
        AXWindowWatcherConfig {
            debounce_ms: 0,
            max_wait_ms: None,
            min_content_frame_interval_ms: 0,
        },
        vec![Duration::ZERO, Duration::ZERO],
    );
    watcher.start();
    watcher.notify_changed(snapshot(42, "Main", &["Window Main"]), 1);
    let first = receiver.try_recv()?;

    // Act
    watcher.reset_baseline();
    watcher.notify_changed(snapshot(42, "Main", &["Window Main"]), 2);
    let second = receiver.try_recv()?;

    // Assert
    assert_eq!(first.ax.as_ref().map(|ax| ax.mode.as_str()), Some("full"));
    assert_eq!(second.ax.as_ref().map(|ax| ax.mode.as_str()), Some("full"));
    Ok(())
}

#[test]
fn test_ax_watcher_content_only_change_detection() {
    // Arrange
    let same_header = vec!["Window Main".to_owned(), "Save".to_owned()];
    let changed_line = vec!["Window Main".to_owned(), "Open".to_owned()];
    let changed_header = vec!["Window Other".to_owned(), "Save".to_owned()];
    let changed_count = vec![
        "Window Main".to_owned(),
        "Save".to_owned(),
        "Extra".to_owned(),
    ];

    // Act
    let content_only = AXWindowWatcher::is_content_only_change(&same_header, &changed_line);
    let identical = AXWindowWatcher::is_content_only_change(&same_header, &same_header);
    let header = AXWindowWatcher::is_content_only_change(&same_header, &changed_header);
    let count = AXWindowWatcher::is_content_only_change(&same_header, &changed_count);

    // Assert
    assert_eq!(
        (content_only, identical, header, count),
        (true, false, false, false)
    );
}

// --- AXSelectionReader ----------------------------------------------------

#[test]
fn test_ax_selection_reader_event_none_for_empty_selection() {
    // Arrange
    let reader = selection_reader(SelectionSnapshot::default());

    // Act
    let event = reader.event(42, 1);

    // Assert
    assert_eq!(event, None);
}

#[test]
fn test_ax_selection_reader_event_bounds_items_and_range() {
    // Arrange
    let items = over_bound_items();
    let snapshot = SelectionSnapshot {
        target: Some(TargetIdentity {
            pid: Some(42),
            ..TargetIdentity::default()
        }),
        range: Some(TextRange {
            location: 2,
            length: 4,
        }),
        items,
        selected_text: None,
    };
    let reader = selection_reader(snapshot);

    // Act
    let event = reader.event(42, 9);

    // Assert
    let mapped =
        event.unwrap_or_else(|| RecordedEvent::new(EventKind::KeyDown, EventSource::EventTap, 0));
    assert_eq!(
        (
            mapped.kind,
            mapped.source,
            mapped.selected_items.as_ref().map(Vec::len),
            mapped
                .selected_items
                .as_ref()
                .and_then(|values| values.first())
                .map(|label| label.chars().count()),
            mapped.selected_range,
            mapped.target.as_ref().and_then(|target| target.pid),
        ),
        (
            EventKind::SelectionChanged,
            EventSource::Accessibility,
            Some(MAX_SELECTED_ITEMS),
            Some(MAX_ITEM_LABEL_LENGTH),
            Some(TextRange {
                location: 2,
                length: 4,
            }),
            Some(42),
        )
    );
}

#[test]
fn test_ax_selection_reader_event_keeps_small_selected_text() {
    // Arrange
    let reader = selection_reader(SelectionSnapshot {
        selected_text: Some("hello".to_owned()),
        ..SelectionSnapshot::default()
    });

    // Act
    let event = reader.event(42, 1);

    // Assert
    assert_eq!(
        event.and_then(|event| event.value),
        Some("hello".to_owned())
    );
}

#[test]
fn test_ax_selection_reader_event_bounds_ascii_selected_text() {
    // Arrange
    let long = "a".repeat(MAX_ATTR_BYTES + 4);
    let reader = selection_reader(SelectionSnapshot {
        selected_text: Some(long),
        ..SelectionSnapshot::default()
    });

    // Act
    let event = reader.event(42, 1);

    // Assert
    assert_eq!(
        event.and_then(|event| event.value).map(|value| value.len()),
        Some(MAX_ATTR_BYTES)
    );
}

#[test]
fn test_ax_selection_reader_event_bounds_multibyte_selected_text() {
    // Arrange
    let mut long = "a".repeat(MAX_ATTR_BYTES - 1);
    long.push('é');
    let reader = selection_reader(SelectionSnapshot {
        selected_text: Some(long),
        ..SelectionSnapshot::default()
    });

    // Act
    let event = reader.event(42, 1);

    // Assert
    assert_eq!(
        event.and_then(|event| event.value).map(|value| value.len()),
        Some(MAX_ATTR_BYTES - 1)
    );
}

#[test]
fn test_ax_selection_reader_event_items_only() {
    // Arrange
    let reader = selection_reader(SelectionSnapshot {
        items: vec!["alpha".to_owned()],
        ..SelectionSnapshot::default()
    });

    // Act
    let event = reader.event(42, 4);

    // Assert
    assert_eq!(
        event.map(|value| (value.value, value.selected_range, value.selected_items,)),
        Some((None, None, Some(vec!["alpha".to_owned()])))
    );
}

#[test]
fn test_ax_selection_reader_items_event_none_when_empty() {
    // Arrange
    let reader = selection_reader(SelectionSnapshot::default());

    // Act
    let event = reader.items_event(42, 1);

    // Assert
    assert_eq!(event, None);
}

#[test]
fn test_ax_selection_reader_items_event_bounds_items() {
    // Arrange
    let items = over_bound_items();
    let reader = selection_reader(SelectionSnapshot {
        target: Some(TargetIdentity {
            pid: Some(42),
            ..TargetIdentity::default()
        }),
        range: Some(TextRange {
            location: 1,
            length: 1,
        }),
        items,
        selected_text: Some("ignored".to_owned()),
    });

    // Act
    let event = reader.items_event(42, 3);

    // Assert
    let mapped =
        event.unwrap_or_else(|| RecordedEvent::new(EventKind::KeyDown, EventSource::EventTap, 0));
    assert_eq!(
        (
            mapped.kind,
            mapped.selected_items.as_ref().map(Vec::len),
            mapped
                .selected_items
                .as_ref()
                .and_then(|values| values.first())
                .map(|label| label.chars().count()),
            mapped.selected_range,
            mapped.value,
            mapped.target.as_ref().and_then(|target| target.pid),
        ),
        (
            EventKind::SelectionChanged,
            Some(MAX_SELECTED_ITEMS),
            Some(MAX_ITEM_LABEL_LENGTH),
            None,
            None,
            Some(42),
        )
    );
}

#[test]
fn test_ax_selection_reader_limits_are_exposed() {
    // Arrange
    let expected = (MAX_SELECTED_ITEMS, MAX_ITEM_LABEL_LENGTH);

    // Act
    let limits = (
        AXSelectionReader::max_selected_items(),
        AXSelectionReader::max_item_label_length(),
    );

    // Assert
    assert_eq!(limits, expected);
}

// --- AXTargetResolver -----------------------------------------------------

fn resolver_with(
    focused: impl Fn(i32, Option<u32>) -> Option<TargetIdentity> + Send + Sync + 'static,
    at_point: impl Fn(f64, f64, Option<i32>, Option<u32>) -> Option<TargetIdentity>
    + Send
    + Sync
    + 'static,
    frame: impl Fn(Option<u32>) -> Option<WindowBounds> + Send + Sync + 'static,
    recorder_pid: i32,
) -> AXTargetResolver {
    AXTargetResolver::new(
        Arc::new(focused),
        Arc::new(at_point),
        Arc::new(frame),
        recorder_pid,
    )
}

#[test]
fn test_ax_target_resolver_focused_bounds_fields_and_fills_hints() {
    // Arrange
    let resolver = resolver_with(
        move |_pid, _window| Some(full_target()),
        |_x, _y, _pid, _window| None,
        |_window| None,
        4_242,
    );

    // Act
    let target = resolver.focused(42, Some(9));

    // Assert
    assert_eq!(
        target.map(|value| (
            value.pid,
            value.window_id,
            value.ax_path.as_ref().map(Vec::len),
            value.identifier.as_ref().map(|text| text.chars().count()),
            value.title.as_ref().map(|text| text.chars().count()),
            value.role,
        )),
        Some((
            Some(42),
            Some(9),
            Some(MAX_AX_PATH_LENGTH),
            Some(MAX_TARGET_FIELD_LENGTH),
            Some(MAX_TARGET_FIELD_LENGTH),
            Some("AXButton".to_owned()),
        ))
    );
}

#[test]
fn test_ax_target_resolver_focused_preserves_present_fields() {
    // Arrange
    let resolver = resolver_with(
        |_pid, _window| {
            Some(TargetIdentity {
                pid: Some(7),
                window_id: Some(8),
                ax_path: Some(vec![1, 2]),
                identifier: Some("id".to_owned()),
                role: Some("AXTextField".to_owned()),
                ..TargetIdentity::default()
            })
        },
        |_x, _y, _pid, _window| None,
        |_window| None,
        4_242,
    );

    // Act
    let target = resolver.focused(42, Some(9));

    // Assert
    assert_eq!(
        target.map(|value| (
            value.pid,
            value.window_id,
            value.ax_path,
            value.identifier,
            value.role,
        )),
        Some((
            Some(7),
            Some(8),
            Some(vec![1, 2]),
            Some("id".to_owned()),
            Some("AXTextField".to_owned()),
        ))
    );
}

#[test]
fn test_ax_target_resolver_focused_rejects_recorder_pid_without_reading() {
    // Arrange
    let called = Arc::new(AtomicBool::new(false));
    let called_reader = Arc::clone(&called);
    let resolver = resolver_with(
        move |_pid, _window| {
            called_reader.store(true, Ordering::SeqCst);
            Some(full_target())
        },
        |_x, _y, _pid, _window| None,
        |_window| None,
        4_242,
    );

    // Act
    let target = resolver.focused(4_242, None);

    // Assert
    assert_eq!(target, None);
    assert!(!called.load(Ordering::SeqCst));
}

#[test]
fn test_ax_target_resolver_focused_none_when_reader_returns_none() {
    // Arrange
    let resolver = resolver_with(
        |_pid, _window| None,
        |_x, _y, _pid, _window| None,
        |_window| None,
        4_242,
    );

    // Act
    let target = resolver.focused(42, None);

    // Assert
    assert_eq!(target, None);
}

#[test]
fn test_ax_target_resolver_resolve_at_bounds_and_rejects_recorder() {
    // Arrange
    let resolver = resolver_with(
        |_pid, _window| None,
        |_x, _y, _pid, _window| Some(full_target()),
        |_window| None,
        4_242,
    );

    // Act
    let target = resolver.resolve_at(1.0, 2.0, Some(5), Some(6));
    let rejected = resolver.resolve_at(1.0, 2.0, Some(4_242), Some(6));

    // Assert
    assert_eq!(
        target.map(|value| (
            value.pid,
            value.window_id,
            value.title.as_ref().map(|text| text.chars().count()),
        )),
        Some((Some(5), Some(6), Some(MAX_TARGET_FIELD_LENGTH)))
    );
    assert_eq!(rejected, None);
}

#[test]
fn test_ax_target_resolver_resolve_at_none_when_reader_returns_none() {
    // Arrange
    let resolver = resolver_with(
        |_pid, _window| None,
        |_x, _y, _pid, _window| None,
        |_window| None,
        4_242,
    );

    // Act
    let target = resolver.resolve_at(1.0, 2.0, None, None);

    // Assert
    assert_eq!(target, None);
}

#[test]
fn test_ax_target_resolver_window_frame_forwards() {
    // Arrange
    let bounds = WindowBounds {
        x: 1.0,
        y: 2.0,
        width: 30.0,
        height: 40.0,
    };
    let resolver = resolver_with(
        |_pid, _window| None,
        |_x, _y, _pid, _window| None,
        move |_window| Some(bounds),
        4_242,
    );

    // Act
    let frame = resolver.window_frame(Some(3));

    // Assert
    assert_eq!(frame, Some(bounds));
}

// --- AXTreeCapture --------------------------------------------------------

#[test]
fn test_ax_tree_capture_accepts_within_bounds() {
    // Arrange
    let clock = fixed_clock(Duration::ZERO, 2);
    let mut capture = AXTreeCapture::new(&clock, CaptureBounds::DEFAULT);

    // Act
    let accepted = capture.visit(0, "line");

    // Assert
    assert!(accepted);
    assert_eq!(capture.lines().first().map(String::as_str), Some("line"));
    assert_eq!(capture.node_count(), 1);
    assert_eq!(capture.reasons().len(), 0);
    assert!(!capture.is_stopped());
    assert_eq!(capture.truncation_reason(), None);
}

#[test]
fn test_ax_tree_capture_node_cap_stops_capture() {
    // Arrange
    let clock = fixed_clock(Duration::ZERO, 3);
    let bounds = CaptureBounds {
        max_nodes: 1,
        max_depth: MAX_DEPTH,
        max_attr_bytes: MAX_ATTR_BYTES,
        deadline: Duration::from_secs(5),
    };
    let mut capture = AXTreeCapture::new(&clock, bounds);

    // Act
    let first = capture.visit(0, "one");
    let second = capture.visit(0, "two");
    let third = capture.visit(0, "three");

    // Assert
    assert_eq!((first, second, third), (true, false, false));
    assert_eq!(capture.lines().len(), 1);
    assert_eq!(capture.reasons().labels(), vec!["node_cap"]);
    assert!(capture.is_stopped());
    assert_eq!(capture.truncation_reason(), Some(TruncationReason::NodeCap));
}

#[test]
fn test_ax_tree_capture_depth_cap_skips_deep_node_and_continues() {
    // Arrange
    let clock = fixed_clock(Duration::ZERO, 4);
    let mut capture = AXTreeCapture::new(&clock, CaptureBounds::DEFAULT);

    // Act
    let shallow = capture.visit(MAX_DEPTH, "ok");
    let deep = capture.visit(MAX_DEPTH + 1, "deep");
    let sibling = capture.visit(0, "sibling");

    // Assert
    assert_eq!((shallow, deep, sibling), (true, false, true));
    assert_eq!(capture.lines().len(), 2);
    assert_eq!(capture.reasons().labels(), vec!["depth_cap"]);
    assert!(!capture.is_stopped());
    assert_eq!(
        capture.truncation_reason(),
        Some(TruncationReason::DepthCap)
    );
}

#[test]
fn test_ax_tree_capture_byte_cap_stops_capture() {
    // Arrange
    let clock = fixed_clock(Duration::ZERO, 3);
    let bounds = CaptureBounds {
        max_nodes: 10,
        max_depth: MAX_DEPTH,
        max_attr_bytes: 5,
        deadline: Duration::from_secs(5),
    };
    let mut capture = AXTreeCapture::new(&clock, bounds);

    // Act
    let first = capture.visit(0, "abc");
    let second = capture.visit(0, "def");
    let third = capture.visit(0, "");

    // Assert
    assert_eq!((first, second, third), (true, false, false));
    assert_eq!(capture.reasons().labels(), vec!["byte_cap"]);
    assert!(capture.is_stopped());
    assert_eq!(capture.truncation_reason(), Some(TruncationReason::ByteCap));
}

#[test]
fn test_ax_tree_capture_time_cap_stops_capture() {
    // Arrange
    let clock = clock_values(vec![Duration::ZERO, Duration::from_secs(5)]);
    let mut capture = AXTreeCapture::new(&clock, CaptureBounds::DEFAULT);

    // Act
    let first = capture.visit(0, "late");
    let second = capture.visit(0, "later");

    // Assert
    assert_eq!((first, second), (false, false));
    assert_eq!(capture.reasons().labels(), vec!["time_cap"]);
    assert_eq!(capture.truncation_reason(), Some(TruncationReason::TimeCap));
}

#[test]
fn test_ax_captured_tree_truncation_reason_none_and_some() {
    // Arrange
    let mut reasons = TruncationReasons::new();
    let _ = reasons.insert(TruncationReason::NodeCap);
    let clean = CapturedTree {
        lines: Vec::new(),
        reasons: TruncationReasons::new(),
    };
    let truncated = CapturedTree {
        lines: vec!["node".to_owned()],
        reasons,
    };

    // Act
    let clean_reason = clean.truncation_reason();
    let truncated_reason = truncated.truncation_reason();

    // Assert
    assert_eq!(clean_reason, None);
    assert_eq!(truncated_reason, Some(TruncationReason::NodeCap));
}

// --- AXNotification and AXCaptureObserver ---------------------------------

#[test]
fn test_ax_notification_names_round_trip() {
    // Arrange
    let names: Vec<&str> = AXNotification::ALL
        .iter()
        .map(|value| value.as_str())
        .collect();

    // Act
    let round: Vec<AXNotification> = names
        .iter()
        .filter_map(|name| AXNotification::from_name(name))
        .collect();
    let unknown = AXNotification::from_name("AXNotANotification");

    // Assert
    assert_eq!(
        names,
        vec![
            "AXWindowCreated",
            "AXFocusedWindowChanged",
            "AXMainWindowChanged",
            "AXTitleChanged",
            "AXSelectedTextChanged",
            "AXSelectedChildrenChanged",
            "AXValueChanged",
            "AXFocusedUIElementChanged",
        ]
    );
    assert_eq!(round, AXNotification::ALL.to_vec());
    assert_eq!(unknown, None);
}

#[test]
fn test_ax_capture_observer_start_stop_and_observe() {
    // Arrange
    let (mut observer, _receiver) = observer_with(SelectionSnapshot::default(), 4_242);

    // Act
    let before = observer.is_active();
    let started = observer.start();
    let active_after_start = observer.is_active();
    observer.set_observed_pid(Some(7));
    let observed = observer.observed_pid();
    observer.set_observed_pid(None);
    let cleared = observer.observed_pid();
    let recorder_pid = observer.recorder_pid();
    observer.stop();
    let stopped = observer.is_active();
    observer.stop();

    // Assert
    assert!(!before);
    assert_eq!(started, Ok(()));
    assert!(active_after_start);
    assert_eq!(observed, Some(7));
    assert_eq!(cleared, None);
    assert_eq!(recorder_pid, 4_242);
    assert!(!stopped);
}

#[test]
fn test_ax_capture_observer_handles_selected_text_notification()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (mut observer, receiver) = observer_with(
        SelectionSnapshot {
            range: Some(TextRange {
                location: 1,
                length: 2,
            }),
            ..SelectionSnapshot::default()
        },
        4_242,
    );
    assert_eq!(observer.start(), Ok(()));

    // Act
    let handled = observer.handle_notification(AXNotificationEvent {
        pid: 42,
        notification: AXNotification::SelectedTextChanged,
        timestamp_ms: 9,
    });
    let received = receiver.recv()?;

    // Assert
    assert!(handled);
    assert_eq!(
        (
            received.kind,
            received.timestamp_ms,
            received.selected_range
        ),
        (
            EventKind::SelectionChanged,
            9,
            Some(TextRange {
                location: 1,
                length: 2,
            }),
        )
    );
    Ok(())
}

#[test]
fn test_ax_capture_observer_handle_notification_with_enriches_recorded_selection()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (mut observer, receiver) = observer_with(
        SelectionSnapshot {
            range: Some(TextRange {
                location: 0,
                length: 2,
            }),
            ..SelectionSnapshot::default()
        },
        4_242,
    );
    assert_eq!(observer.start(), Ok(()));

    // Act
    let handled = observer.handle_notification_with(
        AXNotificationEvent {
            pid: 42,
            notification: AXNotification::SelectedTextChanged,
            timestamp_ms: 13,
        },
        |recorded| {
            recorded.app = Some(EventApp {
                bundle_identifier: Some("com.example.app".to_owned()),
                name: Some("Example".to_owned()),
            });
            recorded.window = Some(EventWindow {
                title: Some("Mail".to_owned()),
                url: None,
            });
        },
    );
    let received = receiver.recv()?;

    // Assert
    assert!(handled);
    assert_eq!(
        (
            received.kind,
            received.app.and_then(|app| app.bundle_identifier),
            received.window.and_then(|window| window.title),
        ),
        (
            EventKind::SelectionChanged,
            Some("com.example.app".to_owned()),
            Some("Mail".to_owned()),
        )
    );
    Ok(())
}

#[test]
fn test_ax_capture_observer_handle_notification_with_skips_enrich_for_non_selection() {
    // Arrange
    let (mut observer, receiver) = observer_with(
        SelectionSnapshot {
            range: Some(TextRange {
                location: 0,
                length: 2,
            }),
            ..SelectionSnapshot::default()
        },
        4_242,
    );
    assert_eq!(observer.start(), Ok(()));
    let enriched = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&enriched);

    // Act
    let handled = observer.handle_notification_with(
        AXNotificationEvent {
            pid: 42,
            notification: AXNotification::TitleChanged,
            timestamp_ms: 13,
        },
        |_| {
            flag.store(true, Ordering::SeqCst);
        },
    );

    // Assert
    assert!(!handled);
    assert!(!enriched.load(Ordering::SeqCst));
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn test_ax_capture_observer_handles_selected_children_notification()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (mut observer, receiver) = observer_with(
        SelectionSnapshot {
            items: vec!["one".to_owned()],
            ..SelectionSnapshot::default()
        },
        4_242,
    );
    assert_eq!(observer.start(), Ok(()));

    // Act
    let handled = observer.handle_notification(AXNotificationEvent {
        pid: 42,
        notification: AXNotification::SelectedChildrenChanged,
        timestamp_ms: 11,
    });
    let received = receiver.recv()?;

    // Assert
    assert!(handled);
    assert_eq!(received.selected_items, Some(vec!["one".to_owned()]));
    Ok(())
}

#[test]
fn test_ax_capture_observer_inactive_rejects_notification() {
    // Arrange
    let (observer, receiver) = observer_with(
        SelectionSnapshot {
            range: Some(TextRange {
                location: 0,
                length: 1,
            }),
            ..SelectionSnapshot::default()
        },
        4_242,
    );

    // Act
    let handled = observer.handle_notification(AXNotificationEvent {
        pid: 42,
        notification: AXNotification::SelectedTextChanged,
        timestamp_ms: 1,
    });

    // Assert
    assert!(!handled);
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn test_ax_capture_observer_self_pid_rejected() {
    // Arrange
    let (mut observer, receiver) = observer_with(
        SelectionSnapshot {
            range: Some(TextRange {
                location: 0,
                length: 1,
            }),
            ..SelectionSnapshot::default()
        },
        4_242,
    );
    assert_eq!(observer.start(), Ok(()));

    // Act
    let handled = observer.handle_notification(AXNotificationEvent {
        pid: 4_242,
        notification: AXNotification::SelectedTextChanged,
        timestamp_ms: 1,
    });

    // Assert
    assert!(!handled);
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn test_ax_capture_observer_ignores_non_selection_notification() {
    // Arrange
    let (mut observer, receiver) = observer_with(
        SelectionSnapshot {
            range: Some(TextRange {
                location: 0,
                length: 1,
            }),
            ..SelectionSnapshot::default()
        },
        4_242,
    );
    assert_eq!(observer.start(), Ok(()));

    // Act
    let handled = observer.handle_notification(AXNotificationEvent {
        pid: 42,
        notification: AXNotification::TitleChanged,
        timestamp_ms: 1,
    });

    // Assert
    assert!(!handled);
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn test_ax_capture_observer_empty_selection_returns_false() {
    // Arrange
    let (mut observer, receiver) = observer_with(SelectionSnapshot::default(), 4_242);
    assert_eq!(observer.start(), Ok(()));

    // Act
    let handled = observer.handle_notification(AXNotificationEvent {
        pid: 42,
        notification: AXNotification::SelectedTextChanged,
        timestamp_ms: 1,
    });

    // Assert
    assert!(!handled);
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn test_ax_capture_observer_closed_sink_returns_false() {
    // Arrange
    let (sink, receiver) = EventSink::channel();
    drop(receiver);
    let mut observer = AXCaptureObserver::new(
        sink,
        4_242,
        selection_reader(SelectionSnapshot {
            range: Some(TextRange {
                location: 0,
                length: 1,
            }),
            ..SelectionSnapshot::default()
        }),
    );
    assert_eq!(observer.start(), Ok(()));

    // Act
    let handled = observer.handle_notification(AXNotificationEvent {
        pid: 42,
        notification: AXNotification::SelectedTextChanged,
        timestamp_ms: 1,
    });

    // Assert
    assert!(!handled);
}

#[test]
fn test_ax_capture_observer_arm_replaces_sink_and_stop_releases_it()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (mut observer, old_receiver) = observer_with(
        SelectionSnapshot {
            range: Some(TextRange {
                location: 0,
                length: 1,
            }),
            ..SelectionSnapshot::default()
        },
        4_242,
    );
    let (new_sink, new_receiver) = EventSink::channel();
    observer.arm(new_sink);
    let started = observer.start();
    let notification = AXNotificationEvent {
        pid: 42,
        notification: AXNotification::SelectedTextChanged,
        timestamp_ms: 3,
    };

    // Act
    let handled_after_arm = observer.handle_notification(notification);
    let received = new_receiver.recv()?;
    let old_empty = old_receiver.try_recv();
    observer.stop();
    let handled_after_stop = observer.handle_notification(notification);

    // Assert
    assert_eq!(started, Ok(()));
    assert!(handled_after_arm);
    assert_eq!(received.kind, EventKind::SelectionChanged);
    assert!(matches!(old_empty, Err(TryRecvError::Disconnected)));
    assert!(!handled_after_stop);
    Ok(())
}

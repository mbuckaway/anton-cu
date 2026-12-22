// SPDX-License-Identifier: LicenseRef-Proprietary

//! Integration RT76 capture-source selectors: `rec01` and `rec02`.
//!
//! Every test injects the platform seams and a mock clock, so the default
//! gate runs without an event tap, an Accessibility grant or a real wait.

use std::io;
use std::sync::mpsc::TryRecvError;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use cu_core::clock::{Clock, MockClock};
use cu_core::observation::bounds::{MAX_ATTR_BYTES, MAX_DEPTH, MAX_NODES, TRAVERSAL_DEADLINE};
use cu_core::observation::truncation::TruncationReason;
use cu_core::record::ax::{
    AXNotification, AXTreeCapture, AXWindowSnapshot, AXWindowWatcher, AXWindowWatcherConfig,
    CapturedTree, MAX_AX_PATH_LENGTH, MAX_ITEM_LABEL_LENGTH, MAX_SELECTED_ITEMS,
    MAX_TARGET_FIELD_LENGTH, SelectionSnapshot,
};
use cu_core::record::event::{
    EventApp, EventKind, EventSource, EventWindow, TargetIdentity, TextRange,
};
use cu_core::record::source::{EventSink, RecordingSource, SourceError};
use cu_core::record::tap::{EventTapRecorder, SyntheticEvent, TapEventType};
use cu_macos::record::{
    AxNotificationCallback, AxObserverSeams, MacAXCaptureObserver, MacEventTapRecorder,
    ObserverHandle, TapCallback, TapHandle, TapSeams,
};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn require<T>(value: Option<T>, message: &str) -> Result<T, io::Error> {
    value.ok_or_else(|| io::Error::other(message))
}

fn fixed_clock(now: Duration, calls: usize) -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(calls).returning(move || now);
    clock
}

fn fixed_seam_clock(now: Duration, calls: usize) -> Arc<dyn Clock + Send + Sync> {
    Arc::new(fixed_clock(now, calls))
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

fn tap_seams(
    calls: Arc<Mutex<Vec<&'static str>>>,
    captured: Arc<Mutex<Option<TapCallback>>>,
) -> TapSeams {
    let create_calls = Arc::clone(&calls);
    let stop_calls = Arc::clone(&calls);
    let post_calls = Arc::clone(&calls);
    let warp_calls = Arc::clone(&calls);
    TapSeams {
        create_tap: Arc::new(move |_mask, callback| {
            lock(&create_calls).push("create");
            *lock(&captured) = Some(callback);
            Some(TapHandle::new(7))
        }),
        stop_tap: Arc::new(move |_handle| {
            lock(&stop_calls).push("stop");
        }),
        post_global: Arc::new(move |_event| {
            lock(&post_calls).push("post");
            Ok(())
        }),
        warp_cursor: Arc::new(move |_x, _y| {
            lock(&warp_calls).push("warp");
            Ok(())
        }),
    }
}

fn failing_tap_seams() -> TapSeams {
    TapSeams {
        create_tap: Arc::new(|_mask, _callback| None),
        stop_tap: Arc::new(|_handle| {}),
        post_global: Arc::new(|_event| Err(cu_core::platform::PlatformError::Denied)),
        warp_cursor: Arc::new(|_x, _y| Err(cu_core::platform::PlatformError::Denied)),
    }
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

type SuppressionFn = dyn Fn(i32, Option<&EventApp>, Option<&EventWindow>) -> bool + Send;

fn no_suppression() -> Box<SuppressionFn> {
    Box::new(|_pid, _app, _window| false)
}

fn synthetic_lines(count: usize) -> Vec<(usize, String)> {
    (0..count)
        .map(|index| (0, format!("node {index}")))
        .collect()
}

fn over_bound_items() -> Vec<String> {
    let mut items: Vec<String> = vec!["ok".to_owned(); MAX_SELECTED_ITEMS + 3];
    if let Some(first) = items.get_mut(0) {
        *first = "x".repeat(MAX_ITEM_LABEL_LENGTH + 7);
    }
    items
}

fn over_bound_target() -> TargetIdentity {
    TargetIdentity {
        pid: None,
        window_id: None,
        ax_path: Some(vec![1; MAX_AX_PATH_LENGTH + 5]),
        identifier: Some("i".repeat(MAX_TARGET_FIELD_LENGTH + 3)),
        role: Some("AXButton".to_owned()),
        subrole: None,
        title: Some("t".repeat(MAX_TARGET_FIELD_LENGTH + 9)),
        placeholder: None,
        frame: None,
        web_area_url: None,
    }
}

fn base_ax_seams() -> AxObserverSeams {
    let clock: Arc<dyn Clock + Send + Sync> = Arc::new(MockClock::new());
    AxObserverSeams {
        create_observer: Arc::new(|_pid, _callback| Some(ObserverHandle::new(1))),
        add_notification: Arc::new(|_handle, _notification| true),
        stop_observer: Arc::new(|_handle| {}),
        read_selection: Arc::new(|_pid| SelectionSnapshot::default()),
        resolve_focused: Arc::new(|_pid, _window| None),
        resolve_at: Arc::new(|_x, _y, _pid, _window| None),
        window_frame: Arc::new(|_window| None),
        capture_lines: Arc::new(|_pid, _window| Vec::new()),
        clock,
    }
}

fn selection_snapshot() -> SelectionSnapshot {
    SelectionSnapshot {
        target: None,
        range: Some(TextRange {
            location: 5,
            length: 3,
        }),
        items: over_bound_items(),
        selected_text: None,
    }
}

fn captured_callback(captured: &Arc<Mutex<Option<TapCallback>>>) -> Result<TapCallback, io::Error> {
    let slot = lock(captured).clone();
    require(slot, "the tap seam captured no callback")
}

fn captured_notification_callback(
    captured: &Arc<Mutex<Option<AxNotificationCallback>>>,
) -> Result<AxNotificationCallback, io::Error> {
    let slot = lock(captured).clone();
    require(slot, "the observer seam captured no callback")
}

#[test]
fn rec01_event_tap_recorder() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: synthetic events through the injected tap seams over one sink.
    let calls = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::new(Mutex::new(None));
    let (sink, receiver) = EventSink::channel();
    let mut recorder = MacEventTapRecorder::with_seams(
        sink.clone(),
        4_242,
        tap_seams(Arc::clone(&calls), Arc::clone(&captured)),
    );

    // Act: start the recorder and exercise the callback path.
    assert_eq!(recorder.start(), Ok(()));
    let callback = captured_callback(&captured)?;
    let mouse = SyntheticEvent {
        pid: 100,
        x: Some(10.0),
        y: Some(20.0),
        click_count: Some(2),
        timestamp_ms: 1_234,
        ..SyntheticEvent::default()
    };
    callback(TapEventType::LEFT_MOUSE_DOWN, mouse.clone());
    let mapped = receiver.try_recv()?;

    // Assert: the mapped event carries the right kind, source and fields.
    assert_eq!(
        (mapped.kind, mapped.source),
        (EventKind::MouseClick, EventSource::EventTap)
    );
    assert_eq!(
        (mapped.x, mapped.y, mapped.click_count, mapped.timestamp_ms),
        (Some(10.0), Some(20.0), Some(2), 1_234)
    );
    assert_eq!(mapped.mouse_button.as_deref(), Some("left"));

    // Act: an unrecorded type and a recorder-pid event.
    callback(TapEventType::from_raw(0x99), mouse.clone());
    let key = SyntheticEvent {
        pid: 100,
        key: Some("a".to_owned()),
        timestamp_ms: 50,
        ..SyntheticEvent::default()
    };
    callback(TapEventType::KEY_DOWN, key);
    let keyed = receiver.try_recv()?;

    // Assert: key kind/source, no event for the unrecorded type, self-pid dropped.
    assert_eq!(
        (keyed.kind, keyed.source, keyed.key.as_deref()),
        (EventKind::KeyDown, EventSource::EventTap, Some("a"))
    );
    let self_event = SyntheticEvent {
        pid: 4_242,
        key: Some("hidden".to_owned()),
        timestamp_ms: 75,
        ..SyntheticEvent::default()
    };
    callback(TapEventType::KEY_DOWN, self_event.clone());
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));

    let (core_sink, _core_receiver) = EventSink::channel();
    let core = EventTapRecorder::with_recorder_pid(core_sink, 4_242);
    assert_eq!(core.map(TapEventType::from_raw(0x99), &mouse), None);
    assert_eq!(core.map(TapEventType::KEY_DOWN, &self_event), None);

    // Act: stop the recorder twice.
    recorder.stop();
    recorder.stop();

    // Assert: one create and one stop, and no global post or cursor warp.
    let log = lock(&calls).clone();
    assert_eq!(log, vec!["create", "stop"]);

    // Arrange: an unavailable tap seam reports the typed error.
    let (fail_sink, _fail_receiver) = EventSink::channel();
    let mut failing = MacEventTapRecorder::with_seams(fail_sink, 4_242, failing_tap_seams());

    // Assert
    assert_eq!(failing.start(), Err(SourceError::Unavailable));
    Ok(())
}

#[test]
fn rec02_ax_observer_and_tree_diff() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a window watcher with a 100 ms debounce and a sequence clock.
    let (sink, receiver) = EventSink::channel();
    let clock = arc_clock(clock_values(vec![
        Duration::ZERO,
        Duration::from_millis(100),
        Duration::from_millis(100),
        Duration::from_millis(200),
    ]));
    let mut watcher = AXWindowWatcher::new(
        AXWindowWatcherConfig {
            debounce_ms: 100,
            max_wait_ms: None,
            min_content_frame_interval_ms: 0,
        },
        clock,
        sink,
        no_suppression(),
    );
    watcher.start();

    // Act: first capture stores a full tree, the next stores a diff.
    watcher.notify_changed(snapshot(42, "Main", &["Window Main", "button Save"]), 1_000);
    watcher.flush_due();
    let first = receiver.try_recv()?;
    watcher.notify_changed(snapshot(42, "Main", &["Window Main", "button Open"]), 2_000);
    watcher.flush_due();
    let second = receiver.try_recv()?;

    // Assert: first is full, second is a diff, with app/window/target context.
    assert_eq!(
        (first.kind, first.source, first.timestamp_ms),
        (EventKind::WindowChanged, EventSource::Accessibility, 1_000)
    );
    assert_eq!(
        first
            .app
            .as_ref()
            .and_then(|app| app.bundle_identifier.as_deref()),
        Some("com.example.app")
    );
    assert_eq!(
        first
            .window
            .as_ref()
            .and_then(|window| window.title.as_deref()),
        Some("Main")
    );
    assert_eq!(
        first.target.as_ref().and_then(|target| target.pid),
        Some(42)
    );
    assert_eq!(
        first
            .ax
            .as_ref()
            .map(|ax| (ax.mode.as_str(), ax.text.as_str())),
        Some(("full", "Window Main\nbutton Save"))
    );
    assert_eq!(
        second
            .ax
            .as_ref()
            .map(|ax| (ax.mode.as_str(), ax.text.as_str())),
        Some(("diff", "- button Save\n+ button Open"))
    );

    // Arrange: max_wait re-emits a continuously changing window.
    let (wait_sink, wait_receiver) = EventSink::channel();
    let wait_clock = arc_clock(clock_values(vec![
        Duration::ZERO,
        Duration::from_millis(80),
        Duration::from_millis(160),
        Duration::from_millis(199),
        Duration::from_millis(200),
    ]));
    let mut waiting = AXWindowWatcher::new(
        AXWindowWatcherConfig {
            debounce_ms: 100,
            max_wait_ms: Some(200),
            min_content_frame_interval_ms: 0,
        },
        wait_clock,
        wait_sink,
        no_suppression(),
    );
    waiting.start();

    // Act
    waiting.notify_changed(snapshot(42, "A", &["one"]), 1);
    waiting.notify_changed(snapshot(42, "B", &["two"]), 2);
    waiting.notify_changed(snapshot(42, "C", &["three"]), 3);
    waiting.flush_due();
    let before_wait = wait_receiver.try_recv();
    waiting.flush_due();
    let emitted = wait_receiver.try_recv()?;

    // Assert
    assert!(matches!(before_wait, Err(TryRecvError::Empty)));
    assert_eq!(emitted.timestamp_ms, 3);
    assert_eq!(
        emitted
            .window
            .as_ref()
            .and_then(|window| window.title.as_deref()),
        Some("C")
    );

    // Arrange: content-only changes obey min_content_frame_interval_ms.
    let (frame_sink, frame_receiver) = EventSink::channel();
    let frame_clock = arc_clock(clock_values(vec![
        Duration::ZERO,
        Duration::from_millis(20),
        Duration::from_millis(50),
        Duration::from_millis(100),
    ]));
    let mut framed = AXWindowWatcher::new(
        AXWindowWatcherConfig {
            debounce_ms: 0,
            max_wait_ms: None,
            min_content_frame_interval_ms: 100,
        },
        frame_clock,
        frame_sink,
        no_suppression(),
    );
    framed.start();

    // Act
    framed.notify_changed(snapshot(42, "Main", &["Window Main", "button Save"]), 10);
    let full_frame = frame_receiver.try_recv()?;
    framed.notify_changed(snapshot(42, "Main", &["Window Main", "button Open"]), 11);
    framed.flush_due();
    let throttled = frame_receiver.try_recv();
    framed.flush_due();
    let deferred = frame_receiver.try_recv()?;

    // Assert
    assert_eq!(
        full_frame.ax.as_ref().map(|ax| ax.mode.as_str()),
        Some("full")
    );
    assert!(matches!(throttled, Err(TryRecvError::Empty)));
    assert_eq!(
        (
            deferred.timestamp_ms,
            deferred.ax.as_ref().map(|ax| ax.mode.as_str())
        ),
        (11, Some("diff"))
    );

    // Arrange: the suppression precheck receives pid, app and window.
    let (suppressed_sink, suppressed_receiver) = EventSink::channel();
    let seen = Arc::new(Mutex::new(None));
    let seen_check = Arc::clone(&seen);
    let suppressed_clock = arc_clock(clock_values(vec![Duration::ZERO]));
    let mut suppressed = AXWindowWatcher::new(
        AXWindowWatcherConfig {
            debounce_ms: 0,
            max_wait_ms: None,
            min_content_frame_interval_ms: 0,
        },
        suppressed_clock,
        suppressed_sink,
        Box::new(move |pid, app, window| {
            *lock(&seen_check) = Some((
                pid,
                app.and_then(|value| value.bundle_identifier.clone()),
                window.and_then(|value| value.title.clone()),
            ));
            true
        }),
    );
    suppressed.start();

    // Act
    suppressed.notify_changed(snapshot(42, "Private", &["Window Private"]), 20);
    suppressed.flush_due();

    // Assert
    assert!(matches!(
        suppressed_receiver.try_recv(),
        Err(TryRecvError::Empty)
    ));
    assert_eq!(
        lock(&seen).clone(),
        Some((
            42,
            Some("com.example.app".to_owned()),
            Some("Private".to_owned())
        ))
    );

    // Arrange: bounded selection and target data through the injected seams.
    let mut seams = base_ax_seams();
    seams.read_selection = Arc::new(|_pid| selection_snapshot());
    seams.resolve_focused = Arc::new(|_pid, _window| Some(over_bound_target()));
    let (selection_sink, _selection_receiver) = EventSink::channel();
    let observer = MacAXCaptureObserver::with_seams(selection_sink, 4_242, seams);

    // Act
    let selection = require(
        observer.selection_event(42, Some(9), 777),
        "selection event missing",
    )?;

    // Assert
    assert_eq!(
        (selection.kind, selection.source, selection.timestamp_ms),
        (EventKind::SelectionChanged, EventSource::Accessibility, 777)
    );
    assert_eq!(
        selection.selected_range,
        Some(TextRange {
            location: 5,
            length: 3
        })
    );
    assert_eq!(
        selection.selected_items.as_ref().map(Vec::len),
        Some(MAX_SELECTED_ITEMS)
    );
    assert_eq!(
        selection
            .selected_items
            .as_ref()
            .and_then(|items| items.first())
            .map(|label| label.chars().count()),
        Some(MAX_ITEM_LABEL_LENGTH)
    );
    let target = require(selection.target, "selection target missing")?;
    assert_eq!((target.pid, target.window_id), (Some(42), Some(9)));
    assert_eq!(
        target.ax_path.as_ref().map(Vec::len),
        Some(MAX_AX_PATH_LENGTH)
    );
    assert_eq!(
        target.title.as_ref().map(|title| title.chars().count()),
        Some(MAX_TARGET_FIELD_LENGTH)
    );
    assert_eq!(target.role.as_deref(), Some("AXButton"));
    assert_eq!(observer.focused_target(4_242, None), None);

    // Arrange: the observer installs notifications and pushes selection events.
    let mut seams = base_ax_seams();
    seams.read_selection = Arc::new(|_pid| selection_snapshot());
    let created = Arc::new(Mutex::new(None));
    let created_slot = Arc::clone(&created);
    let added = Arc::new(Mutex::new(0_usize));
    let added_count = Arc::clone(&added);
    seams.create_observer = Arc::new(move |_pid, callback| {
        *lock(&created_slot) = Some(callback);
        Some(ObserverHandle::new(3))
    });
    seams.add_notification = Arc::new(move |_handle, _notification| {
        *lock(&added_count) += 1;
        true
    });
    let (observer_sink, observer_receiver) = EventSink::channel();
    let mut live = MacAXCaptureObserver::with_seams(observer_sink, 4_242, seams);

    // Act
    assert_eq!(live.observe(Some(42)), Ok(()));
    assert_eq!(live.start(), Ok(()));
    let notify = captured_notification_callback(&created)?;
    notify(AXNotification::SelectedTextChanged, 55);
    let pushed = observer_receiver.try_recv()?;

    // Assert
    assert_eq!(lock(&added).clone(), AXNotification::ALL.len());
    assert_eq!(
        (pushed.kind, pushed.source, pushed.timestamp_ms),
        (EventKind::SelectionChanged, EventSource::Accessibility, 55)
    );
    assert_eq!(
        pushed.selected_range,
        Some(TextRange {
            location: 5,
            length: 3
        })
    );

    // Arrange: bounded tree capture over a synthetic 4,001-node source.
    let mut seams = base_ax_seams();
    seams.capture_lines = Arc::new(|_pid, _window| synthetic_lines(MAX_NODES + 1));
    seams.clock = fixed_seam_clock(Duration::ZERO, MAX_NODES + 2);
    let (capture_sink, _capture_receiver) = EventSink::channel();
    let capture_observer = MacAXCaptureObserver::with_seams(capture_sink, 4_242, seams);

    // Act
    let tree: CapturedTree = capture_observer.capture_tree(42, None);

    // Assert
    assert_eq!(tree.lines.len(), MAX_NODES);
    assert_eq!(tree.reasons.labels(), vec!["node_cap"]);
    assert_eq!(tree.truncation_reason(), Some(TruncationReason::NodeCap));

    // Arrange: the depth, byte and time bounds share the observation constants.
    let depth_clock = fixed_clock(Duration::ZERO, 3);
    let mut depth_capture = AXTreeCapture::new(
        &depth_clock,
        cu_core::observation::bounds::CaptureBounds::DEFAULT,
    );
    let byte_clock = fixed_clock(Duration::ZERO, 2);
    let mut byte_capture = AXTreeCapture::new(
        &byte_clock,
        cu_core::observation::bounds::CaptureBounds::DEFAULT,
    );
    let time_clock = clock_values(vec![Duration::ZERO, TRAVERSAL_DEADLINE]);
    let mut time_capture = AXTreeCapture::new(
        &time_clock,
        cu_core::observation::bounds::CaptureBounds::DEFAULT,
    );
    let oversized = "a".repeat(MAX_ATTR_BYTES + 1);

    // Act
    let shallow = depth_capture.visit(MAX_DEPTH, "ok");
    let deep = depth_capture.visit(MAX_DEPTH + 1, "deep");
    let over_bytes = byte_capture.visit(0, &oversized);
    let late = time_capture.visit(0, "late");

    // Assert
    assert_eq!((shallow, deep), (true, false));
    assert_eq!(
        depth_capture.truncation_reason(),
        Some(TruncationReason::DepthCap)
    );
    assert!(!over_bytes);
    assert_eq!(
        byte_capture.truncation_reason(),
        Some(TruncationReason::ByteCap)
    );
    assert!(!late);
    assert_eq!(
        time_capture.truncation_reason(),
        Some(TruncationReason::TimeCap)
    );
    Ok(())
}

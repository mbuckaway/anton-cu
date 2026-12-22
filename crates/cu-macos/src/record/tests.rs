// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the macOS capture-source adapters over injected seams.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::TryRecvError;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use cu_core::clock::{Clock, MockClock};
use cu_core::observation::truncation::TruncationReason;
use cu_core::platform::{PlatformError, WindowBounds};
use cu_core::record::ax::{AXNotification, SelectionSnapshot};
use cu_core::record::event::{EventKind, EventSource, TargetIdentity, TextRange};
use cu_core::record::source::{EventSink, RecordingSource, SourceError};
use cu_core::record::tap::{SyntheticEvent, TapEventType};

use super::{
    AxNotificationCallback, AxObserverSeams, MacAXCaptureObserver, MacEventTapRecorder,
    ObserverHandle, SystemClock, TapCallback, TapHandle, TapSeams,
};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn fixed_clock(now: Duration, calls: usize) -> Arc<dyn Clock + Send + Sync> {
    let mut clock = MockClock::new();
    clock.expect_now().times(calls).returning(move || now);
    Arc::new(clock)
}

fn synthetic_lines(count: usize) -> Vec<(usize, String)> {
    (0..count)
        .map(|index| (0, format!("node {index}")))
        .collect()
}

fn recording_tap_seams(
    calls: Arc<Mutex<Vec<&'static str>>>,
    captured: Arc<Mutex<Option<TapCallback>>>,
) -> TapSeams {
    let create_calls = Arc::clone(&calls);
    let stop_calls = Arc::clone(&calls);
    TapSeams {
        create_tap: Arc::new(move |_mask, callback| {
            lock(&create_calls).push("create");
            *lock(&captured) = Some(callback);
            Some(TapHandle::new(11))
        }),
        stop_tap: Arc::new(move |_handle| {
            lock(&stop_calls).push("stop");
        }),
        post_global: Arc::new(|_event| Err(PlatformError::Denied)),
        warp_cursor: Arc::new(|_x, _y| Err(PlatformError::Denied)),
    }
}

fn base_seams() -> AxObserverSeams {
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

struct ObserverCounters {
    created: Arc<AtomicUsize>,
    added: Arc<AtomicUsize>,
    stopped: Arc<AtomicUsize>,
}

fn counting_seams(
    counters: &ObserverCounters,
    captured: Arc<Mutex<Option<AxNotificationCallback>>>,
    add_ok: bool,
) -> AxObserverSeams {
    let mut seams = base_seams();
    let created = Arc::clone(&counters.created);
    let added = Arc::clone(&counters.added);
    let stopped = Arc::clone(&counters.stopped);
    seams.create_observer = Arc::new(move |_pid, callback| {
        created.fetch_add(1, Ordering::SeqCst);
        *lock(&captured) = Some(callback);
        Some(ObserverHandle::new(7))
    });
    seams.add_notification = Arc::new(move |_handle, _notification| {
        added.fetch_add(1, Ordering::SeqCst);
        add_ok
    });
    seams.stop_observer = Arc::new(move |_handle| {
        stopped.fetch_add(1, Ordering::SeqCst);
    });
    seams
}

fn new_counters() -> ObserverCounters {
    ObserverCounters {
        created: Arc::new(AtomicUsize::new(0)),
        added: Arc::new(AtomicUsize::new(0)),
        stopped: Arc::new(AtomicUsize::new(0)),
    }
}

fn callback_from(captured: &Arc<Mutex<Option<AxNotificationCallback>>>) -> AxNotificationCallback {
    lock(captured)
        .clone()
        .unwrap_or_else(|| Arc::new(|_notification, _timestamp| {}))
}

#[test]
fn test_record_mac_event_tap_recorder_start_stop_and_callback()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let calls = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::new(Mutex::new(None));
    let (sink, receiver) = EventSink::channel();
    let mut recorder = MacEventTapRecorder::with_seams(
        sink,
        4_242,
        recording_tap_seams(Arc::clone(&calls), Arc::clone(&captured)),
    );

    // Act
    let first_start = recorder.start();
    let second_start = recorder.start();
    let callback = lock(&captured)
        .clone()
        .unwrap_or_else(|| Arc::new(|_event_type, _event| {}));
    callback(
        TapEventType::LEFT_MOUSE_DOWN,
        SyntheticEvent {
            pid: 100,
            timestamp_ms: 5,
            ..SyntheticEvent::default()
        },
    );
    let event = receiver.try_recv()?;
    callback(
        TapEventType::LEFT_MOUSE_DOWN,
        SyntheticEvent {
            pid: 4_242,
            timestamp_ms: 6,
            ..SyntheticEvent::default()
        },
    );
    let dropped = receiver.try_recv();
    recorder.stop();
    recorder.stop();

    // Assert
    assert_eq!((first_start, second_start), (Ok(()), Ok(())));
    assert_eq!(
        (event.kind, event.source),
        (EventKind::MouseClick, EventSource::EventTap)
    );
    assert!(matches!(dropped, Err(TryRecvError::Empty)));
    assert_eq!(lock(&calls).clone(), vec!["create", "stop"]);
    Ok(())
}

#[test]
fn test_record_mac_event_tap_recorder_create_failure() {
    // Arrange
    let (sink, _receiver) = EventSink::channel();
    let seams = TapSeams {
        create_tap: Arc::new(|_mask, _callback| None),
        stop_tap: Arc::new(|_handle| {}),
        post_global: Arc::new(|_event| Err(PlatformError::Denied)),
        warp_cursor: Arc::new(|_x, _y| Err(PlatformError::Denied)),
    };
    let mut recorder = MacEventTapRecorder::with_seams(sink, 4_242, seams);

    // Act
    let result = recorder.start();

    // Assert
    assert_eq!(result, Err(SourceError::Unavailable));
}

#[test]
fn test_record_mac_event_tap_recorder_recorder_pid() {
    // Arrange
    let (sink, _receiver) = EventSink::channel();
    let seams = recording_tap_seams(Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(None)));

    // Act
    let recorder = MacEventTapRecorder::with_seams(sink, 99, seams);

    // Assert
    assert_eq!(recorder.recorder_pid(), 99);
}

#[test]
fn test_record_mac_event_tap_recorder_new_uses_process_pid() {
    // Arrange
    let (sink, _receiver) = EventSink::channel();
    let expected = i32::try_from(std::process::id()).unwrap_or(i32::MAX);

    // Act
    let recorder = MacEventTapRecorder::new(sink);

    // Assert
    assert_eq!(recorder.recorder_pid(), expected);
}

#[test]
fn test_record_system_tap_seams_refuse_post_and_warp() {
    // Arrange
    let seams = TapSeams::system();
    let event = SyntheticEvent::default();

    // Act
    let post = (seams.post_global)(&event);
    let warp = (seams.warp_cursor)(1.0, 2.0);

    // Assert
    assert_eq!(post, Err(PlatformError::Denied));
    assert_eq!(warp, Err(PlatformError::Denied));
}

#[test]
fn test_record_handle_accessors() {
    // Arrange
    let tap = TapHandle::new(4);
    let observer = ObserverHandle::new(5);

    // Act
    let ids = (tap.id(), observer.id());

    // Assert
    assert_eq!(ids, (4, 5));
}

#[test]
fn test_record_mac_ax_observer_observe_inactive_then_start_installs()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let counters = new_counters();
    let captured = Arc::new(Mutex::new(None));
    let mut seams = counting_seams(&counters, Arc::clone(&captured), true);
    seams.read_selection = Arc::new(|_pid| SelectionSnapshot {
        range: Some(TextRange {
            location: 1,
            length: 2,
        }),
        ..SelectionSnapshot::default()
    });
    let (sink, receiver) = EventSink::channel();
    let mut observer = MacAXCaptureObserver::with_seams(sink, 4_242, seams);

    // Act
    let observed_while_inactive = observer.observe(Some(42));
    let created_inactive = counters.created.load(Ordering::SeqCst);
    let started = observer.start();
    let created = counters.created.load(Ordering::SeqCst);
    let added = counters.added.load(Ordering::SeqCst);
    let callback = callback_from(&captured);
    callback(AXNotification::SelectedTextChanged, 7);
    let event = receiver.try_recv()?;
    observer.stop();
    observer.stop();
    let stopped = counters.stopped.load(Ordering::SeqCst);

    // Assert
    assert_eq!(observed_while_inactive, Ok(()));
    assert_eq!(created_inactive, 0);
    assert_eq!(started, Ok(()));
    assert_eq!(created, 1);
    assert_eq!(added, AXNotification::ALL.len());
    assert_eq!(
        (event.kind, event.source, event.timestamp_ms),
        (EventKind::SelectionChanged, EventSource::Accessibility, 7)
    );
    assert_eq!(stopped, 1);
    assert_eq!(observer.observed_pid(), Some(42));
    assert_eq!(observer.recorder_pid(), 4_242);
    Ok(())
}

#[test]
fn test_record_mac_ax_observer_observe_active_reinstalls() {
    // Arrange
    let counters = new_counters();
    let captured = Arc::new(Mutex::new(None));
    let seams = counting_seams(&counters, Arc::clone(&captured), true);
    let (sink, _receiver) = EventSink::channel();
    let mut observer = MacAXCaptureObserver::with_seams(sink, 4_242, seams);
    let started = observer.start();

    // Act
    let first = observer.observe(Some(42));
    let second = observer.observe(Some(43));
    let cleared = observer.observe(None);

    // Assert
    assert_eq!(started, Ok(()));
    assert_eq!((first, second, cleared), (Ok(()), Ok(()), Ok(())));
    assert_eq!(
        (
            counters.created.load(Ordering::SeqCst),
            counters.stopped.load(Ordering::SeqCst),
            counters.added.load(Ordering::SeqCst),
        ),
        (2, 2, 2 * AXNotification::ALL.len())
    );
    assert_eq!(observer.observed_pid(), None);
    assert!(observer.is_active());
}

#[test]
fn test_record_mac_ax_observer_observe_none_inactive_is_ok() {
    // Arrange
    let counters = new_counters();
    let captured = Arc::new(Mutex::new(None));
    let seams = counting_seams(&counters, Arc::clone(&captured), true);
    let (sink, _receiver) = EventSink::channel();
    let mut observer = MacAXCaptureObserver::with_seams(sink, 4_242, seams);

    // Act
    let result = observer.observe(None);

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(counters.created.load(Ordering::SeqCst), 0);
}

#[test]
fn test_record_mac_ax_observer_create_failure_reports_unavailable() {
    // Arrange
    let mut seams = base_seams();
    seams.create_observer = Arc::new(|_pid, _callback| None);
    let (sink, _receiver) = EventSink::channel();
    let mut observer = MacAXCaptureObserver::with_seams(sink, 4_242, seams);
    let first_observe = observer.observe(Some(42));

    // Act
    let start_result = observer.start();
    let observe_result = observer.observe(Some(42));

    // Assert
    assert_eq!(first_observe, Ok(()));
    assert_eq!(start_result, Err(SourceError::Unavailable));
    assert_eq!(observe_result, Err(SourceError::Unavailable));
    assert_eq!(observer.focused_target(4_242, None), None);
}

#[test]
fn test_record_mac_ax_observer_add_notification_failure_stops_observer() {
    // Arrange
    let counters = new_counters();
    let captured = Arc::new(Mutex::new(None));
    let seams = counting_seams(&counters, Arc::clone(&captured), false);
    let (sink, _receiver) = EventSink::channel();
    let mut observer = MacAXCaptureObserver::with_seams(sink, 4_242, seams);
    let observed = observer.observe(Some(42));

    // Act
    let started = observer.start();

    // Assert
    assert_eq!(observed, Ok(()));
    assert_eq!(started, Err(SourceError::Unavailable));
    assert_eq!(counters.stopped.load(Ordering::SeqCst), 1);
    assert_eq!(counters.added.load(Ordering::SeqCst), 1);
}

#[test]
fn test_record_mac_ax_observer_self_pid_callback_dropped() {
    // Arrange
    let counters = new_counters();
    let captured = Arc::new(Mutex::new(None));
    let mut seams = counting_seams(&counters, Arc::clone(&captured), true);
    seams.read_selection = Arc::new(|_pid| SelectionSnapshot {
        range: Some(TextRange {
            location: 0,
            length: 1,
        }),
        ..SelectionSnapshot::default()
    });
    let (sink, receiver) = EventSink::channel();
    let mut observer = MacAXCaptureObserver::with_seams(sink, 4_242, seams);
    let observed = observer.observe(Some(4_242));

    // Act
    let started = observer.start();
    let callback = callback_from(&captured);
    callback(AXNotification::SelectedTextChanged, 3);

    // Assert
    assert_eq!((observed, started), (Ok(()), Ok(())));
    assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn test_record_mac_ax_observer_selection_event_none_when_empty() {
    // Arrange
    let (sink, _receiver) = EventSink::channel();
    let observer = MacAXCaptureObserver::with_seams(sink, 4_242, base_seams());

    // Act
    let event = observer.selection_event(42, None, 1);

    // Assert
    assert_eq!(event, None);
}

#[test]
fn test_record_mac_ax_observer_selection_event_attaches_bounded_target() {
    // Arrange
    let mut seams = base_seams();
    seams.read_selection = Arc::new(|_pid| SelectionSnapshot {
        range: Some(TextRange {
            location: 1,
            length: 1,
        }),
        ..SelectionSnapshot::default()
    });
    seams.resolve_focused = Arc::new(|pid, window| {
        Some(TargetIdentity {
            pid: Some(pid),
            window_id: window,
            role: Some("AXButton".to_owned()),
            ..TargetIdentity::default()
        })
    });
    let (sink, _receiver) = EventSink::channel();
    let observer = MacAXCaptureObserver::with_seams(sink, 4_242, seams);

    // Act
    let event = observer.selection_event(42, Some(7), 5);

    // Assert
    assert_eq!(
        event.map(|value| (
            value.kind,
            value.selected_range,
            value.target.and_then(|target| target.window_id),
        )),
        Some((
            EventKind::SelectionChanged,
            Some(TextRange {
                location: 1,
                length: 1,
            }),
            Some(7),
        ))
    );
}

#[test]
fn test_record_mac_ax_observer_target_methods_forward() {
    // Arrange
    let bounds = WindowBounds {
        x: 1.0,
        y: 2.0,
        width: 3.0,
        height: 4.0,
    };
    let mut seams = base_seams();
    seams.resolve_focused = Arc::new(|pid, window| {
        Some(TargetIdentity {
            pid: Some(pid),
            window_id: window,
            ..TargetIdentity::default()
        })
    });
    seams.resolve_at = Arc::new(|_x, _y, pid_hint, window| {
        Some(TargetIdentity {
            pid: pid_hint,
            window_id: window,
            ..TargetIdentity::default()
        })
    });
    seams.window_frame = Arc::new(move |_window| Some(bounds));
    let (sink, _receiver) = EventSink::channel();
    let observer = MacAXCaptureObserver::with_seams(sink, 4_242, seams);

    // Act
    let focused = observer.focused_target(42, Some(3));
    let at_point = observer.resolve_target_at(1.0, 2.0, Some(42), Some(3));
    let frame = observer.window_frame(Some(3));

    // Assert
    assert_eq!(
        (
            focused.map(|target| target.pid),
            at_point.map(|target| target.window_id)
        ),
        (Some(Some(42)), Some(Some(3)))
    );
    assert_eq!(frame, Some(bounds));
}

#[test]
fn test_record_mac_ax_observer_capture_tree_uses_shared_bounds() {
    // Arrange
    let mut seams = base_seams();
    seams.capture_lines = Arc::new(|_pid, _window| synthetic_lines(4_001));
    seams.clock = fixed_clock(Duration::ZERO, 4_002);
    let (sink, _receiver) = EventSink::channel();
    let observer = MacAXCaptureObserver::with_seams(sink, 4_242, seams);

    // Act
    let tree = observer.capture_tree(42, None);

    // Assert
    assert_eq!(tree.lines.len(), 4_000);
    assert_eq!(tree.reasons.labels(), vec!["node_cap"]);
    assert_eq!(tree.truncation_reason(), Some(TruncationReason::NodeCap));
}

#[test]
fn test_record_mac_ax_observer_capture_tree_empty() {
    // Arrange
    let mut seams = base_seams();
    seams.clock = fixed_clock(Duration::ZERO, 1);
    let (sink, _receiver) = EventSink::channel();
    let observer = MacAXCaptureObserver::with_seams(sink, 4_242, seams);

    // Act
    let tree = observer.capture_tree(42, None);

    // Assert
    assert_eq!(tree.lines.len(), 0);
    assert_eq!(tree.reasons.len(), 0);
    assert_eq!(tree.truncation_reason(), None);
}

#[test]
fn test_record_system_clock_is_monotonic() {
    // Arrange
    let clock = SystemClock;

    // Act
    let first = clock.now();
    let second = clock.now();

    // Assert
    assert!(second >= first);
}

#[test]
fn test_record_duration_ms_converts_and_saturates() {
    // Arrange
    let small = Duration::from_millis(5);
    let huge = Duration::from_secs(u64::MAX);

    // Act
    let small_ms = super::duration_ms(small);
    let huge_ms = super::duration_ms(huge);

    // Assert
    assert_eq!((small_ms, huge_ms), (5, i64::MAX));
}

#[test]
fn test_record_mac_ax_observer_new_uses_process_pid() {
    // Arrange
    let (sink, _receiver) = EventSink::channel();
    let expected = i32::try_from(std::process::id()).unwrap_or(i32::MAX);

    // Act
    let observer = MacAXCaptureObserver::new(sink);

    // Assert
    assert_eq!(observer.recorder_pid(), expected);
}

#[test]
fn test_record_system_seams_non_ffi_paths() {
    // Arrange
    let tap_seams = TapSeams::system();
    let seams = AxObserverSeams::system();

    // Act
    (tap_seams.stop_tap)(&TapHandle::new(99));
    let frame = (seams.window_frame)(None);
    let at_point = (seams.resolve_at)(0.0, 0.0, None, None);
    let added = (seams.add_notification)(&ObserverHandle::new(99), AXNotification::TitleChanged);
    (seams.stop_observer)(&ObserverHandle::new(99));

    // Assert
    assert_eq!((frame, at_point), (None, None));
    assert!(!added);
}

#[test]
fn test_record_mac_event_tap_recorder_arm_replaces_sink() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let calls = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::new(Mutex::new(None));
    let (old_sink, old_receiver) = EventSink::channel();
    let (new_sink, new_receiver) = EventSink::channel();
    let mut recorder = MacEventTapRecorder::with_seams(
        old_sink,
        4_242,
        recording_tap_seams(Arc::clone(&calls), Arc::clone(&captured)),
    );
    recorder.arm(new_sink);
    let started = recorder.start();
    let callback = lock(&captured)
        .clone()
        .unwrap_or_else(|| Arc::new(|_event_type, _event| {}));

    // Act
    callback(
        TapEventType::LEFT_MOUSE_DOWN,
        SyntheticEvent {
            pid: 100,
            ..SyntheticEvent::default()
        },
    );
    let received = new_receiver.try_recv();
    let old_empty = old_receiver.try_recv();

    // Assert
    assert_eq!(started, Ok(()));
    assert_eq!(
        received.map(|event| (event.kind, event.source)),
        Ok((EventKind::MouseClick, EventSource::EventTap))
    );
    assert!(matches!(old_empty, Err(TryRecvError::Disconnected)));
    recorder.stop();
    Ok(())
}

#[test]
fn test_record_mac_ax_observer_arm_replaces_sink() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let counters = new_counters();
    let captured = Arc::new(Mutex::new(None));
    let mut seams = counting_seams(&counters, Arc::clone(&captured), true);
    seams.read_selection = Arc::new(|_pid| SelectionSnapshot {
        range: Some(TextRange {
            location: 0,
            length: 1,
        }),
        ..SelectionSnapshot::default()
    });
    let (old_sink, old_receiver) = EventSink::channel();
    let (new_sink, new_receiver) = EventSink::channel();
    let mut observer = MacAXCaptureObserver::with_seams(old_sink, 4_242, seams);
    observer.arm(new_sink);
    observer.observe(Some(42))?;

    // Act
    let started = observer.start();
    let callback = callback_from(&captured);
    callback(AXNotification::SelectedTextChanged, 4);
    let received = new_receiver.try_recv();
    let old_empty = old_receiver.try_recv();

    // Assert
    assert_eq!(started, Ok(()));
    assert_eq!(
        received.map(|event| (event.kind, event.source)),
        Ok((EventKind::SelectionChanged, EventSource::Accessibility))
    );
    assert!(matches!(old_empty, Err(TryRecvError::Disconnected)));
    observer.stop();
    Ok(())
}

#[test]
fn test_record_mac_capture_source_forwards_both_sources_and_stop()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let calls = Arc::new(Mutex::new(Vec::new()));
    let tap_captured = Arc::new(Mutex::new(None));
    let counters = new_counters();
    let ax_captured = Arc::new(Mutex::new(None));
    let mut seams = counting_seams(&counters, Arc::clone(&ax_captured), true);
    seams.read_selection = Arc::new(|_pid| SelectionSnapshot {
        range: Some(TextRange {
            location: 0,
            length: 1,
        }),
        ..SelectionSnapshot::default()
    });
    let (placeholder_sink, _placeholder_receiver) = EventSink::channel();
    let tap = MacEventTapRecorder::with_seams(
        placeholder_sink.clone(),
        4_242,
        recording_tap_seams(Arc::clone(&calls), Arc::clone(&tap_captured)),
    );
    let ax = MacAXCaptureObserver::with_seams(placeholder_sink, 4_242, seams);
    let mut source = super::MacCaptureSource::from_parts(tap, ax);
    let (sink, receiver) = EventSink::channel();
    source.arm(sink);

    // Act
    source.ax.observe(Some(42))?;
    let started = source.start();
    let tap_callback = lock(&tap_captured)
        .clone()
        .unwrap_or_else(|| Arc::new(|_event_type, _event| {}));
    tap_callback(
        TapEventType::LEFT_MOUSE_DOWN,
        SyntheticEvent {
            pid: 100,
            timestamp_ms: 5,
            ..SyntheticEvent::default()
        },
    );
    let first = receiver.try_recv()?;
    let ax_callback = callback_from(&ax_captured);
    ax_callback(AXNotification::SelectedTextChanged, 6);
    let second = receiver.try_recv()?;
    source.stop();

    // Assert
    assert_eq!(started, Ok(()));
    assert_eq!(
        (first.kind, first.source),
        (EventKind::MouseClick, EventSource::EventTap)
    );
    assert_eq!(
        (second.kind, second.source),
        (EventKind::SelectionChanged, EventSource::Accessibility)
    );
    assert_eq!(lock(&calls).clone(), vec!["create", "stop"]);
    assert_eq!(counters.stopped.load(Ordering::SeqCst), 1);
    Ok(())
}

#[test]
fn test_record_mac_capture_source_stops_tap_when_observer_fails()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let calls = Arc::new(Mutex::new(Vec::new()));
    let tap_captured = Arc::new(Mutex::new(None));
    let counters = new_counters();
    let ax_captured = Arc::new(Mutex::new(None));
    let mut seams = counting_seams(&counters, Arc::clone(&ax_captured), false);
    seams.create_observer = Arc::new(|_pid, _callback| None);
    let (placeholder_sink, _placeholder_receiver) = EventSink::channel();
    let tap = MacEventTapRecorder::with_seams(
        placeholder_sink.clone(),
        4_242,
        recording_tap_seams(Arc::clone(&calls), Arc::clone(&tap_captured)),
    );
    let ax = MacAXCaptureObserver::with_seams(placeholder_sink, 4_242, seams);
    let mut source = super::MacCaptureSource::from_parts(tap, ax);
    let (sink, _receiver) = EventSink::channel();
    source.arm(sink);
    source.ax.observe(Some(42))?;

    // Act
    let result = source.start();

    // Assert
    assert_eq!(result, Err(SourceError::Unavailable));
    assert_eq!(lock(&calls).clone(), vec!["create", "stop"]);
    Ok(())
}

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
use cu_core::record::event::{
    EventApp, EventKind, EventSource, EventWindow, RecordedEvent, TargetIdentity, TextRange,
};
use cu_core::record::filter::{RecordDisposition, RecordFilter};
use cu_core::record::source::{EventSink, RecordingSource, SourceError};
use cu_core::record::tap::{SyntheticEvent, TapEventType};

use super::{
    AxNotificationCallback, AxObserverSeams, CaptureContextResolver, CaptureContextSeams,
    CaptureEventContext, CaptureWindowInfo, MacAXCaptureObserver, MacEventTapRecorder,
    ObserverHandle, SystemClock, TapCallback, TapHandle, TapSeams,
};

use crate::ffi::RawCgWindowInfo;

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

fn app_label(bundle_id: &str, name: &str) -> EventApp {
    EventApp {
        bundle_identifier: Some(bundle_id.to_owned()),
        name: Some(name.to_owned()),
    }
}

fn bounds(x: f64, y: f64, width: f64, height: f64) -> WindowBounds {
    WindowBounds {
        x,
        y,
        width,
        height,
    }
}

fn window_info(
    window_id: u32,
    owner_pid: i32,
    layer: i32,
    bounds: WindowBounds,
    title: Option<&str>,
) -> CaptureWindowInfo {
    CaptureWindowInfo {
        window_id: Some(window_id),
        owner_pid: Some(owner_pid),
        layer: Some(layer),
        bounds: Some(bounds),
        title: title.map(str::to_owned),
    }
}

fn target(pid: i32, window_id: Option<u32>) -> TargetIdentity {
    TargetIdentity {
        pid: Some(pid),
        window_id,
        ..TargetIdentity::default()
    }
}

fn context_resolver(
    recorder_pid: i32,
    frontmost: Option<(i32, EventApp)>,
    apps: Vec<(i32, EventApp)>,
    windows: Vec<CaptureWindowInfo>,
    focused: Option<TargetIdentity>,
) -> CaptureContextResolver {
    CaptureContextResolver::with_seams(
        recorder_pid,
        CaptureContextSeams {
            frontmost: Arc::new(move || frontmost.clone()),
            app_for_pid: Arc::new(move |pid| {
                apps.iter()
                    .find(|(app_pid, _)| *app_pid == pid)
                    .map(|(_, app)| app.clone())
            }),
            windows: Arc::new(move || windows.clone()),
            focused_target: Arc::new(move |_pid, _window| focused.clone()),
        },
    )
}

fn tap_event_with_context(
    context: CaptureContextResolver,
    event_type: TapEventType,
    event: SyntheticEvent,
) -> Result<RecordedEvent, Box<dyn std::error::Error>> {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let tap_captured = Arc::new(Mutex::new(None));
    let (sink, receiver) = EventSink::channel();
    let tap = MacEventTapRecorder::with_seams(
        sink.clone(),
        4_242,
        recording_tap_seams(Arc::clone(&calls), Arc::clone(&tap_captured)),
    )
    .with_context(context.clone());
    let counters = new_counters();
    let ax_captured = Arc::new(Mutex::new(None));
    let ax = MacAXCaptureObserver::with_seams(
        sink.clone(),
        4_242,
        counting_seams(&counters, Arc::clone(&ax_captured), true),
    )
    .with_context(context);
    let mut source = super::MacCaptureSource::from_parts(tap, ax);
    source.arm(sink);
    source.start()?;
    let callback = lock(&tap_captured)
        .clone()
        .unwrap_or_else(|| Arc::new(|_event_type, _event| {}));
    callback(event_type, event);
    let recorded = receiver.try_recv()?;
    source.stop();
    Ok(recorded)
}

#[test]
fn test_record_context_resolver_none_returns_no_context() {
    // Arrange
    let resolver = CaptureContextResolver::none();
    let event = SyntheticEvent {
        pid: 100,
        ..SyntheticEvent::default()
    };

    // Act
    let tap_context = resolver.tap_context(&event);
    let pid_context = resolver.pid_context(100, None);
    let frontmost = resolver.frontmost_pid();

    // Assert
    assert_eq!(
        (tap_context, pid_context, frontmost),
        (
            CaptureEventContext::default(),
            CaptureEventContext::default(),
            None
        )
    );
}

#[test]
fn test_record_tap_context_resolves_window_under_point_with_target_url() {
    // Arrange
    let focused = TargetIdentity {
        pid: Some(500),
        window_id: Some(9),
        role: Some("AXButton".to_owned()),
        web_area_url: Some("https://example.com/page".to_owned()),
        ..TargetIdentity::default()
    };
    let resolver = context_resolver(
        4_242,
        Some((500, app_label("com.example.app", "Example"))),
        vec![(500, app_label("com.example.app", "Example"))],
        vec![window_info(
            9,
            500,
            0,
            bounds(0.0, 0.0, 100.0, 100.0),
            Some("Inbox"),
        )],
        Some(focused.clone()),
    );
    let event = SyntheticEvent {
        pid: 100,
        x: Some(10.0),
        y: Some(20.0),
        ..SyntheticEvent::default()
    };

    // Act
    let context = resolver.tap_context(&event);

    // Assert
    assert_eq!(
        context,
        CaptureEventContext {
            app: Some(app_label("com.example.app", "Example")),
            window: Some(EventWindow {
                title: Some("Inbox".to_owned()),
                url: Some("https://example.com/page".to_owned()),
            }),
            target: Some(focused),
            frontmost_pid: Some(500),
        }
    );
}

#[test]
fn test_record_tap_context_prefers_event_window_id_over_point() {
    // Arrange
    let resolver = context_resolver(
        4_242,
        None,
        Vec::new(),
        vec![
            window_info(
                7,
                500,
                0,
                bounds(500.0, 500.0, 10.0, 10.0),
                Some("Preferred"),
            ),
            window_info(
                9,
                500,
                0,
                bounds(0.0, 0.0, 100.0, 100.0),
                Some("Under Point"),
            ),
        ],
        Some(target(500, None)),
    );
    let event = SyntheticEvent {
        pid: 100,
        window_id: Some(7),
        x: Some(10.0),
        y: Some(20.0),
        ..SyntheticEvent::default()
    };

    // Act
    let context = resolver.tap_context(&event);

    // Assert
    assert_eq!(
        (
            context.window.and_then(|window| window.title),
            context.target.and_then(|target| target.window_id),
        ),
        (Some("Preferred".to_owned()), Some(7))
    );
}

#[test]
fn test_record_tap_context_missing_event_window_id_uses_point() {
    // Arrange
    let resolver = context_resolver(
        4_242,
        None,
        Vec::new(),
        vec![window_info(
            9,
            500,
            0,
            bounds(0.0, 0.0, 100.0, 100.0),
            Some("Under Point"),
        )],
        None,
    );
    let event = SyntheticEvent {
        pid: 100,
        window_id: Some(99),
        x: Some(10.0),
        y: Some(20.0),
        ..SyntheticEvent::default()
    };

    // Act
    let context = resolver.tap_context(&event);

    // Assert
    assert_eq!(
        (
            context.window.and_then(|window| window.title),
            context.target.and_then(|target| target.window_id),
        ),
        (Some("Under Point".to_owned()), Some(9))
    );
}

#[test]
fn test_record_tap_context_falls_back_to_frontmost_app_label() {
    // Arrange
    let resolver = context_resolver(
        4_242,
        Some((500, app_label("com.front", "Front"))),
        Vec::new(),
        Vec::new(),
        None,
    );
    let event = SyntheticEvent {
        pid: 0,
        ..SyntheticEvent::default()
    };

    // Act
    let context = resolver.tap_context(&event);

    // Assert
    assert_eq!(
        context,
        CaptureEventContext {
            app: Some(app_label("com.front", "Front")),
            window: None,
            target: Some(target(500, None)),
            frontmost_pid: Some(500),
        }
    );
}

#[test]
fn test_record_tap_context_prefers_app_lookup_over_frontmost_label() {
    // Arrange
    let resolver = context_resolver(
        4_242,
        Some((500, app_label("com.front", "Front"))),
        vec![(500, app_label("com.lookup", "Lookup"))],
        Vec::new(),
        None,
    );
    let event = SyntheticEvent {
        pid: 0,
        ..SyntheticEvent::default()
    };

    // Act
    let context = resolver.tap_context(&event);

    // Assert
    assert_eq!(context.app, Some(app_label("com.lookup", "Lookup")));
}

#[test]
fn test_record_tap_context_falls_back_to_event_pid() {
    // Arrange
    let resolver = context_resolver(4_242, None, Vec::new(), Vec::new(), None);
    let event = SyntheticEvent {
        pid: 100,
        ..SyntheticEvent::default()
    };

    // Act
    let context = resolver.tap_context(&event);

    // Assert
    assert_eq!(
        context,
        CaptureEventContext {
            app: None,
            window: None,
            target: Some(target(100, None)),
            frontmost_pid: None,
        }
    );
}

#[test]
fn test_record_tap_context_without_any_identity_returns_empty_context() {
    // Arrange
    let resolver = context_resolver(4_242, None, Vec::new(), Vec::new(), None);
    let event = SyntheticEvent {
        pid: 0,
        ..SyntheticEvent::default()
    };

    // Act
    let context = resolver.tap_context(&event);

    // Assert
    assert_eq!(context, CaptureEventContext::default());
}

#[test]
fn test_record_tap_context_ignores_recorder_pid_target() {
    // Arrange
    let resolver = context_resolver(
        4_242,
        Some((4_242, app_label("com.example.app", "Example"))),
        vec![(4_242, app_label("com.example.app", "Example"))],
        Vec::new(),
        None,
    );
    let event = SyntheticEvent {
        pid: 100,
        ..SyntheticEvent::default()
    };

    // Act
    let context = resolver.tap_context(&event);

    // Assert
    assert_eq!(
        (context.app, context.target, context.frontmost_pid),
        (
            Some(app_label("com.example.app", "Example")),
            None,
            Some(4_242)
        )
    );
}

#[test]
fn test_record_pid_context_uses_window_hint_title_and_app() {
    // Arrange
    let focused = TargetIdentity {
        pid: Some(500),
        window_id: Some(9),
        role: Some("AXButton".to_owned()),
        web_area_url: Some("https://example.com/page".to_owned()),
        ..TargetIdentity::default()
    };
    let resolver = context_resolver(
        4_242,
        None,
        vec![(500, app_label("com.example.app", "Example"))],
        vec![window_info(
            9,
            500,
            0,
            bounds(0.0, 0.0, 100.0, 100.0),
            Some("Inbox"),
        )],
        Some(focused.clone()),
    );

    // Act
    let context = resolver.pid_context(500, Some(9));

    // Assert
    assert_eq!(
        context,
        CaptureEventContext {
            app: Some(app_label("com.example.app", "Example")),
            window: Some(EventWindow {
                title: Some("Inbox".to_owned()),
                url: Some("https://example.com/page".to_owned()),
            }),
            target: Some(focused),
            frontmost_pid: None,
        }
    );
}

#[test]
fn test_record_pid_context_falls_back_to_owned_window() {
    // Arrange
    let resolver = context_resolver(
        4_242,
        None,
        vec![(500, app_label("com.example.app", "Example"))],
        vec![
            window_info(8, 500, 1, bounds(0.0, 0.0, 100.0, 100.0), Some("Panel")),
            window_info(9, 500, 0, bounds(0.0, 0.0, 100.0, 100.0), Some("Inbox")),
        ],
        None,
    );

    // Act
    let context = resolver.pid_context(500, None);

    // Assert
    assert_eq!(
        (
            context.window.and_then(|window| window.title),
            context.target,
        ),
        (Some("Inbox".to_owned()), Some(target(500, Some(9))))
    );
}

#[test]
fn test_record_pid_context_without_window_has_no_window() {
    // Arrange
    let resolver = context_resolver(
        4_242,
        None,
        vec![(500, app_label("com.example.app", "Example"))],
        Vec::new(),
        None,
    );

    // Act
    let context = resolver.pid_context(500, None);

    // Assert
    assert_eq!(
        context,
        CaptureEventContext {
            app: Some(app_label("com.example.app", "Example")),
            window: None,
            target: Some(target(500, None)),
            frontmost_pid: None,
        }
    );
}

#[test]
fn test_record_pid_context_ignores_recorder_pid_target() {
    // Arrange
    let resolver = context_resolver(4_242, None, Vec::new(), Vec::new(), None);

    // Act
    let context = resolver.pid_context(4_242, None);

    // Assert
    assert_eq!(context, CaptureEventContext::default());
}

#[test]
fn test_record_window_contains_boundaries() {
    // Arrange
    let window = bounds(10.0, 20.0, 100.0, 50.0);

    // Act
    let contains = [
        super::window_contains(&window, 10.0, 20.0),
        super::window_contains(&window, 109.999, 69.999),
        super::window_contains(&window, 110.0, 50.0),
        super::window_contains(&window, 9.999, 20.0),
        super::window_contains(&window, 10.0, 70.0),
        super::window_contains(&window, 10.0, 19.999),
    ];

    // Assert
    assert_eq!(contains, [true, true, false, false, false, false]);
}

#[test]
fn test_record_topmost_window_at_skips_nonzero_layer() {
    // Arrange
    let windows = vec![
        window_info(1, 10, 1, bounds(0.0, 0.0, 100.0, 100.0), Some("Panel")),
        window_info(2, 20, 0, bounds(200.0, 200.0, 10.0, 10.0), Some("Outside")),
        window_info(3, 30, 0, bounds(0.0, 0.0, 100.0, 100.0), Some("App")),
    ];

    // Act
    let found = super::topmost_window_at(&windows, 10.0, 10.0);

    // Assert
    assert_eq!(found.and_then(|window| window.window_id), Some(3));
}

#[test]
fn test_record_topmost_window_at_returns_none_without_normal_window() {
    // Arrange
    let windows = vec![
        window_info(1, 10, 1, bounds(0.0, 0.0, 100.0, 100.0), Some("Panel")),
        window_info(2, 20, 0, bounds(200.0, 200.0, 10.0, 10.0), Some("Outside")),
    ];

    // Act
    let found = super::topmost_window_at(&windows, 10.0, 10.0);

    // Assert
    assert_eq!(found, None);
}

#[test]
fn test_record_window_by_id_returns_match() {
    // Arrange
    let windows = vec![
        window_info(7, 10, 0, bounds(0.0, 0.0, 10.0, 10.0), Some("First")),
        window_info(9, 20, 0, bounds(0.0, 0.0, 10.0, 10.0), Some("Second")),
    ];

    // Act
    let found = super::window_by_id(&windows, 9);

    // Assert
    assert_eq!(
        found.and_then(|window| window.title.as_deref()),
        Some("Second")
    );
}

#[test]
fn test_record_window_by_id_returns_none_when_missing() {
    // Arrange
    let windows = vec![window_info(
        7,
        10,
        0,
        bounds(0.0, 0.0, 10.0, 10.0),
        Some("First"),
    )];

    // Act
    let found = super::window_by_id(&windows, 9);

    // Assert
    assert_eq!(found, None);
}

#[test]
fn test_record_topmost_owned_window_returns_normal_layer_match() {
    // Arrange
    let windows = vec![
        window_info(8, 500, 1, bounds(0.0, 0.0, 10.0, 10.0), Some("Panel")),
        window_info(9, 500, 0, bounds(0.0, 0.0, 10.0, 10.0), Some("Inbox")),
    ];

    // Act
    let found = super::topmost_owned_window(&windows, 500);

    // Assert
    assert_eq!(found.and_then(|window| window.window_id), Some(9));
}

#[test]
fn test_record_topmost_owned_window_returns_none_for_other_owner() {
    // Arrange
    let windows = vec![window_info(
        9,
        500,
        0,
        bounds(0.0, 0.0, 10.0, 10.0),
        Some("Inbox"),
    )];

    // Act
    let found = super::topmost_owned_window(&windows, 501);

    // Assert
    assert_eq!(found, None);
}

#[test]
fn test_record_window_context_keeps_title_and_url() {
    // Act
    let window = super::window_context(
        Some("Inbox".to_owned()),
        Some("https://example.com".to_owned()),
    );

    // Assert
    assert_eq!(
        window,
        Some(EventWindow {
            title: Some("Inbox".to_owned()),
            url: Some("https://example.com".to_owned()),
        })
    );
}

#[test]
fn test_record_window_context_keeps_title_only() {
    // Act
    let window = super::window_context(Some("Inbox".to_owned()), None);

    // Assert
    assert_eq!(
        window,
        Some(EventWindow {
            title: Some("Inbox".to_owned()),
            url: None,
        })
    );
}

#[test]
fn test_record_window_context_keeps_url_only() {
    // Act
    let window = super::window_context(None, Some("https://example.com".to_owned()));

    // Assert
    assert_eq!(
        window,
        Some(EventWindow {
            title: None,
            url: Some("https://example.com".to_owned()),
        })
    );
}

#[test]
fn test_record_window_context_none_when_empty() {
    // Act
    let window = super::window_context(None, None);

    // Assert
    assert_eq!(window, None);
}

#[test]
fn test_record_merge_target_inherits_missing_fields() {
    // Arrange
    let existing = target(7, Some(3));
    let resolved = TargetIdentity {
        role: Some("AXButton".to_owned()),
        ..TargetIdentity::default()
    };

    // Act
    let merged = super::merge_target(resolved, Some(&existing));

    // Assert
    assert_eq!(
        merged,
        TargetIdentity {
            pid: Some(7),
            window_id: Some(3),
            role: Some("AXButton".to_owned()),
            ..TargetIdentity::default()
        }
    );
}

#[test]
fn test_record_merge_target_keeps_resolved_fields() {
    // Arrange
    let existing = target(7, Some(3));
    let resolved = target(500, Some(9));

    // Act
    let merged = super::merge_target(resolved.clone(), Some(&existing));

    // Assert
    assert_eq!(merged, resolved);
}

#[test]
fn test_record_merge_target_prefers_resolved_optional_fields() {
    // Arrange
    let existing = TargetIdentity {
        pid: Some(7),
        window_id: Some(3),
        ax_path: Some(vec![1]),
        identifier: Some("old-id".to_owned()),
        role: Some("AXOld".to_owned()),
        subrole: Some("AXOldSub".to_owned()),
        title: Some("Old".to_owned()),
        placeholder: Some("OldHint".to_owned()),
        frame: Some(bounds(1.0, 1.0, 1.0, 1.0)),
        web_area_url: Some("https://old.example".to_owned()),
    };
    let resolved = TargetIdentity {
        pid: Some(500),
        window_id: Some(9),
        ax_path: Some(vec![2]),
        identifier: Some("new-id".to_owned()),
        role: Some("AXNew".to_owned()),
        subrole: Some("AXNewSub".to_owned()),
        title: Some("New".to_owned()),
        placeholder: Some("NewHint".to_owned()),
        frame: Some(bounds(2.0, 2.0, 2.0, 2.0)),
        web_area_url: Some("https://new.example".to_owned()),
    };

    // Act
    let merged = super::merge_target(resolved.clone(), Some(&existing));

    // Assert
    assert_eq!(merged, resolved);
}

#[test]
fn test_record_tap_context_ignores_zero_window_owner() {
    // Arrange
    let resolver = context_resolver(
        4_242,
        Some((500, app_label("com.example.app", "Example"))),
        vec![(500, app_label("com.example.app", "Example"))],
        vec![CaptureWindowInfo {
            window_id: Some(9),
            owner_pid: Some(0),
            layer: Some(0),
            bounds: Some(bounds(0.0, 0.0, 100.0, 100.0)),
            title: Some("Inbox".to_owned()),
        }],
        None,
    );
    let event = SyntheticEvent {
        pid: 100,
        x: Some(10.0),
        y: Some(20.0),
        ..SyntheticEvent::default()
    };

    // Act
    let context = resolver.tap_context(&event);

    // Assert
    assert_eq!(
        (context.app, context.target),
        (
            Some(app_label("com.example.app", "Example")),
            Some(target(500, Some(9)))
        )
    );
}

#[test]
fn test_record_tap_context_skips_frontmost_label_for_other_owner() {
    // Arrange
    let resolver = context_resolver(
        4_242,
        Some((500, app_label("com.front", "Front"))),
        Vec::new(),
        vec![window_info(
            9,
            600,
            0,
            bounds(0.0, 0.0, 100.0, 100.0),
            Some("Inbox"),
        )],
        None,
    );
    let event = SyntheticEvent {
        pid: 100,
        x: Some(10.0),
        y: Some(20.0),
        ..SyntheticEvent::default()
    };

    // Act
    let context = resolver.tap_context(&event);

    // Assert
    assert_eq!(
        (context.app, context.target, context.frontmost_pid),
        (None, Some(target(600, Some(9))), Some(500))
    );
}

#[test]
fn test_record_pid_context_missing_window_hint_falls_back_to_owned_window() {
    // Arrange
    let resolver = context_resolver(
        4_242,
        None,
        vec![(500, app_label("com.example.app", "Example"))],
        vec![window_info(
            9,
            500,
            0,
            bounds(0.0, 0.0, 100.0, 100.0),
            Some("Inbox"),
        )],
        None,
    );

    // Act
    let context = resolver.pid_context(500, Some(99));

    // Assert
    assert_eq!(
        (
            context.window.and_then(|window| window.title),
            context.target,
        ),
        (Some("Inbox".to_owned()), Some(target(500, Some(9))))
    );
}

#[test]
fn test_record_mac_event_tap_recorder_frontmost_without_listener_records_event()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let calls = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::new(Mutex::new(None));
    let context = context_resolver(
        4_242,
        Some((500, app_label("com.example.app", "Example"))),
        vec![(500, app_label("com.example.app", "Example"))],
        Vec::new(),
        None,
    );
    let (sink, receiver) = EventSink::channel();
    let mut recorder = MacEventTapRecorder::with_seams(
        sink,
        4_242,
        recording_tap_seams(Arc::clone(&calls), Arc::clone(&captured)),
    )
    .with_context(context);
    let started = recorder.start();
    let callback = lock(&captured)
        .clone()
        .unwrap_or_else(|| Arc::new(|_event_type, _event| {}));

    // Act
    callback(
        TapEventType::LEFT_MOUSE_DOWN,
        SyntheticEvent {
            pid: 100,
            timestamp_ms: 5,
            ..SyntheticEvent::default()
        },
    );
    let event = receiver.try_recv()?;

    // Assert
    assert_eq!(started, Ok(()));
    assert_eq!(
        (event.kind, event.app.and_then(|app| app.bundle_identifier),),
        (EventKind::MouseClick, Some("com.example.app".to_owned()))
    );
    Ok(())
}

#[test]
fn test_record_mac_ax_observer_observe_none_while_active_uninstalls()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let counters = new_counters();
    let captured = Arc::new(Mutex::new(None));
    let seams = counting_seams(&counters, Arc::clone(&captured), true);
    let (sink, _receiver) = EventSink::channel();
    let mut observer = MacAXCaptureObserver::with_seams(sink, 4_242, seams);
    let initial = observer.observe(Some(42));
    let started = observer.start();

    // Act
    let cleared = observer.observe(None);

    // Assert
    assert_eq!((initial, started, cleared), (Ok(()), Ok(()), Ok(())));
    assert_eq!(observer.observed_pid(), None);
    assert_eq!(counters.created.load(Ordering::SeqCst), 1);
    assert_eq!(counters.stopped.load(Ordering::SeqCst), 1);
    Ok(())
}

#[test]
fn test_record_mac_ax_observer_start_twice_keeps_one_observer()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let counters = new_counters();
    let captured = Arc::new(Mutex::new(None));
    let seams = counting_seams(&counters, Arc::clone(&captured), true);
    let (sink, _receiver) = EventSink::channel();
    let mut observer = MacAXCaptureObserver::with_seams(sink, 4_242, seams);
    let observed = observer.observe(Some(42));
    let first = observer.start();

    // Act
    let second = observer.start();

    // Assert
    assert_eq!((observed, first, second), (Ok(()), Ok(()), Ok(())));
    assert_eq!(counters.created.load(Ordering::SeqCst), 1);
    assert_eq!(
        counters.added.load(Ordering::SeqCst),
        AXNotification::ALL.len()
    );
    Ok(())
}

#[test]
fn test_record_merge_target_inherits_existing_optional_fields() {
    // Arrange
    let existing = TargetIdentity {
        pid: Some(7),
        window_id: Some(3),
        ax_path: Some(vec![0, 2]),
        identifier: Some("id-1".to_owned()),
        role: Some("AXButton".to_owned()),
        subrole: Some("AXPress".to_owned()),
        title: Some("Save".to_owned()),
        placeholder: Some("Hint".to_owned()),
        frame: Some(bounds(0.0, 0.0, 10.0, 10.0)),
        web_area_url: Some("https://example.com/page".to_owned()),
    };
    let resolved = target(500, Some(9));

    // Act
    let merged = super::merge_target(resolved, Some(&existing));

    // Assert
    assert_eq!(
        merged,
        TargetIdentity {
            pid: Some(500),
            window_id: Some(9),
            ax_path: Some(vec![0, 2]),
            identifier: Some("id-1".to_owned()),
            role: Some("AXButton".to_owned()),
            subrole: Some("AXPress".to_owned()),
            title: Some("Save".to_owned()),
            placeholder: Some("Hint".to_owned()),
            frame: Some(bounds(0.0, 0.0, 10.0, 10.0)),
            web_area_url: Some("https://example.com/page".to_owned()),
        }
    );
}

#[test]
fn test_record_tap_context_fills_focused_target_pid_and_window() {
    // Arrange
    let resolver = context_resolver(
        4_242,
        Some((500, app_label("com.example.app", "Example"))),
        Vec::new(),
        vec![window_info(
            9,
            500,
            0,
            bounds(0.0, 0.0, 100.0, 100.0),
            Some("Inbox"),
        )],
        Some(TargetIdentity {
            role: Some("AXButton".to_owned()),
            ..TargetIdentity::default()
        }),
    );
    let event = SyntheticEvent {
        pid: 100,
        x: Some(10.0),
        y: Some(20.0),
        ..SyntheticEvent::default()
    };

    // Act
    let context = resolver.tap_context(&event);

    // Assert
    assert_eq!(
        context.target,
        Some(TargetIdentity {
            pid: Some(500),
            window_id: Some(9),
            role: Some("AXButton".to_owned()),
            ..TargetIdentity::default()
        })
    );
}

#[test]
fn test_record_apply_context_replaces_app_and_merges_target() {
    // Arrange
    let mut event = RecordedEvent::new(EventKind::MouseClick, EventSource::EventTap, 5);
    event.app = Some(app_label("com.old", "Old"));
    event.window = Some(EventWindow {
        title: Some("Old".to_owned()),
        url: None,
    });
    event.target = Some(target(7, Some(3)));
    let context = CaptureEventContext {
        app: Some(app_label("com.new", "New")),
        window: None,
        target: Some(target(500, Some(9))),
        frontmost_pid: None,
    };

    // Act
    super::apply_context(&mut event, context);

    // Assert
    assert_eq!(
        (event.app, event.window, event.target,),
        (
            Some(app_label("com.new", "New")),
            Some(EventWindow {
                title: Some("Old".to_owned()),
                url: None,
            }),
            Some(target(500, Some(9))),
        )
    );
}

#[test]
fn test_record_apply_context_keeps_existing_when_context_empty() {
    // Arrange
    let mut event = RecordedEvent::new(EventKind::MouseClick, EventSource::EventTap, 5);
    event.app = Some(app_label("com.old", "Old"));
    event.target = Some(target(7, Some(3)));
    let before = event.clone();

    // Act
    super::apply_context(&mut event, CaptureEventContext::default());

    // Assert
    assert_eq!(event, before);
}

#[test]
fn test_record_capture_window_from_raw_maps_fields() {
    // Arrange
    let raw = RawCgWindowInfo {
        window_number: Some(7),
        owner_pid: Some(500),
        layer: Some(0),
        bounds: Some(bounds(0.0, 0.0, 100.0, 100.0)),
        title: Some("Inbox".to_owned()),
    };

    // Act
    let window = super::capture_window_from_raw(raw);

    // Assert
    assert_eq!(
        window,
        CaptureWindowInfo {
            window_id: Some(7),
            owner_pid: Some(500),
            layer: Some(0),
            bounds: Some(bounds(0.0, 0.0, 100.0, 100.0)),
            title: Some("Inbox".to_owned()),
        }
    );
}

#[test]
fn test_record_capture_window_from_raw_maps_out_of_range_ids_to_none() {
    // Arrange
    let too_large = i64::from(i32::MAX) + 1;
    let raw = RawCgWindowInfo {
        window_number: Some(-1),
        owner_pid: Some(too_large),
        layer: Some(too_large),
        bounds: None,
        title: None,
    };

    // Act
    let window = super::capture_window_from_raw(raw);

    // Assert
    assert_eq!(
        window,
        CaptureWindowInfo {
            window_id: None,
            owner_pid: None,
            layer: None,
            bounds: None,
            title: None,
        }
    );
}

#[test]
fn test_record_capture_windows_from_result_maps_ok_rows() {
    // Arrange
    let result = Ok(vec![RawCgWindowInfo {
        window_number: Some(7),
        owner_pid: Some(500),
        layer: Some(0),
        bounds: Some(bounds(0.0, 0.0, 100.0, 100.0)),
        title: Some("Inbox".to_owned()),
    }]);

    // Act
    let windows = super::capture_windows_from_result(result);

    // Assert
    assert_eq!(
        windows,
        vec![CaptureWindowInfo {
            window_id: Some(7),
            owner_pid: Some(500),
            layer: Some(0),
            bounds: Some(bounds(0.0, 0.0, 100.0, 100.0)),
            title: Some("Inbox".to_owned()),
        }]
    );
}

#[test]
fn test_record_capture_windows_from_result_maps_error_to_empty() {
    // Act
    let windows = super::capture_windows_from_result(Err(PlatformError::Unavailable));

    // Assert
    assert_eq!(windows, Vec::new());
}

#[test]
fn test_record_system_frontmost_matches_workspace() {
    // Arrange
    let expected = objc2_app_kit::NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .map(|app| app.processIdentifier());

    // Act
    let actual = super::system_frontmost_application().map(|(pid, _)| pid);

    // Assert
    assert_eq!(actual, expected);
}

#[test]
fn test_record_system_app_for_pid_matches_running_application()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let pid = i32::try_from(std::process::id())?;
    let expected =
        objc2_app_kit::NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
            .filter(|app| !app.isTerminated())
            .and_then(|app| {
                let bundle = app.bundleIdentifier().map(|value| value.to_string());
                let name = app.localizedName().map(|value| value.to_string());
                (bundle.is_some() || name.is_some()).then_some(EventApp {
                    bundle_identifier: bundle,
                    name,
                })
            });

    // Act
    let actual = super::system_app_for_pid(pid);

    // Assert
    assert_eq!(actual, expected);
    Ok(())
}

#[test]
fn test_record_system_context_resolver_skips_recorder_pid_target()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let pid = i32::try_from(std::process::id())?;
    let resolver = CaptureContextResolver::system(pid);

    // Act
    let context = resolver.pid_context(pid, None);

    // Assert
    assert_eq!(context.target, None);
    Ok(())
}

#[test]
fn test_record_mac_event_tap_recorder_enriches_context_and_notifies_frontmost()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let calls = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::new(Mutex::new(None));
    let seen = Arc::new(Mutex::new(None));
    let seen_slot = Arc::clone(&seen);
    let context = context_resolver(
        4_242,
        Some((500, app_label("com.example.app", "Example"))),
        vec![(500, app_label("com.example.app", "Example"))],
        vec![window_info(
            9,
            500,
            0,
            bounds(0.0, 0.0, 100.0, 100.0),
            Some("Inbox"),
        )],
        Some(target(500, Some(9))),
    );
    let (sink, receiver) = EventSink::channel();
    let mut recorder = MacEventTapRecorder::with_seams(
        sink,
        4_242,
        recording_tap_seams(Arc::clone(&calls), Arc::clone(&captured)),
    )
    .with_context(context);
    recorder.set_frontmost_listener(Arc::new(move |pid| {
        *lock(&seen_slot) = Some(pid);
    }));
    let started = recorder.start();
    let callback = lock(&captured)
        .clone()
        .unwrap_or_else(|| Arc::new(|_event_type, _event| {}));

    // Act
    callback(
        TapEventType::LEFT_MOUSE_DOWN,
        SyntheticEvent {
            pid: 100,
            x: Some(10.0),
            y: Some(20.0),
            timestamp_ms: 5,
            ..SyntheticEvent::default()
        },
    );
    let event = receiver.try_recv()?;

    // Assert
    assert_eq!(started, Ok(()));
    assert_eq!(
        (
            event.kind,
            event.app,
            event.window,
            event.target,
            *lock(&seen),
        ),
        (
            EventKind::MouseClick,
            Some(app_label("com.example.app", "Example")),
            Some(EventWindow {
                title: Some("Inbox".to_owned()),
                url: None,
            }),
            Some(target(500, Some(9))),
            Some(500),
        )
    );
    Ok(())
}

#[test]
fn test_record_mac_ax_observer_selection_event_attaches_context()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut seams = base_seams();
    seams.read_selection = Arc::new(|_pid| SelectionSnapshot {
        range: Some(TextRange {
            location: 1,
            length: 2,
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
    let context = context_resolver(
        4_242,
        None,
        vec![(42, app_label("com.example.app", "Example"))],
        vec![window_info(
            7,
            42,
            0,
            bounds(0.0, 0.0, 100.0, 100.0),
            Some("Inbox"),
        )],
        None,
    );
    let (sink, _receiver) = EventSink::channel();
    let observer = MacAXCaptureObserver::with_seams(sink, 4_242, seams).with_context(context);

    // Act
    let event = observer.selection_event(42, Some(7), 5);

    // Assert
    assert_eq!(
        event.map(|value| (value.app, value.window, value.target)),
        Some((
            Some(app_label("com.example.app", "Example")),
            Some(EventWindow {
                title: Some("Inbox".to_owned()),
                url: None,
            }),
            Some(TargetIdentity {
                pid: Some(42),
                window_id: Some(7),
                role: Some("AXButton".to_owned()),
                ..TargetIdentity::default()
            }),
        ))
    );
    Ok(())
}

#[test]
fn test_record_mac_ax_observer_callback_enriches_selection_context()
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
    let context = context_resolver(
        4_242,
        None,
        vec![(42, app_label("com.example.app", "Example"))],
        vec![window_info(
            7,
            42,
            0,
            bounds(0.0, 0.0, 100.0, 100.0),
            Some("Inbox"),
        )],
        Some(target(42, Some(7))),
    );
    let (sink, receiver) = EventSink::channel();
    let mut observer = MacAXCaptureObserver::with_seams(sink, 4_242, seams).with_context(context);
    let observed = observer.observe(Some(42));
    let started = observer.start();
    let callback = callback_from(&captured);

    // Act
    callback(AXNotification::SelectedTextChanged, 9);
    let event = receiver.try_recv()?;

    // Assert
    assert_eq!((observed, started), (Ok(()), Ok(())));
    assert_eq!(
        (event.kind, event.app, event.window, event.target),
        (
            EventKind::SelectionChanged,
            Some(app_label("com.example.app", "Example")),
            Some(EventWindow {
                title: Some("Inbox".to_owned()),
                url: None,
            }),
            Some(target(42, Some(7))),
        )
    );
    Ok(())
}

#[test]
fn test_record_mac_ax_observer_observe_same_pid_while_active_skips_reinstall()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let counters = new_counters();
    let captured = Arc::new(Mutex::new(None));
    let seams = counting_seams(&counters, Arc::clone(&captured), true);
    let (sink, _receiver) = EventSink::channel();
    let mut observer = MacAXCaptureObserver::with_seams(sink, 4_242, seams);
    let first = observer.observe(Some(42));
    let started = observer.start();

    // Act
    let second = observer.observe(Some(42));

    // Assert
    assert_eq!((first, started, second), (Ok(()), Ok(()), Ok(())));
    assert_eq!(
        (
            counters.created.load(Ordering::SeqCst),
            counters.stopped.load(Ordering::SeqCst),
            counters.added.load(Ordering::SeqCst),
        ),
        (1, 0, AXNotification::ALL.len())
    );
    Ok(())
}

#[test]
fn test_record_mac_ax_observer_observe_same_pid_while_inactive_is_idempotent()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let counters = new_counters();
    let captured = Arc::new(Mutex::new(None));
    let seams = counting_seams(&counters, Arc::clone(&captured), true);
    let (sink, _receiver) = EventSink::channel();
    let mut observer = MacAXCaptureObserver::with_seams(sink, 4_242, seams);

    // Act
    let first = observer.observe(Some(42));
    let second = observer.observe(Some(42));
    let started = observer.start();

    // Assert
    assert_eq!((first, second, started), (Ok(()), Ok(()), Ok(())));
    assert_eq!(counters.created.load(Ordering::SeqCst), 1);
    Ok(())
}

#[test]
fn test_record_mac_capture_source_follows_frontmost_pid_for_ax_observer()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let counters = new_counters();
    let ax_captured = Arc::new(Mutex::new(None));
    let ax_seams = counting_seams(&counters, Arc::clone(&ax_captured), true);
    let calls = Arc::new(Mutex::new(Vec::new()));
    let tap_captured = Arc::new(Mutex::new(None));
    let context = context_resolver(
        4_242,
        Some((77, app_label("com.example.app", "Example"))),
        vec![(77, app_label("com.example.app", "Example"))],
        Vec::new(),
        None,
    );
    let (sink, receiver) = EventSink::channel();
    let tap = MacEventTapRecorder::with_seams(
        sink.clone(),
        4_242,
        recording_tap_seams(Arc::clone(&calls), Arc::clone(&tap_captured)),
    )
    .with_context(context.clone());
    let ax = MacAXCaptureObserver::with_seams(sink.clone(), 4_242, ax_seams).with_context(context);
    let mut source = super::MacCaptureSource::from_parts(tap, ax);
    source.arm(sink);
    let initial = source.ax.observe(Some(42));
    let started = source.start();
    let callback = lock(&tap_captured)
        .clone()
        .unwrap_or_else(|| Arc::new(|_event_type, _event| {}));

    // Act
    callback(
        TapEventType::LEFT_MOUSE_DOWN,
        SyntheticEvent {
            pid: 100,
            timestamp_ms: 5,
            ..SyntheticEvent::default()
        },
    );
    let first = receiver.try_recv()?;
    let observed = source.ax.observed_pid();
    callback(
        TapEventType::LEFT_MOUSE_DOWN,
        SyntheticEvent {
            pid: 100,
            timestamp_ms: 6,
            ..SyntheticEvent::default()
        },
    );
    let second = receiver.try_recv()?;
    source.stop();

    // Assert
    assert_eq!((initial, started), (Ok(()), Ok(())));
    assert_eq!(
        (first.kind, second.kind),
        (EventKind::MouseClick, EventKind::MouseClick)
    );
    assert_eq!(observed, Some(77));
    assert_eq!(counters.created.load(Ordering::SeqCst), 2);
    assert_eq!(counters.stopped.load(Ordering::SeqCst), 2);
    assert_eq!(
        counters.added.load(Ordering::SeqCst),
        2 * AXNotification::ALL.len()
    );
    Ok(())
}

#[test]
fn test_record_mac_capture_source_suppresses_excluded_app_event()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let context = context_resolver(
        4_242,
        Some((500, app_label("com.apple.SecurityAgent", "SecurityAgent"))),
        vec![(500, app_label("com.apple.SecurityAgent", "SecurityAgent"))],
        Vec::new(),
        None,
    );

    // Act
    let recorded = tap_event_with_context(
        context,
        TapEventType::LEFT_MOUSE_DOWN,
        SyntheticEvent {
            pid: 100,
            timestamp_ms: 5,
            ..SyntheticEvent::default()
        },
    )?;
    let disposition = RecordFilter::standard().disposition(&recorded);

    // Assert
    assert_eq!(
        recorded
            .app
            .as_ref()
            .and_then(|app| app.bundle_identifier.as_deref()),
        Some("com.apple.SecurityAgent")
    );
    assert_eq!(disposition, RecordDisposition::APPLICATION_EXCLUDED);
    Ok(())
}

#[test]
fn test_record_mac_capture_source_suppresses_private_browsing_window_event()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let context = context_resolver(
        4_242,
        Some((500, app_label("com.apple.Safari", "Safari"))),
        vec![(500, app_label("com.apple.Safari", "Safari"))],
        vec![window_info(
            9,
            500,
            0,
            bounds(0.0, 0.0, 100.0, 100.0),
            Some("Private Browsing"),
        )],
        None,
    );

    // Act
    let recorded = tap_event_with_context(
        context,
        TapEventType::LEFT_MOUSE_DOWN,
        SyntheticEvent {
            pid: 100,
            x: Some(10.0),
            y: Some(20.0),
            timestamp_ms: 5,
            ..SyntheticEvent::default()
        },
    )?;
    let disposition = RecordFilter::standard().disposition(&recorded);

    // Assert
    assert_eq!(
        recorded
            .window
            .as_ref()
            .and_then(|window| window.title.as_deref()),
        Some("Private Browsing")
    );
    assert_eq!(disposition, RecordDisposition::PRIVATE_BROWSING_EXCLUDED);
    Ok(())
}

#[test]
fn test_record_mac_capture_source_records_normal_app_event()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let context = context_resolver(
        4_242,
        Some((500, app_label("com.example.app", "Example"))),
        vec![(500, app_label("com.example.app", "Example"))],
        vec![window_info(
            9,
            500,
            0,
            bounds(0.0, 0.0, 100.0, 100.0),
            Some("Inbox"),
        )],
        None,
    );

    // Act
    let recorded = tap_event_with_context(
        context,
        TapEventType::LEFT_MOUSE_DOWN,
        SyntheticEvent {
            pid: 100,
            x: Some(10.0),
            y: Some(20.0),
            timestamp_ms: 5,
            ..SyntheticEvent::default()
        },
    )?;
    let disposition = RecordFilter::standard().disposition(&recorded);

    // Assert
    assert_eq!(
        (
            recorded
                .app
                .as_ref()
                .and_then(|app| app.bundle_identifier.as_deref()),
            recorded
                .window
                .as_ref()
                .and_then(|window| window.title.as_deref()),
            disposition,
        ),
        (
            Some("com.example.app"),
            Some("Inbox"),
            RecordDisposition::RECORD
        )
    );
    Ok(())
}

#[test]
fn test_record_mac_capture_source_with_observed_pid_sets_observer_pid() {
    // Arrange
    let pid = Some(42);

    // Act
    let source = super::MacCaptureSource::with_observed_pid(pid);

    // Assert
    assert_eq!(source.ax.observed_pid(), pid);
}

#[test]
fn test_record_mac_capture_source_new_has_no_observed_pid() {
    // Act
    let source = super::MacCaptureSource::new();

    // Assert
    assert_eq!(source.ax.observed_pid(), None);
}

#[test]
fn test_record_mac_capture_source_default_has_no_observed_pid() {
    // Act
    let source = <super::MacCaptureSource as Default>::default();

    // Assert
    assert_eq!(source.ax.observed_pid(), None);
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

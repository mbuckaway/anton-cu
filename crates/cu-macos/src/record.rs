// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS recording capture sources (RT76).
//!
//! The module holds the global event-tap recorder and the accessibility
//! capture observer. All foreign calls live in `crate::ffi`; this module
//! holds the safe logic over injectable seams, so the default tests never
//! need an event tap, an accessibility grant or a live run loop.
//!
//! A platform callback only decodes one event, pushes it into the shared
//! [`EventSink`] channel and returns. It never runs normalisation, filtering,
//! redaction or storage code on its own thread.

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use cu_core::clock::Clock;
use cu_core::observation::bounds::CaptureBounds;
use cu_core::platform::{
    AppLabel, CaptureRequest, ObservationProvider, PlatformError, WindowBounds,
};
use cu_core::record::ax::{
    AXCaptureObserver, AXNotification, AXNotificationEvent, AXSelectionReader, AXTargetResolver,
    AXTreeCapture, CapturedTree, SelectionSnapshot,
};
use cu_core::record::event::{RecordedEvent, TargetIdentity, TextRange};
use cu_core::record::source::{EventSink, RecordingSource, SourceError};
use cu_core::record::tap::{EventTapRecorder, RECORDED_EVENT_MASK, SyntheticEvent, TapEventType};

use crate::ax::attrs::RawValue;
use crate::ax::live::LiveObservation;
use crate::ffi::{AxElement, AxObserverGuard, RecordingTap};

/// The monotonic clock for the recording capture sources.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        static ORIGIN: OnceLock<Instant> = OnceLock::new();
        ORIGIN.get_or_init(Instant::now).elapsed()
    }
}

fn duration_ms(duration: Duration) -> i64 {
    i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
}

fn current_pid() -> i32 {
    i32::try_from(std::process::id()).unwrap_or(i32::MAX)
}

/// Hold the opaque handle of one installed event tap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TapHandle(u64);

impl TapHandle {
    /// Create a handle from a seam token.
    #[must_use]
    pub const fn new(id: u64) -> Self {
        Self(id)
    }

    /// Return the seam token.
    #[must_use]
    pub const fn id(self) -> u64 {
        self.0
    }
}

/// The callback that the tap seam invokes for one decoded event.
pub type TapCallback = Arc<dyn Fn(TapEventType, SyntheticEvent) + Send + Sync>;

type PostGlobalFn = dyn Fn(&SyntheticEvent) -> Result<(), PlatformError> + Send + Sync;
type WarpCursorFn = dyn Fn(f64, f64) -> Result<(), PlatformError> + Send + Sync;
type AddNotificationFn = dyn Fn(&ObserverHandle, AXNotification) -> bool + Send + Sync;
type ResolveAtFn =
    dyn Fn(f64, f64, Option<i32>, Option<u32>) -> Option<TargetIdentity> + Send + Sync;
type CaptureLinesFn = dyn Fn(i32, Option<u32>) -> Vec<(usize, String)> + Send + Sync;

/// The callbacks that back [`MacEventTapRecorder`].
#[derive(Clone)]
pub struct TapSeams {
    /// Create a listen-only tap and return its handle when accepted.
    pub create_tap: Arc<dyn Fn(u64, TapCallback) -> Option<TapHandle> + Send + Sync>,
    /// Stop and release one tap handle.
    pub stop_tap: Arc<dyn Fn(&TapHandle) + Send + Sync>,
    /// The prohibited global post (RD-6); the recorder never calls it.
    pub post_global: Arc<PostGlobalFn>,
    /// The prohibited cursor warp (RD-6); the recorder never calls it.
    pub warp_cursor: Arc<WarpCursorFn>,
}

impl fmt::Debug for TapSeams {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("TapSeams").finish_non_exhaustive()
    }
}

impl TapSeams {
    /// Build the real macOS seams over `crate::ffi`.
    #[must_use]
    pub fn system() -> Self {
        let taps: Arc<Mutex<HashMap<u64, RecordingTap>>> = Arc::new(Mutex::new(HashMap::new()));
        let next_id = Arc::new(AtomicU64::new(1));
        let create_taps = Arc::clone(&taps);
        let stop_taps = Arc::clone(&taps);
        Self {
            create_tap: Arc::new(move |mask, callback| {
                let tap = crate::ffi::create_recording_tap(mask, callback)?;
                let id = next_id.fetch_add(1, Ordering::SeqCst);
                let mut map = create_taps.lock().ok()?;
                map.insert(id, tap);
                Some(TapHandle::new(id))
            }),
            stop_tap: Arc::new(move |handle| {
                if let Ok(mut map) = stop_taps.lock() {
                    let _ = map.remove(&handle.id());
                }
            }),
            post_global: Arc::new(|_event| Err(PlatformError::Denied)),
            warp_cursor: Arc::new(|_x, _y| Err(PlatformError::Denied)),
        }
    }
}

/// The macOS global mouse/key recorder over the event-tap seam.
pub struct MacEventTapRecorder {
    recorder: EventTapRecorder,
    seams: TapSeams,
    handle: Option<TapHandle>,
}

impl fmt::Debug for MacEventTapRecorder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MacEventTapRecorder")
            .field("recorder_pid", &self.recorder.recorder_pid())
            .finish_non_exhaustive()
    }
}

impl MacEventTapRecorder {
    /// Build the recorder wired to the live event-tap binding.
    #[must_use]
    pub fn new(sink: EventSink) -> Self {
        let recorder = EventTapRecorder::init(sink);
        Self {
            recorder,
            seams: TapSeams::system(),
            handle: None,
        }
    }

    /// Build the recorder over injected seams and a chosen recorder pid.
    #[must_use]
    pub fn with_seams(sink: EventSink, recorder_pid: i32, seams: TapSeams) -> Self {
        Self {
            recorder: EventTapRecorder::with_recorder_pid(sink, recorder_pid),
            seams,
            handle: None,
        }
    }

    /// Return the recorder process id whose events are dropped.
    #[must_use]
    pub const fn recorder_pid(&self) -> i32 {
        self.recorder.recorder_pid()
    }
}

impl RecordingSource for MacEventTapRecorder {
    fn start(&mut self) -> Result<(), SourceError> {
        if self.handle.is_some() {
            return Ok(());
        }
        let recorder = self.recorder.clone();
        let callback: TapCallback = Arc::new(move |event_type, event| {
            let _ = recorder.handle_event(event_type, &event);
        });
        let handle = (self.seams.create_tap)(RECORDED_EVENT_MASK, callback)
            .ok_or(SourceError::Unavailable)?;
        self.handle = Some(handle);
        Ok(())
    }

    fn stop(&mut self) {
        if let Some(handle) = self.handle.take() {
            (self.seams.stop_tap)(&handle);
        }
        RecordingSource::stop(&mut self.recorder);
    }

    fn arm(&mut self, sink: EventSink) {
        RecordingSource::arm(&mut self.recorder, sink);
    }
}

/// Hold the opaque handle of one installed accessibility observer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObserverHandle(u64);

impl ObserverHandle {
    /// Create a handle from a seam token.
    #[must_use]
    pub const fn new(id: u64) -> Self {
        Self(id)
    }

    /// Return the seam token.
    #[must_use]
    pub const fn id(self) -> u64 {
        self.0
    }
}

/// The callback that the observer seam invokes for one notification.
pub type AxNotificationCallback = Arc<dyn Fn(AXNotification, i64) + Send + Sync>;

/// The callbacks that back [`MacAXCaptureObserver`].
#[derive(Clone)]
pub struct AxObserverSeams {
    /// Create an observer for `pid` and return its handle.
    pub create_observer:
        Arc<dyn Fn(i32, AxNotificationCallback) -> Option<ObserverHandle> + Send + Sync>,
    /// Register one notification on an observer handle.
    pub add_notification: Arc<AddNotificationFn>,
    /// Stop and release one observer handle.
    pub stop_observer: Arc<dyn Fn(&ObserverHandle) + Send + Sync>,
    /// Read the raw selection snapshot for `pid`.
    pub read_selection: Arc<dyn Fn(i32) -> SelectionSnapshot + Send + Sync>,
    /// Resolve the focused target for `pid` and a window hint.
    pub resolve_focused: Arc<dyn Fn(i32, Option<u32>) -> Option<TargetIdentity> + Send + Sync>,
    /// Resolve the target at a screen point.
    pub resolve_at: Arc<ResolveAtFn>,
    /// Read the window frame for a window id.
    pub window_frame: Arc<dyn Fn(Option<u32>) -> Option<WindowBounds> + Send + Sync>,
    /// Capture the raw `(depth, line)` tree entries for `pid` and a window hint.
    pub capture_lines: Arc<CaptureLinesFn>,
    /// Read the monotonic time for the capture deadline.
    pub clock: Arc<dyn Clock + Send + Sync>,
}

impl fmt::Debug for AxObserverSeams {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AxObserverSeams")
            .finish_non_exhaustive()
    }
}

fn read_string_attribute(element: &AxElement, name: &str) -> Option<String> {
    match crate::ffi::copy_attribute_raw(element, name) {
        (0, Some(RawValue::String(text))) => Some(text),
        _ => None,
    }
}

fn target_from_element(pid: i32, element: &AxElement, window_hint: Option<u32>) -> TargetIdentity {
    let frame = crate::ffi::element_frame(element).map(|[x, y, width, height]| WindowBounds {
        x,
        y,
        width,
        height,
    });
    let window_id = window_hint.or_else(|| crate::ffi::element_window_id(element).ok());
    TargetIdentity {
        pid: Some(pid),
        window_id,
        ax_path: None,
        identifier: read_string_attribute(element, "AXIdentifier"),
        role: read_string_attribute(element, "AXRole"),
        subrole: read_string_attribute(element, "AXSubrole"),
        title: read_string_attribute(element, "AXTitle"),
        placeholder: read_string_attribute(element, "AXPlaceholderValue"),
        frame,
        web_area_url: read_string_attribute(element, "AXURL"),
    }
}

fn system_read_selection(pid: i32) -> SelectionSnapshot {
    let (_, focused) =
        crate::ffi::copy_focused_ui_element(pid, crate::ax::read::MESSAGING_TIMEOUT_SECONDS);
    let Some(focused) = focused else {
        return SelectionSnapshot::default();
    };
    let selected_text = match crate::ffi::copy_attribute_raw(&focused, "AXSelectedText") {
        (0, Some(RawValue::String(text))) => Some(text),
        _ => None,
    };
    let range =
        crate::ffi::copy_selected_text_range(&focused).map(|(location, length)| TextRange {
            location: i64::try_from(location).unwrap_or(i64::MAX),
            length: i64::try_from(length).unwrap_or(i64::MAX),
        });
    let items = crate::ffi::copy_attribute_elements(&focused, "AXSelectedChildren")
        .unwrap_or_default()
        .into_iter()
        .filter_map(
            |child| match crate::ffi::copy_attribute_raw(&child, "AXTitle") {
                (0, Some(RawValue::String(text))) => Some(text),
                _ => None,
            },
        )
        .collect();
    let target = Some(target_from_element(pid, &focused, None));
    SelectionSnapshot {
        target,
        range,
        items,
        selected_text,
    }
}

fn system_resolve_focused(pid: i32, window_hint: Option<u32>) -> Option<TargetIdentity> {
    let (_, focused) =
        crate::ffi::copy_focused_ui_element(pid, crate::ax::read::MESSAGING_TIMEOUT_SECONDS);
    let focused = focused?;
    Some(target_from_element(pid, &focused, window_hint))
}

fn system_resolve_at(
    x: f64,
    y: f64,
    pid_hint: Option<i32>,
    window_hint: Option<u32>,
) -> Option<TargetIdentity> {
    let pid = pid_hint?;
    let element = crate::ffi::element_at_position(pid, [x, y])?;
    Some(target_from_element(pid, &element, window_hint))
}

fn system_window_frame(window_id: Option<u32>) -> Option<WindowBounds> {
    let window_id = window_id?;
    crate::ffi::window_bounds(window_id)
}

fn system_app_label(pid: i32) -> Option<AppLabel> {
    let app = objc2_app_kit::NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
    let bundle_id = app.bundleIdentifier().map(|value| value.to_string());
    let name = app.localizedName().map(|value| value.to_string());
    Some(AppLabel { bundle_id, name })
}

fn system_capture_lines(pid: i32, window_id: Option<u32>) -> Vec<(usize, String)> {
    let observation = LiveObservation::<AxElement>::system(Arc::new(system_app_label));
    let request = CaptureRequest { pid, window_id };
    let Ok(snapshot) = observation.capture_snapshot(&request) else {
        return Vec::new();
    };
    snapshot
        .nodes
        .into_iter()
        .map(|node| (node.depth, node.description))
        .collect()
}

impl AxObserverSeams {
    /// Build the real macOS seams over `crate::ffi`.
    #[must_use]
    pub fn system() -> Self {
        let observers: Arc<Mutex<HashMap<u64, AxObserverGuard>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let next_id = Arc::new(AtomicU64::new(1));
        let clock: Arc<dyn Clock + Send + Sync> = Arc::new(SystemClock);
        let create_observers = Arc::clone(&observers);
        let add_observers = Arc::clone(&observers);
        let stop_observers = Arc::clone(&observers);
        let create_clock = Arc::clone(&clock);
        Self {
            create_observer: Arc::new(move |pid, callback| {
                let clock = Arc::clone(&create_clock);
                let raw_callback: Arc<dyn Fn(AXNotification) + Send + Sync> =
                    Arc::new(move |notification| {
                        callback(notification, duration_ms(clock.now()));
                    });
                let guard = crate::ffi::create_ax_observer(pid, raw_callback)?;
                let id = next_id.fetch_add(1, Ordering::SeqCst);
                let mut map = create_observers.lock().ok()?;
                map.insert(id, guard);
                Some(ObserverHandle::new(id))
            }),
            add_notification: Arc::new(move |handle, notification| match add_observers.lock() {
                Ok(map) => map
                    .get(&handle.id())
                    .is_some_and(|guard| guard.add_notification(notification)),
                Err(_) => false,
            }),
            stop_observer: Arc::new(move |handle| {
                if let Ok(mut map) = stop_observers.lock() {
                    let _ = map.remove(&handle.id());
                }
            }),
            read_selection: Arc::new(system_read_selection),
            resolve_focused: Arc::new(system_resolve_focused),
            resolve_at: Arc::new(system_resolve_at),
            window_frame: Arc::new(system_window_frame),
            capture_lines: Arc::new(system_capture_lines),
            clock,
        }
    }
}

/// The macOS accessibility capture observer over injectable seams.
pub struct MacAXCaptureObserver {
    core: AXCaptureObserver,
    seams: AxObserverSeams,
    selection_reader: AXSelectionReader,
    resolver: AXTargetResolver,
    handle: Option<ObserverHandle>,
}

impl fmt::Debug for MacAXCaptureObserver {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MacAXCaptureObserver")
            .field("recorder_pid", &self.core.recorder_pid())
            .field("observed_pid", &self.core.observed_pid())
            .finish_non_exhaustive()
    }
}

impl MacAXCaptureObserver {
    /// Build the observer wired to the live accessibility binding.
    #[must_use]
    pub fn new(sink: EventSink) -> Self {
        Self::with_seams(sink, current_pid(), AxObserverSeams::system())
    }

    /// Build the observer over injected seams and a chosen recorder pid.
    #[must_use]
    pub fn with_seams(sink: EventSink, recorder_pid: i32, seams: AxObserverSeams) -> Self {
        let selection_reader = AXSelectionReader::new(Arc::clone(&seams.read_selection));
        let resolver = AXTargetResolver::new(
            Arc::clone(&seams.resolve_focused),
            Arc::clone(&seams.resolve_at),
            Arc::clone(&seams.window_frame),
            recorder_pid,
        );
        let core = AXCaptureObserver::new(sink, recorder_pid, selection_reader.clone());
        Self {
            core,
            seams,
            selection_reader,
            resolver,
            handle: None,
        }
    }

    /// Return the recorder process id whose notifications are dropped.
    #[must_use]
    pub const fn recorder_pid(&self) -> i32 {
        self.core.recorder_pid()
    }

    /// Return whether the observer is active.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.core.is_active()
    }

    /// Return the currently observed process id.
    #[must_use]
    pub const fn observed_pid(&self) -> Option<i32> {
        self.core.observed_pid()
    }

    /// Return the bounded selection reader.
    #[must_use]
    pub const fn selection_reader(&self) -> &AXSelectionReader {
        &self.selection_reader
    }

    /// Return the bounded target resolver.
    #[must_use]
    pub const fn target_resolver(&self) -> &AXTargetResolver {
        &self.resolver
    }

    /// Observe `pid`, or stop observing when `pid` is `None`.
    ///
    /// # Errors
    ///
    /// Return [`SourceError::Unavailable`] when an active observer cannot be
    /// installed for `pid`.
    pub fn observe(&mut self, pid: Option<i32>) -> Result<(), SourceError> {
        self.uninstall_observer();
        self.core.set_observed_pid(pid);
        if !self.core.is_active() {
            return Ok(());
        }
        let Some(pid) = pid else {
            return Ok(());
        };
        self.install_observer(pid)
    }

    /// Build one bounded selection event and attach the resolved target.
    #[must_use]
    pub fn selection_event(
        &self,
        pid: i32,
        window_hint: Option<u32>,
        timestamp_ms: i64,
    ) -> Option<RecordedEvent> {
        let mut event = self.selection_reader.event(pid, timestamp_ms)?;
        if let Some(target) = self.resolver.focused(pid, window_hint) {
            event.target = Some(target);
        }
        Some(event)
    }

    /// Return the bounded focused target for `pid`.
    #[must_use]
    pub fn focused_target(&self, pid: i32, window_hint: Option<u32>) -> Option<TargetIdentity> {
        self.resolver.focused(pid, window_hint)
    }

    /// Return the bounded target at one screen point.
    #[must_use]
    pub fn resolve_target_at(
        &self,
        x: f64,
        y: f64,
        pid_hint: Option<i32>,
        window_hint: Option<u32>,
    ) -> Option<TargetIdentity> {
        self.resolver.resolve_at(x, y, pid_hint, window_hint)
    }

    /// Return the window frame for `window_id`.
    #[must_use]
    pub fn window_frame(&self, window_id: Option<u32>) -> Option<WindowBounds> {
        self.resolver.window_frame(window_id)
    }

    /// Capture one accessibility tree within the shared capture bounds.
    #[must_use]
    pub fn capture_tree(&self, pid: i32, window_id: Option<u32>) -> CapturedTree {
        let mut capture = AXTreeCapture::new(self.seams.clock.as_ref(), CaptureBounds::DEFAULT);
        for (depth, line) in (self.seams.capture_lines)(pid, window_id) {
            let _ = capture.visit(depth, &line);
        }
        CapturedTree {
            lines: capture.lines().to_vec(),
            reasons: capture.reasons().clone(),
        }
    }

    fn install_observer(&mut self, pid: i32) -> Result<(), SourceError> {
        if self.handle.is_some() {
            return Ok(());
        }
        let core = self.core.clone();
        let callback: AxNotificationCallback = Arc::new(move |notification, timestamp_ms| {
            let _ = core.handle_notification(AXNotificationEvent {
                pid,
                notification,
                timestamp_ms,
            });
        });
        let handle = (self.seams.create_observer)(pid, callback).ok_or(SourceError::Unavailable)?;
        for notification in AXNotification::ALL {
            if !(self.seams.add_notification)(&handle, notification) {
                (self.seams.stop_observer)(&handle);
                return Err(SourceError::Unavailable);
            }
        }
        self.handle = Some(handle);
        Ok(())
    }

    fn uninstall_observer(&mut self) {
        if let Some(handle) = self.handle.take() {
            (self.seams.stop_observer)(&handle);
        }
    }
}

impl RecordingSource for MacAXCaptureObserver {
    fn start(&mut self) -> Result<(), SourceError> {
        let _ = RecordingSource::start(&mut self.core);
        if let Some(pid) = self.core.observed_pid() {
            self.install_observer(pid)?;
        }
        Ok(())
    }

    fn stop(&mut self) {
        self.uninstall_observer();
        RecordingSource::stop(&mut self.core);
    }

    fn arm(&mut self, sink: EventSink) {
        RecordingSource::arm(&mut self.core, sink);
    }
}

/// The composite live capture source: the global event tap and the
/// accessibility observer share one sink.
pub struct MacCaptureSource {
    tap: MacEventTapRecorder,
    ax: MacAXCaptureObserver,
}

impl fmt::Debug for MacCaptureSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MacCaptureSource")
            .field("tap", &self.tap)
            .field("ax", &self.ax)
            .finish()
    }
}

impl MacCaptureSource {
    /// Build the composite source over the live macOS seams.
    #[must_use]
    pub fn new() -> Self {
        Self::with_observed_pid(None)
    }

    /// Build the composite source and observe the accessibility notifications
    /// of `pid` when one is supplied.
    #[must_use]
    pub fn with_observed_pid(pid: Option<i32>) -> Self {
        let (sink, _receiver) = EventSink::channel();
        let mut ax = MacAXCaptureObserver::new(sink.clone());
        if let Some(pid) = pid {
            let _ = ax.observe(Some(pid));
        }
        Self {
            tap: MacEventTapRecorder::new(sink),
            ax,
        }
    }

    /// Build a composite source over injected parts.
    #[must_use]
    pub const fn from_parts(tap: MacEventTapRecorder, ax: MacAXCaptureObserver) -> Self {
        Self { tap, ax }
    }
}

impl Default for MacCaptureSource {
    fn default() -> Self {
        Self::new()
    }
}

impl RecordingSource for MacCaptureSource {
    fn start(&mut self) -> Result<(), SourceError> {
        self.tap.start()?;
        if let Err(error) = self.ax.start() {
            self.tap.stop();
            return Err(error);
        }
        Ok(())
    }

    fn stop(&mut self) {
        self.ax.stop();
        self.tap.stop();
    }

    fn arm(&mut self, sink: EventSink) {
        self.tap.arm(sink.clone());
        self.ax.arm(sink);
    }
}

#[cfg(test)]
mod tests;

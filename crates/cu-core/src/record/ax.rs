// SPDX-License-Identifier: LicenseRef-Proprietary

//! The accessibility capture contracts for the recording plane (RT76).
//!
//! The module holds the window watcher with its debounce and suppression
//! precheck, the tree differ, the bounded selection reader, the bounded target
//! resolver, the bounded tree capture, and the accessibility notification
//! observer contract. Capture bounds come from
//! [`crate::observation::bounds`] so the recorder shares the `ax01` limits.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::clock::Clock;
use crate::observation::bounds::{CaptureBounds, MAX_ATTR_BYTES, MAX_DEPTH};
use crate::observation::truncation::{TruncationReason, TruncationReasons};
use crate::platform::WindowBounds;

use super::event::{
    AXPayload, EventApp, EventKind, EventSource, EventWindow, RecordedEvent, TargetIdentity,
    TextRange,
};
use super::source::{EventSink, RecordingSource, SourceError};

/// The maximum number of selected item labels kept in one event.
pub const MAX_SELECTED_ITEMS: usize = 32;

/// The maximum character length kept for one selected item label.
pub const MAX_ITEM_LABEL_LENGTH: usize = 120;

/// The maximum character length kept for one target identity string.
pub const MAX_TARGET_FIELD_LENGTH: usize = 256;

/// The maximum accessibility path length kept for one target identity.
pub const MAX_AX_PATH_LENGTH: usize = MAX_DEPTH + 1;

type SuppressionFn = dyn Fn(i32, Option<&EventApp>, Option<&EventWindow>) -> bool + Send;
type SelectionReadFn = dyn Fn(i32) -> SelectionSnapshot + Send + Sync;
type ReadFocusedFn = dyn Fn(i32, Option<u32>) -> Option<TargetIdentity> + Send + Sync;
type ReadAtPointFn =
    dyn Fn(f64, f64, Option<i32>, Option<u32>) -> Option<TargetIdentity> + Send + Sync;
type ReadWindowFrameFn = dyn Fn(Option<u32>) -> Option<WindowBounds> + Send + Sync;

/// Hold one accessibility tree payload pair produced by [`AXTreeDiffer`].
fn full_tree_payload(lines: &[String]) -> AXPayload {
    AXPayload {
        mode: "full".to_owned(),
        text: lines.join("\n"),
    }
}

/// Hold one diff payload between two tree line lists.
fn diff_payload(old: &[String], new: &[String]) -> AXPayload {
    let mut parts = Vec::new();
    for line in old {
        if !new.contains(line) {
            parts.push(format!("- {line}"));
        }
    }
    for line in new {
        if !old.contains(line) {
            parts.push(format!("+ {line}"));
        }
    }
    AXPayload {
        mode: "diff".to_owned(),
        text: parts.join("\n"),
    }
}

/// Store the first tree in full and later trees as a diff.
#[derive(Debug, Clone, Default)]
pub struct AXTreeDiffer {
    previous: Option<Vec<String>>,
}

impl AXTreeDiffer {
    /// Create an empty differ.
    #[must_use]
    pub const fn new() -> Self {
        Self { previous: None }
    }

    /// Forget the previous tree, so the next payload is a full tree.
    pub fn reset(&mut self) {
        self.previous = None;
    }

    /// Build a full-tree payload for `lines`.
    #[must_use]
    pub fn full_tree(lines: &[String]) -> AXPayload {
        full_tree_payload(lines)
    }

    /// Build a diff payload between `old` and `new`.
    #[must_use]
    pub fn diff(old: &[String], new: &[String]) -> AXPayload {
        diff_payload(old, new)
    }

    /// Return the next payload for `lines` and remember it.
    pub fn next(&mut self, lines: &[String]) -> AXPayload {
        let payload = match &self.previous {
            Some(old) => diff_payload(old, lines),
            None => full_tree_payload(lines),
        };
        self.previous = Some(lines.to_vec());
        payload
    }
}

/// Hold one accessibility window snapshot for the watcher.
#[derive(Debug, Clone, PartialEq)]
pub struct AXWindowSnapshot {
    /// The owning process id.
    pub pid: i32,
    /// The application label, when known.
    pub app: Option<EventApp>,
    /// The window label, when known.
    pub window: Option<EventWindow>,
    /// The tree lines for the window.
    pub lines: Vec<String>,
}

/// Hold the timing configuration for [`AXWindowWatcher`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AXWindowWatcherConfig {
    /// The trailing debounce interval in milliseconds.
    pub debounce_ms: i64,
    /// The maximum wait from the first pending change in milliseconds.
    pub max_wait_ms: Option<i64>,
    /// The minimum interval between content-only frame emissions in milliseconds.
    pub min_content_frame_interval_ms: i64,
}

struct PendingFrame {
    snapshot: AXWindowSnapshot,
    timestamp_ms: i64,
    since_ms: i64,
    due_ms: i64,
}

struct DeferredFrame {
    snapshot: AXWindowSnapshot,
    timestamp_ms: i64,
    due_ms: i64,
}

/// Debounce window changes and emit bounded window events to the sink.
pub struct AXWindowWatcher {
    config: AXWindowWatcherConfig,
    clock: Arc<dyn Clock>,
    sink: EventSink,
    is_suppressed: Box<SuppressionFn>,
    differ: AXTreeDiffer,
    active: bool,
    previous: Option<(AXWindowSnapshot, i64)>,
    pending: Option<PendingFrame>,
    deferred: Option<DeferredFrame>,
}

impl fmt::Debug for AXWindowWatcher {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AXWindowWatcher")
            .field("config", &self.config)
            .field("active", &self.active)
            .field("previous", &self.previous)
            .finish_non_exhaustive()
    }
}

impl AXWindowWatcher {
    /// Create a watcher over the injected clock, sink and suppression precheck.
    #[must_use]
    pub fn new(
        config: AXWindowWatcherConfig,
        clock: Arc<dyn Clock>,
        sink: EventSink,
        is_suppressed: Box<SuppressionFn>,
    ) -> Self {
        Self {
            config,
            clock,
            sink,
            is_suppressed,
            differ: AXTreeDiffer::new(),
            active: false,
            previous: None,
            pending: None,
            deferred: None,
        }
    }

    /// Return whether the watcher is active.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Start accepting window change notifications.
    pub fn start(&mut self) {
        self.active = true;
    }

    /// Stop the watcher and drop any pending or deferred frame.
    pub fn stop(&mut self) {
        self.active = false;
        self.pending = None;
        self.deferred = None;
    }

    /// Forget the previous tree, so the next emitted payload is full.
    pub fn reset_baseline(&mut self) {
        self.previous = None;
        self.differ.reset();
    }

    /// Return true when `new` changes only content of `old`.
    ///
    /// A content-only change keeps the line count and the first line.
    #[must_use]
    pub fn is_content_only_change(old: &[String], new: &[String]) -> bool {
        old.len() == new.len() && old.first() == new.first() && old != new
    }

    fn now_ms(&self) -> i64 {
        i64::try_from(self.clock.now().as_millis()).unwrap_or(i64::MAX)
    }

    /// Record one window change notification and schedule its emission.
    pub fn notify_changed(&mut self, snapshot: AXWindowSnapshot, timestamp_ms: i64) {
        if !self.active {
            return;
        }
        if (self.is_suppressed)(
            snapshot.pid,
            snapshot.app.as_ref(),
            snapshot.window.as_ref(),
        ) {
            return;
        }
        let now = self.now_ms();
        let content_only_due = self.previous.as_ref().and_then(|(previous, last_frame)| {
            if Self::is_content_only_change(&previous.lines, &snapshot.lines) {
                let due = last_frame.saturating_add(self.config.min_content_frame_interval_ms);
                (now < due).then_some(due)
            } else {
                None
            }
        });
        if let Some(due) = content_only_due {
            self.pending = None;
            self.deferred = Some(DeferredFrame {
                snapshot,
                timestamp_ms,
                due_ms: due,
            });
            return;
        }
        let since_ms = self
            .pending
            .as_ref()
            .map_or(now, |pending| pending.since_ms);
        let mut due_ms = now.saturating_add(self.config.debounce_ms);
        if let Some(max_wait) = self.config.max_wait_ms {
            due_ms = due_ms.min(since_ms.saturating_add(max_wait));
        }
        self.deferred = None;
        if due_ms <= now {
            self.pending = None;
            self.emit_now(snapshot, timestamp_ms, now);
        } else {
            self.pending = Some(PendingFrame {
                snapshot,
                timestamp_ms,
                since_ms,
                due_ms,
            });
        }
    }

    /// Emit the pending frame or the deferred frame when the clock is due.
    pub fn flush_due(&mut self) {
        if !self.active {
            return;
        }
        let now = self.now_ms();
        if let Some(pending) = self.pending.take() {
            if now >= pending.due_ms {
                self.emit_now(pending.snapshot, pending.timestamp_ms, now);
            } else {
                self.pending = Some(pending);
            }
        }
        if let Some(deferred) = self.deferred.take() {
            if now >= deferred.due_ms {
                self.emit_now(deferred.snapshot, deferred.timestamp_ms, now);
            } else {
                self.deferred = Some(deferred);
            }
        }
    }

    fn emit_now(&mut self, snapshot: AXWindowSnapshot, timestamp_ms: i64, now_ms: i64) {
        let ax = self.differ.next(&snapshot.lines);
        let mut event = RecordedEvent::new(
            EventKind::WindowChanged,
            EventSource::Accessibility,
            timestamp_ms,
        );
        event.target = Some(TargetIdentity {
            pid: Some(snapshot.pid),
            ..TargetIdentity::default()
        });
        event.app = snapshot.app.clone();
        event.window = snapshot.window.clone();
        event.ax = Some(ax);
        self.previous = Some((snapshot, now_ms));
        let _ = self.sink.send(event);
    }
}

/// Hold one raw selection snapshot returned by the selection reader seam.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SelectionSnapshot {
    /// The resolved target, when present.
    pub target: Option<TargetIdentity>,
    /// The selected text range, when present.
    pub range: Option<TextRange>,
    /// The selected item labels.
    pub items: Vec<String>,
    /// The selected text, when present.
    pub selected_text: Option<String>,
}

fn bound_item_label(label: String) -> String {
    if label.chars().count() <= MAX_ITEM_LABEL_LENGTH {
        label
    } else {
        label.chars().take(MAX_ITEM_LABEL_LENGTH).collect()
    }
}

fn bound_items(items: Vec<String>) -> Vec<String> {
    items
        .into_iter()
        .take(MAX_SELECTED_ITEMS)
        .map(bound_item_label)
        .collect()
}

fn bound_selected_text(text: String) -> String {
    if text.len() <= MAX_ATTR_BYTES {
        return text;
    }
    let mut boundary = MAX_ATTR_BYTES;
    while !text.is_char_boundary(boundary) {
        boundary = boundary.saturating_sub(1);
    }
    text.get(..boundary).unwrap_or_default().to_owned()
}

/// Read bounded selected-text and item-list payloads into recorded events.
#[derive(Clone)]
pub struct AXSelectionReader {
    read: Arc<SelectionReadFn>,
}

impl fmt::Debug for AXSelectionReader {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AXSelectionReader")
            .finish_non_exhaustive()
    }
}

impl AXSelectionReader {
    /// Create a reader over the injected selection snapshot callback.
    #[must_use]
    pub fn new(read: Arc<SelectionReadFn>) -> Self {
        Self { read }
    }

    /// Return the maximum selected item count.
    #[must_use]
    pub const fn max_selected_items() -> usize {
        MAX_SELECTED_ITEMS
    }

    /// Return the maximum selected item label length.
    #[must_use]
    pub const fn max_item_label_length() -> usize {
        MAX_ITEM_LABEL_LENGTH
    }

    /// Build one bounded selection event for `pid`.
    ///
    /// Return `None` when the snapshot carries no selection data.
    #[must_use]
    pub fn event(&self, pid: i32, timestamp_ms: i64) -> Option<RecordedEvent> {
        let SelectionSnapshot {
            target,
            range,
            items,
            selected_text,
        } = (self.read)(pid);
        let has_selection = selected_text.is_some() || range.is_some() || !items.is_empty();
        if !has_selection {
            return None;
        }
        let mut event = RecordedEvent::new(
            EventKind::SelectionChanged,
            EventSource::Accessibility,
            timestamp_ms,
        );
        event.target = target;
        event.value = selected_text.map(bound_selected_text);
        event.selected_range = range;
        event.selected_items = if items.is_empty() {
            None
        } else {
            Some(bound_items(items))
        };
        Some(event)
    }

    /// Build one bounded selected-items event for `pid`.
    ///
    /// Return `None` when the snapshot carries no item labels.
    #[must_use]
    pub fn items_event(&self, pid: i32, timestamp_ms: i64) -> Option<RecordedEvent> {
        let SelectionSnapshot { target, items, .. } = (self.read)(pid);
        if items.is_empty() {
            return None;
        }
        let mut event = RecordedEvent::new(
            EventKind::SelectionChanged,
            EventSource::Accessibility,
            timestamp_ms,
        );
        event.target = target;
        event.selected_items = Some(bound_items(items));
        Some(event)
    }
}

fn bound_string(value: Option<String>) -> Option<String> {
    value.map(|text| {
        if text.chars().count() <= MAX_TARGET_FIELD_LENGTH {
            text
        } else {
            text.chars().take(MAX_TARGET_FIELD_LENGTH).collect()
        }
    })
}

fn bound_path(path: Option<Vec<i64>>) -> Option<Vec<i64>> {
    path.map(|entries| entries.into_iter().take(MAX_AX_PATH_LENGTH).collect())
}

fn bound_target(
    mut target: TargetIdentity,
    pid_hint: Option<i32>,
    window_hint: Option<u32>,
) -> TargetIdentity {
    if target.pid.is_none() {
        target.pid = pid_hint;
    }
    if target.window_id.is_none() {
        target.window_id = window_hint;
    }
    target.ax_path = bound_path(target.ax_path);
    target.identifier = bound_string(target.identifier);
    target.role = bound_string(target.role);
    target.subrole = bound_string(target.subrole);
    target.title = bound_string(target.title);
    target.placeholder = bound_string(target.placeholder);
    target.web_area_url = bound_string(target.web_area_url);
    target
}

/// Resolve bounded target identities for the recorder.
#[derive(Clone)]
pub struct AXTargetResolver {
    read_focused: Arc<ReadFocusedFn>,
    read_at_point: Arc<ReadAtPointFn>,
    read_window_frame: Arc<ReadWindowFrameFn>,
    recorder_pid: i32,
}

impl fmt::Debug for AXTargetResolver {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AXTargetResolver")
            .field("recorder_pid", &self.recorder_pid)
            .finish_non_exhaustive()
    }
}

impl AXTargetResolver {
    /// Create a resolver over the injected focus, hit-test and frame callbacks.
    #[must_use]
    pub fn new(
        read_focused: Arc<ReadFocusedFn>,
        read_at_point: Arc<ReadAtPointFn>,
        read_window_frame: Arc<ReadWindowFrameFn>,
        recorder_pid: i32,
    ) -> Self {
        Self {
            read_focused,
            read_at_point,
            read_window_frame,
            recorder_pid,
        }
    }

    /// Resolve the focused target for `pid`, when it is not the recorder.
    #[must_use]
    pub fn focused(&self, pid: i32, window_hint: Option<u32>) -> Option<TargetIdentity> {
        if pid == self.recorder_pid {
            return None;
        }
        let target = (self.read_focused)(pid, window_hint)?;
        Some(bound_target(target, Some(pid), window_hint))
    }

    /// Resolve the target at one screen point, when it is not the recorder.
    #[must_use]
    pub fn resolve_at(
        &self,
        x: f64,
        y: f64,
        pid_hint: Option<i32>,
        window_hint: Option<u32>,
    ) -> Option<TargetIdentity> {
        if pid_hint == Some(self.recorder_pid) {
            return None;
        }
        let target = (self.read_at_point)(x, y, pid_hint, window_hint)?;
        Some(bound_target(target, pid_hint, window_hint))
    }

    /// Return the window frame for `window_id`, when known.
    #[must_use]
    pub fn window_frame(&self, window_id: Option<u32>) -> Option<WindowBounds> {
        (self.read_window_frame)(window_id)
    }
}

/// Capture one accessibility tree and stop at the shared traversal bounds.
pub struct AXTreeCapture<'a> {
    bounds: CaptureBounds,
    clock: &'a dyn Clock,
    deadline: Duration,
    nodes: usize,
    bytes: usize,
    lines: Vec<String>,
    reasons: TruncationReasons,
    stopped: bool,
}

impl fmt::Debug for AXTreeCapture<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AXTreeCapture")
            .field("bounds", &self.bounds)
            .field("nodes", &self.nodes)
            .field("bytes", &self.bytes)
            .field("stopped", &self.stopped)
            .finish_non_exhaustive()
    }
}

impl<'a> AXTreeCapture<'a> {
    /// Create a capture with a monotonic deadline from the injected clock.
    #[must_use]
    pub fn new(clock: &'a dyn Clock, bounds: CaptureBounds) -> Self {
        let deadline = clock.now().saturating_add(bounds.deadline);
        Self {
            bounds,
            clock,
            deadline,
            nodes: 0,
            bytes: 0,
            lines: Vec::new(),
            reasons: TruncationReasons::new(),
            stopped: false,
        }
    }

    /// Visit one node at `depth` and accept its line when within the bounds.
    pub fn visit(&mut self, depth: usize, line: &str) -> bool {
        if self.stopped {
            return false;
        }
        if self.clock.now() >= self.deadline {
            self.reasons.insert(TruncationReason::TimeCap);
            self.stopped = true;
            return false;
        }
        if !self.bounds.node_allowed(self.nodes) {
            self.reasons.insert(TruncationReason::NodeCap);
            self.stopped = true;
            return false;
        }
        if !self.bounds.depth_allowed(depth) {
            self.reasons.insert(TruncationReason::DepthCap);
            return false;
        }
        if !self
            .bounds
            .bytes_allowed(self.bytes.saturating_add(line.len()))
        {
            self.reasons.insert(TruncationReason::ByteCap);
            self.stopped = true;
            return false;
        }
        self.bytes = self.bytes.saturating_add(line.len());
        self.nodes += 1;
        self.lines.push(line.to_owned());
        true
    }

    /// Return the accepted tree lines.
    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    /// Return the truncation reasons in insertion order.
    #[must_use]
    pub fn reasons(&self) -> &TruncationReasons {
        &self.reasons
    }

    /// Return the number of accepted nodes.
    #[must_use]
    pub const fn node_count(&self) -> usize {
        self.nodes
    }

    /// Return whether capture stopped and rejects every further node.
    #[must_use]
    pub const fn is_stopped(&self) -> bool {
        self.stopped
    }

    /// Return the first truncation reason, when capture truncated.
    #[must_use]
    pub fn truncation_reason(&self) -> Option<TruncationReason> {
        self.reasons.as_slice().first().copied()
    }
}

/// Hold the result of one bounded accessibility tree capture.
#[derive(Debug, Clone, PartialEq)]
pub struct CapturedTree {
    /// The accepted tree lines.
    pub lines: Vec<String>,
    /// The truncation reasons in insertion order.
    pub reasons: TruncationReasons,
}

impl CapturedTree {
    /// Return the first truncation reason, when capture truncated.
    #[must_use]
    pub fn truncation_reason(&self) -> Option<TruncationReason> {
        self.reasons.as_slice().first().copied()
    }
}

/// Name one accessibility notification the observer registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AXNotification {
    /// A window was created.
    WindowCreated,
    /// The focused window changed.
    FocusedWindowChanged,
    /// The main window changed.
    MainWindowChanged,
    /// A window title changed.
    TitleChanged,
    /// The selected text changed.
    SelectedTextChanged,
    /// The selected children changed.
    SelectedChildrenChanged,
    /// An element value changed.
    ValueChanged,
    /// The focused UI element changed.
    FocusedUiElementChanged,
}

impl AXNotification {
    /// Every registered notification in registration order.
    pub const ALL: [Self; 8] = [
        Self::WindowCreated,
        Self::FocusedWindowChanged,
        Self::MainWindowChanged,
        Self::TitleChanged,
        Self::SelectedTextChanged,
        Self::SelectedChildrenChanged,
        Self::ValueChanged,
        Self::FocusedUiElementChanged,
    ];

    /// Return the exact accessibility notification name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WindowCreated => "AXWindowCreated",
            Self::FocusedWindowChanged => "AXFocusedWindowChanged",
            Self::MainWindowChanged => "AXMainWindowChanged",
            Self::TitleChanged => "AXTitleChanged",
            Self::SelectedTextChanged => "AXSelectedTextChanged",
            Self::SelectedChildrenChanged => "AXSelectedChildrenChanged",
            Self::ValueChanged => "AXValueChanged",
            Self::FocusedUiElementChanged => "AXFocusedUIElementChanged",
        }
    }

    /// Map an accessibility notification name back to its variant.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|notification| notification.as_str() == name)
    }
}

/// Hold one accessibility notification with its process id and timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AXNotificationEvent {
    /// The observed process id.
    pub pid: i32,
    /// The notification kind.
    pub notification: AXNotification,
    /// The event time in milliseconds.
    pub timestamp_ms: i64,
}

/// Observe one application's accessibility notifications and push selection events.
#[derive(Clone)]
pub struct AXCaptureObserver {
    sink: Option<EventSink>,
    recorder_pid: i32,
    selection_reader: AXSelectionReader,
    active: Arc<AtomicBool>,
    observed_pid: Option<i32>,
}

impl fmt::Debug for AXCaptureObserver {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AXCaptureObserver")
            .field("recorder_pid", &self.recorder_pid)
            .field("observed_pid", &self.observed_pid)
            .finish_non_exhaustive()
    }
}

impl AXCaptureObserver {
    /// Create an observer over the sink, recorder pid and selection reader.
    #[must_use]
    pub fn new(sink: EventSink, recorder_pid: i32, selection_reader: AXSelectionReader) -> Self {
        Self {
            sink: Some(sink),
            recorder_pid,
            selection_reader,
            active: Arc::new(AtomicBool::new(false)),
            observed_pid: None,
        }
    }

    /// Return the recorder process id whose notifications are dropped.
    #[must_use]
    pub const fn recorder_pid(&self) -> i32 {
        self.recorder_pid
    }

    /// Return whether the observer is active.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }

    /// Return the currently observed process id.
    #[must_use]
    pub const fn observed_pid(&self) -> Option<i32> {
        self.observed_pid
    }

    /// Set the currently observed process id.
    pub fn set_observed_pid(&mut self, pid: Option<i32>) {
        self.observed_pid = pid;
    }

    /// Handle one accessibility notification, apply `enrich`, and push any
    /// selection event.
    ///
    /// Return true when the notification produced a recorded event that the
    /// sink accepted. The enrichment closure runs only for a recorded event.
    pub fn handle_notification_with(
        &self,
        event: AXNotificationEvent,
        enrich: impl FnOnce(&mut RecordedEvent),
    ) -> bool {
        if !self.is_active() {
            return false;
        }
        if event.pid == self.recorder_pid {
            return false;
        }
        let is_selection = matches!(
            event.notification,
            AXNotification::SelectedTextChanged | AXNotification::SelectedChildrenChanged
        );
        if !is_selection {
            return false;
        }
        let Some(mut recorded) = self.selection_reader.event(event.pid, event.timestamp_ms) else {
            return false;
        };
        enrich(&mut recorded);
        self.sink
            .as_ref()
            .is_some_and(|sink| sink.send(recorded).is_ok())
    }

    /// Handle one accessibility notification and push any selection event.
    ///
    /// Return true when the notification produced a recorded event that the
    /// sink accepted.
    pub fn handle_notification(&self, event: AXNotificationEvent) -> bool {
        self.handle_notification_with(event, |_| {})
    }
}

impl RecordingSource for AXCaptureObserver {
    fn start(&mut self) -> Result<(), SourceError> {
        self.active.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn stop(&mut self) {
        self.active.store(false, Ordering::SeqCst);
        self.sink = None;
    }

    fn arm(&mut self, sink: EventSink) {
        self.sink = Some(sink);
    }
}

#[cfg(test)]
mod tests;

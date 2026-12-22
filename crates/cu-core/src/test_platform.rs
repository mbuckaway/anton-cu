// SPDX-License-Identifier: LicenseRef-Proprietary

//! A deterministic platform fake for tests.
//!
//! The fake is compiled under `cfg(test)` and behind the `test-platform`
//! feature. It returns fixed answers and touches no hardware.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use crate::clock::Clock;
use crate::error::ToolFailure;
use crate::input::context_menu::{ContextMenuOwner, ContextMenuRecovery};
use crate::input::drag::{DragHost, DragRequest, Point as DragPoint, WindowElement};
use crate::input::drag_paths::{AnchorCheck, CursorPoint, CursorSample, DragPathsHost};
use crate::input::paste::{
    Activation, ElementHandle as PasteElementHandle, PasteHost, PasteTarget, PendingPasteOperation,
    PreparedPaste, TextRange as PasteTextRange, WindowInfo as PasteWindowInfo,
};
use crate::input::press_key::{
    KeyDispatch, OpenPanelBaseline, PressKeyHost, SelectAllOutcome, TextTarget,
};
use crate::input::scroll::{
    ERROR_NEEDS_TARGET, ElementHandle, FocusLease, ParkHandle, Point, ScrollHost, WindowInfo,
    decode_worker_body, has_scroll_target, worker_error,
};
use crate::input::secondary_action::{
    CachedTarget, ElementHandle as SecondaryElementHandle, SecondaryActionHost, TargetLookup,
};
use crate::input::select_text::{
    CachedNodeLookup, ElementHandle as SelectElementHandle, SelectTextHost, SelectTextSelection,
};
use crate::input::set_value::{
    ElementHandle as SetValueElementHandle, FocusClickRequest, SetValueHost,
};
use crate::input::type_text::{
    AxRedelivery, AxRedeliveryRequest, FieldSnapshot, SubmitOutcome, TextRange, TypeTextHost,
    TypeTextTarget, UsedBackend, WriteInput, WriteOutcome,
};
use crate::observation::snapshot::{AxNode, AxSnapshot};
use crate::paths::Paths;
use crate::platform::{
    AppClassification, AppEntry, AppId, AppLabel, AxError, Capture, CaptureRequest, EventBoundary,
    Input, InputEvent, NodeAttrs, NodeRef, Observation, ObservationProvider, PeerIdentity,
    PermissionStatus, Permissions, PlatformError, PlatformWindow, ProcessAndWindows,
    SecurityAndInstallation, Snapshot, SupplementalWindow, WindowBounds,
};
use crate::record::event::RecordedEvent;
use crate::record::source::EventSink;
use crate::record::tap::{EventTapRecorder, SyntheticEvent, TapEventType};
use crate::screenshot::{CaptureError, CaptureResult, ScreenshotRequest};
use crate::tools::type_text::Args as TypeTextArgs;

/// Hold deterministic answers for every platform trait.
#[derive(Debug, Default, Clone, Copy)]
pub struct TestPlatform;

impl TestPlatform {
    /// Create the fake.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl Observation for TestPlatform {
    fn snapshot(&self, _app: &AppId) -> Result<Snapshot, PlatformError> {
        Ok(Snapshot { node_count: 1 })
    }
}

impl Capture for TestPlatform {
    fn capture(&self, request: &ScreenshotRequest) -> Result<CaptureResult, CaptureError> {
        Ok(CaptureResult {
            image_data: vec![0xFF, 0xD8],
            pixel_width: 1,
            pixel_height: 1,
            sampled_rect_in_window: request.crop_to_rect,
            is_blank: false,
            frame_readiness_failure: None,
        })
    }
}

impl Input for TestPlatform {
    fn post_event(&self, _app: &AppId, _event: &InputEvent) -> Result<(), PlatformError> {
        Ok(())
    }
}

impl EventBoundary for TestPlatform {
    fn post_to_pid(&self, _pid: i32, _event: &InputEvent) -> Result<(), PlatformError> {
        Ok(())
    }

    fn post_global(&self, _event: &InputEvent) -> Result<(), PlatformError> {
        Err(PlatformError::Denied)
    }
}

impl Permissions for TestPlatform {
    fn status(&self) -> PermissionStatus {
        PermissionStatus {
            accessibility: true,
            screen_recording: true,
        }
    }
}

impl ProcessAndWindows for TestPlatform {
    fn running_apps(&self) -> Result<Vec<AppId>, PlatformError> {
        Ok(vec![AppId::new("com.example.app")])
    }

    fn list_apps(&self, _running_only: bool) -> Result<Vec<AppEntry>, PlatformError> {
        Ok(vec![AppEntry::new("Example", "com.example.app", 42)])
    }

    fn windows(&self) -> Result<Vec<PlatformWindow>, PlatformError> {
        Ok(vec![PlatformWindow {
            window_id: 7,
            pid: 42,
            layer: 0,
            bounds: WindowBounds {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 50.0,
            },
            title: "Example".to_owned(),
        }])
    }

    fn supplemental_windows(
        &self,
        _pid: i32,
        _timeout_seconds: f32,
    ) -> Result<Vec<SupplementalWindow>, PlatformError> {
        Ok(Vec::new())
    }

    fn app_label(&self, pid: i32) -> Option<AppLabel> {
        (pid == 42).then(|| AppLabel {
            bundle_id: Some("com.example.app".to_owned()),
            name: Some("Example".to_owned()),
        })
    }

    fn launch_app(&self, _app: &str, _timeout: Duration) -> Result<Option<i32>, PlatformError> {
        Ok(Some(42))
    }

    fn frontmost_pid(&self) -> Option<i32> {
        Some(42)
    }

    fn activate_application(
        &self,
        _pid: i32,
        _window_id: Option<u32>,
    ) -> Result<(), PlatformError> {
        Ok(())
    }
}

impl ObservationProvider for TestPlatform {
    fn read_node_attrs(&self, _node: &NodeRef) -> Result<NodeAttrs, AxError> {
        Ok(NodeAttrs::default())
    }

    fn set_messaging_timeout(&self, _seconds: f32) {}

    fn classify_app(&self, _pid: i32) -> AppClassification {
        AppClassification::default()
    }

    fn prime_chromium_ax(&self, _pid: i32) {}

    fn acquire_monitor(&self, _pid: i32) -> Result<(), PlatformError> {
        Ok(())
    }

    fn capture_snapshot(&self, request: &CaptureRequest) -> Result<AxSnapshot, PlatformError> {
        Ok(AxSnapshot {
            pid: request.pid,
            app: "com.example.app".to_owned(),
            node_count: 1,
            nodes: vec![AxNode {
                index: 1,
                depth: 0,
                description: "Example window".to_owned(),
            }],
            ..AxSnapshot::default()
        })
    }

    fn readback_capture(&self, _pid: i32, _window_id: Option<u32>) -> Result<(), PlatformError> {
        Ok(())
    }
}

impl SecurityAndInstallation for TestPlatform {
    fn verify_peer(&self, _token: &[u8; 32]) -> Result<PeerIdentity, PlatformError> {
        Ok(PeerIdentity { pid: 42 })
    }
}

impl Clock for TestPlatform {
    fn now(&self) -> Duration {
        Duration::from_millis(500)
    }
}

/// A deterministic recording channel fake for tests.
#[derive(Debug)]
pub struct RecordingFake {
    sink: EventSink,
    receiver: Receiver<RecordedEvent>,
    recorder_pid: i32,
}

impl RecordingFake {
    /// Create a connected recording fake for `recorder_pid`.
    #[must_use]
    pub fn new(recorder_pid: i32) -> Self {
        let (sink, receiver) = EventSink::channel();
        Self {
            sink,
            receiver,
            recorder_pid,
        }
    }

    /// Return the sink that platform fakes push into.
    #[must_use]
    pub fn sink(&self) -> &EventSink {
        &self.sink
    }

    /// Return the recorder process id embedded in the fake.
    #[must_use]
    pub const fn recorder_pid(&self) -> i32 {
        self.recorder_pid
    }

    /// Push one synthetic tap event through the core recorder.
    pub fn push_tap_event(&self, event_type: TapEventType, event: &SyntheticEvent) -> bool {
        EventTapRecorder::with_recorder_pid(self.sink.clone(), self.recorder_pid)
            .handle_event(event_type, event)
    }

    /// Drain every queued recorded event in order.
    #[must_use]
    pub fn drain(&self) -> Vec<RecordedEvent> {
        self.receiver.try_iter().collect()
    }
}

impl TypeTextHost for TestPlatform {
    fn frontmost_pid(&self) -> Option<i32> {
        Some(42)
    }

    fn read_field(&self, _pid: i32, _target: &TypeTextTarget) -> FieldSnapshot {
        FieldSnapshot {
            value: Some("hello".to_owned()),
            selection: Some(TextRange {
                location: 0,
                length: 0,
            }),
            role: Some("AXTextArea".to_owned()),
            placeholder: None,
        }
    }

    fn write_text(&self, _pid: i32, _input: &WriteInput) -> Result<WriteOutcome, PlatformError> {
        Ok(WriteOutcome {
            used_backend: UsedBackend::AxInsert,
        })
    }

    fn ax_redeliver(&self, _pid: i32, _input: &AxRedeliveryRequest) -> AxRedelivery {
        AxRedelivery::Written
    }

    fn renderer_editing_family(&self, _pid: i32) -> bool {
        false
    }

    fn submit(&self, _pid: i32) -> SubmitOutcome {
        SubmitOutcome::Delivered
    }

    fn sleep(&self, _duration: Duration) {}
}

impl PressKeyHost for TestPlatform {
    fn capture_open_panel_baseline(&self, _pid: i32) -> OpenPanelBaseline {
        OpenPanelBaseline::default()
    }

    fn menu_command(&self, _pid: i32, _shortcut: &str) -> Option<crate::result::OkResult> {
        None
    }

    fn focused_text_target(&self, _pid: i32) -> Option<TextTarget> {
        None
    }

    fn verified_select_all(&self, _pid: i32, _target: &TextTarget) -> SelectAllOutcome {
        SelectAllOutcome::NotVerified
    }

    fn deliver_key(&self, _pid: i32, _dispatch: &KeyDispatch) -> Result<(), PlatformError> {
        Ok(())
    }

    fn raise_app(&self, _pid: i32) -> Result<(), PlatformError> {
        Ok(())
    }
}

impl ScrollHost for TestPlatform {
    fn resolve_window(&self, pid: i32) -> Option<WindowInfo> {
        Some(WindowInfo { window_id: 7, pid })
    }

    fn window_visible_fraction(&self, _window_id: u32) -> Option<f64> {
        Some(1.0)
    }

    fn park_window(&self, _pid: i32, _window_id: u32, _window: &WindowInfo) -> Option<ParkHandle> {
        None
    }

    fn debug_log(&self, _message: &str) {}

    fn cached_element(&self, _pid: i32, _index: i64) -> Option<ElementHandle> {
        None
    }

    fn resolve_screenshot_coordinate(
        &self,
        _pid: i32,
        _x: f64,
        _y: f64,
        _window_id: Option<u32>,
    ) -> Option<Point> {
        Some(Point { x: 1.0, y: 2.0 })
    }

    fn text_element_at_point(&self, _pid: i32, _point: Point) -> Option<ElementHandle> {
        None
    }

    fn focus_element(&self, _element: ElementHandle) {}

    fn acquire_window_focus_without_raise(&self, _pid: i32, _window_id: u32) -> Option<FocusLease> {
        None
    }

    fn sleep(&self, _duration: Duration) {}

    fn release_focus_lease(&self, _lease: FocusLease) {}

    fn unpark_window(&self, _park: ParkHandle, _input_pid: i32) {}

    fn scroll_worker(
        &self,
        _pid: i32,
        body: &str,
    ) -> Result<crate::result::OkResult, PlatformError> {
        let Some(args) = decode_worker_body(body) else {
            return Err(PlatformError::Unavailable);
        };
        if !has_scroll_target(args.index, args.x, args.y) {
            return Ok(worker_error(ERROR_NEEDS_TARGET));
        }
        Ok(crate::input::verify::unverifiable())
    }
}

impl SetValueHost for TestPlatform {
    fn cached_element(&self, _pid: i32, _index: i64) -> Option<SetValueElementHandle> {
        None
    }

    fn resolve_element(&self, _pid: i32, _index: i64) -> Option<SetValueElementHandle> {
        Some(SetValueElementHandle(1))
    }

    fn is_independent_native_sheet_text_field(
        &self,
        _element: SetValueElementHandle,
    ) -> Option<bool> {
        Some(false)
    }

    fn element_role(&self, _pid: i32, _element: SetValueElementHandle) -> Option<String> {
        Some("AXTextField".to_owned())
    }

    fn classify_app(&self, _pid: i32) -> AppClassification {
        AppClassification::default()
    }

    fn pending_editor_write_guard(
        &self,
        _pid: i32,
        _window_id: Option<u32>,
        _operation: u8,
    ) -> Option<crate::result::OkResult> {
        None
    }

    fn record_action(&self, _pid: i32, _index: i64, _kind: u8) {}

    fn ax_set_value(
        &self,
        _pid: i32,
        _element: SetValueElementHandle,
        _value: &str,
    ) -> Result<(), PlatformError> {
        Ok(())
    }

    fn ax_string_value(&self, _pid: i32, _element: SetValueElementHandle) -> Option<String> {
        Some("hello".to_owned())
    }

    fn focus_click_for_set_value(&self, _request: &FocusClickRequest) {}

    fn resolve_window_visible_fraction(&self, _pid: i32) -> Option<f64> {
        Some(1.0)
    }

    fn renderer_editing_family(&self, _pid: i32) -> bool {
        false
    }

    fn encode_type_text_args(&self, args: &TypeTextArgs) -> Option<String> {
        serde_json::to_string(args).ok()
    }

    fn dispatch_type_text(&self, _pid: i32, payload: &str) -> crate::result::OkResult {
        let Ok(args) = serde_json::from_str::<TypeTextArgs>(payload) else {
            return crate::error::ToolFailure::BadArgs.into_result();
        };
        let mut result = crate::input::verify::unverifiable();
        result.verified = Some(true);
        result.message = Some(args.text);
        result
    }

    fn electron_clear(
        &self,
        _pid: i32,
        _element: SetValueElementHandle,
    ) -> Result<(), PlatformError> {
        Ok(())
    }

    fn electron_type(
        &self,
        _pid: i32,
        _element: SetValueElementHandle,
        _value: &str,
    ) -> Result<(), PlatformError> {
        Ok(())
    }

    fn sleep(&self, _duration: Duration) {}

    fn axwrite_first_env(&self, _key: &str) -> Option<String> {
        None
    }
}

impl SelectTextHost for TestPlatform {
    fn cached_node(&self, _pid: i32, _index: i64) -> CachedNodeLookup {
        CachedNodeLookup::Present
    }

    fn cached_element(&self, _pid: i32, _index: i64) -> Option<SelectElementHandle> {
        Some(SelectElementHandle(1))
    }

    fn resolve_element(&self, _pid: i32, _index: i64) -> Result<SelectElementHandle, String> {
        Ok(SelectElementHandle(1))
    }

    fn record_action(&self, _pid: i32, _index: i64, _kind: u8) {}

    fn ax_select_text(
        &self,
        _pid: i32,
        _element: SelectElementHandle,
        _selection: &SelectTextSelection,
    ) -> Result<String, PlatformError> {
        Ok("selected".to_owned())
    }

    fn ax_set_selected_text_range(
        &self,
        _pid: i32,
        _element: SelectElementHandle,
        _start: i64,
        _length: i64,
    ) -> Result<(), PlatformError> {
        Ok(())
    }
}

impl SecondaryActionHost for TestPlatform {
    fn lookup_target(&self, _pid: i32, _index: i64) -> TargetLookup {
        TargetLookup::Target(CachedTarget {
            element: SecondaryElementHandle(1),
            actions: vec!["AXShowMenu".to_owned()],
            menu_bar_target: true,
            context_menu_root: false,
        })
    }

    fn record_action(&self, _pid: i32, _index: i64, _kind: u8) {}

    fn release_context_menu(&self, _pid: i32) {}

    fn native_sheet_blocked(
        &self,
        _pid: i32,
        _index: i64,
        _element: SecondaryElementHandle,
    ) -> Option<bool> {
        Some(false)
    }

    fn host_window_id(&self, _pid: i32, _element: SecondaryElementHandle) -> Option<u32> {
        Some(7)
    }

    fn burst_invalidate(&self, _pid: i32) {}

    fn perform_action(
        &self,
        _pid: i32,
        _element: SecondaryElementHandle,
        _action: &str,
    ) -> Result<(), PlatformError> {
        Ok(())
    }

    fn perform_semantic_menu_action(
        &self,
        _pid: i32,
        _index: i64,
        action: &str,
        _window_id: Option<u32>,
    ) -> crate::result::OkResult {
        let mut result = crate::input::verify::unverifiable();
        result.message = Some(format!("semantic {action}"));
        result
    }

    fn observe_open_menu(&self, _pid: i32) -> Option<bool> {
        Some(true)
    }

    fn sleep(&self, _duration: Duration) {}
}

impl PasteHost for TestPlatform {
    fn explicit_action_window(&self, _pid: i32, _window_id: u32) -> Option<PasteWindowInfo> {
        None
    }

    fn explicit_keyboard_window(&self, _pid: i32) -> Option<PasteWindowInfo> {
        Some(PasteWindowInfo {
            window_id: 7,
            pid: 42,
        })
    }

    fn preferred_window_from_list(&self, _pid: i32) -> Option<PasteWindowInfo> {
        None
    }

    fn resolve_window(&self, _pid: i32) -> Option<PasteWindowInfo> {
        None
    }

    fn pending_editor_write_guard(
        &self,
        _target: &PasteTarget,
        _operation: &PendingPasteOperation,
    ) -> Option<crate::result::OkResult> {
        None
    }

    fn focused_text_element(&self, _pid: i32) -> Option<PasteElementHandle> {
        Some(PasteElementHandle(1))
    }

    fn focused_native_text_element(&self, _target: &PasteTarget) -> Option<PasteElementHandle> {
        None
    }

    fn preparation_is_bound(&self, _target: &PasteTarget) -> bool {
        true
    }

    fn preserve_inactive_text_focus(
        &self,
        _target: &PasteTarget,
    ) -> Option<crate::result::OkResult> {
        None
    }

    fn host_window_id(&self, _element: PasteElementHandle) -> Option<u32> {
        Some(7)
    }

    fn string_value(&self, _element: PasteElementHandle) -> Option<String> {
        Some("value".to_owned())
    }

    fn selected_text_range(&self, _element: PasteElementHandle) -> Option<PasteTextRange> {
        Some(PasteTextRange {
            location: 0,
            length: 0,
        })
    }

    fn element_equal(&self, _first: PasteElementHandle, _second: PasteElementHandle) -> bool {
        true
    }

    fn web_area_ancestor(&self, _element: PasteElementHandle, _max_depth: usize) -> bool {
        false
    }

    fn complete_renderer_preparation(&self, _target: &PasteTarget) {}

    fn begin_activation(&self, _activation: &Activation) -> bool {
        true
    }

    fn end_activation(&self, _activation: &Activation, _activated: bool) {}

    fn app_terminated(&self, _pid: i32) -> bool {
        false
    }

    fn frontmost_pid(&self) -> Option<i32> {
        Some(42)
    }

    fn run_prepared_paste(
        &self,
        _target: &PasteTarget,
        prepared: &PreparedPaste,
    ) -> crate::result::OkResult {
        let mut result = crate::input::verify::unverifiable();
        result.verified = Some(true);
        result.message = Some(format!("pasted {} {}", prepared.format, prepared.text));
        result
    }
}

impl DragHost for TestPlatform {
    fn window_frame(&self, _pid: i32, _window_id: Option<u32>) -> Option<WindowBounds> {
        Some(WindowBounds {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
        })
    }

    fn role_at_point(&self, _pid: i32, _point: DragPoint) -> Option<String> {
        Some("AXWindow".to_owned())
    }

    fn ax_window(&self, _pid: i32) -> Option<WindowElement> {
        Some(WindowElement(1))
    }

    fn ax_position(&self, _element: WindowElement) -> Option<DragPoint> {
        Some(DragPoint { x: 0.0, y: 0.0 })
    }

    fn set_ax_position(
        &self,
        _element: WindowElement,
        _point: DragPoint,
    ) -> Result<(), PlatformError> {
        Ok(())
    }

    fn sleep(&self, _duration: Duration) {}

    fn synthetic_drag(&self, _request: &DragRequest) -> Result<(), PlatformError> {
        Ok(())
    }
}

impl DragPathsHost for TestPlatform {
    fn env_value(&self, _key: &str) -> Option<String> {
        None
    }

    fn permissions_granted(&self) -> bool {
        true
    }

    fn anchor_check(
        &self,
        _pid: i32,
        _window_id: Option<u32>,
        _screenshot_id: Option<String>,
    ) -> AnchorCheck {
        AnchorCheck::Fresh {
            age: Duration::ZERO,
            window_present: true,
        }
    }

    fn clear_anchor(&self, _pid: i32, _window_id: Option<u32>) -> Result<(), PlatformError> {
        Ok(())
    }

    fn has_pending_editor_write(&self, _pid: i32, _window_id: Option<u32>) -> Option<bool> {
        Some(false)
    }

    fn window_frame(&self, _pid: i32, _window_id: Option<u32>) -> Option<WindowBounds> {
        Some(WindowBounds {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
        })
    }

    fn cursor_sample(&self) -> Option<CursorSample> {
        Some(CursorSample {
            point: CursorPoint { x: 200.0, y: 200.0 },
            buttons: 0,
        })
    }

    fn sleep(&self, _duration: Duration) {}

    fn begin_activation(&self, _pid: i32) -> bool {
        true
    }

    fn end_activation(&self, _pid: i32, _activated: bool) {}

    fn deliver_stroke(
        &self,
        _pid: i32,
        _path: &crate::tools::drag_paths::Path,
    ) -> Result<(), PlatformError> {
        Ok(())
    }
}

impl ContextMenuRecovery for TestPlatform {
    fn arm(&self, _pid: i32, _window_id: u32, _owner: ContextMenuOwner) -> Result<(), ToolFailure> {
        Ok(())
    }

    fn start(&self) -> Result<(), ToolFailure> {
        Ok(())
    }

    fn maintain(&self, _now: Duration) -> Result<(), ToolFailure> {
        Ok(())
    }

    fn stop(&self) -> Result<(), ToolFailure> {
        Ok(())
    }
}

impl Paths for TestPlatform {
    fn state_root(&self) -> PathBuf {
        PathBuf::from("/tmp/anton-cu-state")
    }

    fn runtime_socket(&self) -> PathBuf {
        PathBuf::from("/tmp/anton-cu-state/runtime.sock")
    }
}

#[cfg(test)]
mod tests;

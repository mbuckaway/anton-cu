// SPDX-License-Identifier: LicenseRef-Proprietary

//! Prove that the fake satisfies every platform trait object.

use std::path::PathBuf;
use std::time::Duration;

use super::TestPlatform;
use crate::clock::Clock;
use crate::observation::snapshot::AxSnapshot;
use crate::paths::Paths;
use crate::platform::{
    AppClassification, AppEntry, AppId, AppLabel, Capture, CaptureRequest, Input, InputEvent,
    NodeAttrs, NodeRef, Observation, ObservationProvider, PeerIdentity, PermissionStatus,
    Permissions, PlatformWindow, ProcessAndWindows, SecurityAndInstallation, Snapshot,
    WindowBounds,
};
use crate::screenshot::{CaptureResult, ScreenshotRequest};

#[test]
fn test_test_platform_satisfies_every_trait_object() {
    // Arrange
    let platform = TestPlatform::new();
    let app = AppId::new("com.example.app");
    let event = InputEvent::Key { code: 36 };
    let token = [0_u8; 32];
    let node = NodeRef::new(9);
    let observation: &dyn Observation = &platform;
    let capture: &dyn Capture = &platform;
    let input: &dyn Input = &platform;
    let permissions: &dyn Permissions = &platform;
    let process: &dyn ProcessAndWindows = &platform;
    let security: &dyn SecurityAndInstallation = &platform;
    let provider: &dyn ObservationProvider = &platform;
    let clock: &dyn Clock = &platform;
    let paths: &dyn Paths = &platform;

    // Act
    let request = ScreenshotRequest::default();
    let answers = (
        observation.snapshot(&app),
        capture.capture(&request),
        input.post_event(&app, &event),
        permissions.status(),
        process.running_apps(),
        process.list_apps(false),
        security.verify_peer(&token),
        provider.read_node_attrs(&node),
        clock.now(),
        paths.state_root(),
        paths.runtime_socket(),
    );

    // Assert
    assert_eq!(
        answers,
        (
            Ok(Snapshot { node_count: 1 }),
            Ok(CaptureResult {
                image_data: vec![0xFF, 0xD8],
                pixel_width: 1,
                pixel_height: 1,
                sampled_rect_in_window: None,
                is_blank: false,
                frame_readiness_failure: None,
            }),
            Ok(()),
            PermissionStatus {
                accessibility: true,
                screen_recording: true,
            },
            Ok(vec![AppId::new("com.example.app")]),
            Ok(vec![AppEntry::new("Example", "com.example.app", 42)]),
            Ok(PeerIdentity { pid: 42 }),
            Ok(NodeAttrs::default()),
            Duration::from_millis(500),
            PathBuf::from("/tmp/anton-cu-state"),
            PathBuf::from("/tmp/anton-cu-state/runtime.sock"),
        )
    );
}

#[test]
fn test_test_platform_set_messaging_timeout_is_a_no_op() {
    // Arrange
    let provider = TestPlatform::new();
    let node = NodeRef::new(1);
    let before = provider.read_node_attrs(&node);

    // Act
    provider.set_messaging_timeout(0.2);
    let after = provider.read_node_attrs(&node);

    // Assert
    assert_eq!(
        (before, after),
        (Ok(NodeAttrs::default()), Ok(NodeAttrs::default()))
    );
}

#[test]
fn test_test_platform_window_operations_are_deterministic() {
    // Arrange
    let platform = TestPlatform::new();
    let expected_window = PlatformWindow {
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
    };

    // Act
    let windows = platform.windows();
    let supplemental = platform.supplemental_windows(42, 0.2);
    let label = platform.app_label(42);
    let missing_label = platform.app_label(7);
    let launched = platform.launch_app("Example", Duration::from_secs(2));
    let front = platform.frontmost_pid();
    let activated = platform.activate_application(42, Some(7));

    // Assert
    assert_eq!(windows, Ok(vec![expected_window]));
    assert_eq!(supplemental, Ok(Vec::new()));
    assert_eq!(
        label,
        Some(AppLabel {
            bundle_id: Some("com.example.app".to_owned()),
            name: Some("Example".to_owned()),
        })
    );
    assert_eq!(missing_label, None);
    assert_eq!(launched, Ok(Some(42)));
    assert_eq!(front, Some(42));
    assert_eq!(activated, Ok(()));
}

#[test]
fn test_test_platform_observation_runtime_is_deterministic() {
    // Arrange
    let platform = TestPlatform::new();
    let request = CaptureRequest {
        pid: 42,
        window_id: Some(7),
    };

    // Act
    let classification = platform.classify_app(42);
    platform.prime_chromium_ax(42);
    let monitor = platform.acquire_monitor(42);
    let captured = platform.capture_snapshot(&request);
    let readback = platform.readback_capture(42, Some(7));

    // Assert
    assert_eq!(classification, AppClassification::default());
    assert_eq!(monitor, Ok(()));
    assert_eq!(
        captured,
        Ok(AxSnapshot {
            pid: 42,
            app: "com.example.app".to_owned(),
            node_count: 1,
            nodes: vec![crate::observation::snapshot::AxNode {
                index: 1,
                depth: 0,
                description: "Example window".to_owned(),
            }],
            ..AxSnapshot::default()
        })
    );
    assert_eq!(readback, Ok(()));
}

#[test]
fn test_test_platform_event_boundary_is_pid_scoped_and_refuses_global_post() {
    // Arrange
    let platform = TestPlatform::new();
    let event = InputEvent::click(1, 2);

    // Act
    let scoped = crate::platform::EventBoundary::post_to_pid(&platform, 42, &event);
    let global = crate::platform::EventBoundary::post_global(&platform, &event);

    // Assert
    assert_eq!(scoped, Ok(()));
    assert_eq!(global, Err(crate::platform::PlatformError::Denied));
}

#[test]
fn test_test_platform_type_text_host_is_deterministic() {
    // Arrange
    let platform = TestPlatform::new();
    let target = crate::input::type_text::TypeTextTarget {
        index: 1,
        window_id: Some(7),
    };
    let request = crate::input::type_text::TypeTextRequest {
        pid: 42,
        text: "hello".to_owned(),
        index: Some(1),
        window_id: Some(7),
        submit: false,
        clear: false,
        activate: false,
        x: None,
        y: None,
    };
    let input = crate::input::type_text::WriteInput {
        request,
        pre_read: crate::input::type_text::FieldSnapshot::default(),
        content_already_present: false,
    };
    let redelivery = crate::input::type_text::AxRedeliveryRequest {
        index: 1,
        window_id: Some(7),
        expected: "hello".to_owned(),
    };
    let host: &dyn crate::input::type_text::TypeTextHost = &platform;

    // Act
    let snapshot = host.read_field(42, &target);
    let write = host.write_text(42, &input);
    let redelivery_outcome = host.ax_redeliver(42, &redelivery);
    host.sleep(Duration::ZERO);

    // Assert
    assert_eq!(host.frontmost_pid(), Some(42));
    assert_eq!(snapshot.role.as_deref(), Some("AXTextArea"));
    assert_eq!(snapshot.value.as_deref(), Some("hello"));
    assert_eq!(
        write,
        Ok(crate::input::type_text::WriteOutcome {
            used_backend: crate::input::type_text::UsedBackend::AxInsert,
        })
    );
    assert_eq!(
        redelivery_outcome,
        crate::input::type_text::AxRedelivery::Written
    );
    assert!(!host.renderer_editing_family(42));
    assert_eq!(
        host.submit(42),
        crate::input::type_text::SubmitOutcome::Delivered
    );
}

#[test]
fn test_test_platform_press_key_host_is_deterministic() {
    // Arrange
    let platform = TestPlatform::new();
    let target = crate::input::press_key::TextTarget(7);
    let dispatch = crate::input::press_key::KeyDispatch {
        token: "space".to_owned(),
        spec: crate::input::press_key::KeySpec::parse("space"),
        background: true,
        panel_baseline: None,
        dispatch_at: None,
    };
    let host: &dyn crate::input::press_key::PressKeyHost = &platform;

    // Act
    let baseline = host.capture_open_panel_baseline(42);
    let focused = host.focused_text_target(42);
    let select = host.verified_select_all(42, &target);
    let deliver = host.deliver_key(42, &dispatch);
    let raise = host.raise_app(42);

    // Assert
    assert_eq!(
        baseline,
        crate::input::press_key::OpenPanelBaseline::default()
    );
    assert_eq!(host.menu_command(42, "cmd+c"), None);
    assert_eq!(focused, None);
    assert_eq!(
        select,
        crate::input::press_key::SelectAllOutcome::NotVerified
    );
    assert_eq!(deliver, Ok(()));
    assert_eq!(raise, Ok(()));
}

#[test]
fn test_test_platform_scroll_host_is_deterministic() {
    // Arrange
    let platform = TestPlatform::new();
    let host: &dyn crate::input::scroll::ScrollHost = &platform;
    let window = crate::input::scroll::WindowInfo {
        window_id: 7,
        pid: 42,
    };
    let point = crate::input::scroll::Point { x: 1.0, y: 2.0 };

    // Act
    let resolved = host.resolve_window(42);
    let fraction = host.window_visible_fraction(7);
    let park = host.park_window(42, 7, &window);
    host.debug_log("scroll park dbg: parked win=7");
    let cached = host.cached_element(42, 5);
    let coordinate = host.resolve_screenshot_coordinate(42, 1.0, 2.0, Some(7));
    let hit = host.text_element_at_point(42, point);
    host.focus_element(crate::input::scroll::ElementHandle(1));
    let lease = host.acquire_window_focus_without_raise(42, 7);
    host.sleep(Duration::from_millis(800));
    host.release_focus_lease(crate::input::scroll::FocusLease(1));
    host.unpark_window(crate::input::scroll::ParkHandle(1), 42);
    let missing_target = host.scroll_worker(42, "{}");
    let invalid_body = host.scroll_worker(42, "not json");
    let indexed = host.scroll_worker(42, "{\"index\":5}");

    // Assert
    assert_eq!(resolved, Some(window));
    assert_eq!(fraction, Some(1.0));
    assert_eq!(park, None);
    assert_eq!(cached, None);
    assert_eq!(coordinate, Some(point));
    assert_eq!(hit, None);
    assert_eq!(lease, None);
    assert_eq!(
        missing_target,
        Ok(crate::input::scroll::worker_error(
            crate::input::scroll::ERROR_NEEDS_TARGET
        ))
    );
    assert_eq!(
        invalid_body,
        Err(crate::platform::PlatformError::Unavailable)
    );
    assert_eq!(indexed, Ok(crate::input::verify::unverifiable()));
}

#[test]
fn test_test_platform_set_value_host_is_deterministic() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let platform = TestPlatform::new();
    let host: &dyn crate::input::set_value::SetValueHost = &platform;
    let element = crate::input::set_value::ElementHandle(1);
    let focus = crate::input::set_value::FocusClickRequest {
        pid: 42,
        input_pid: 42,
        window_id: Some(7),
        element,
        role: Some("AXTextField".to_owned()),
        is_electron_input: false,
    };
    let args = crate::tools::type_text::Args {
        activate: None,
        app: None,
        clear: None,
        index: Some(1),
        pid: Some(42),
        screenshot_id: None,
        snapshot_id: None,
        submit: Some(false),
        text: "hello".to_owned(),
        window_id: Some(7),
        x: None,
        y: None,
    };
    let payload = serde_json::to_string(&args)?;
    let mut expected = crate::input::verify::unverifiable();
    expected.verified = Some(true);
    expected.message = Some("hello".to_owned());

    // Act
    let encoded = host.encode_type_text_args(&args);
    let dispatched = host.dispatch_type_text(42, &payload);
    let invalid = host.dispatch_type_text(42, "{}");
    host.record_action(42, 1, 8);
    host.focus_click_for_set_value(&focus);
    host.sleep(Duration::from_millis(100));

    // Assert
    assert_eq!(host.cached_element(42, 1), None);
    assert_eq!(host.resolve_element(42, 1), Some(element));
    assert_eq!(
        host.is_independent_native_sheet_text_field(element),
        Some(false)
    );
    assert_eq!(
        host.element_role(42, element).as_deref(),
        Some("AXTextField")
    );
    assert_eq!(
        host.classify_app(42),
        crate::platform::AppClassification::default()
    );
    assert_eq!(host.pending_editor_write_guard(42, Some(7), 11), None);
    assert_eq!(host.ax_set_value(42, element, "hello"), Ok(()));
    assert_eq!(host.ax_string_value(42, element).as_deref(), Some("hello"));
    assert_eq!(host.resolve_window_visible_fraction(42), Some(1.0));
    assert!(!host.renderer_editing_family(42));
    assert_eq!(encoded.as_deref(), Some(payload.as_str()));
    assert_eq!(dispatched, expected);
    assert_eq!(invalid, crate::error::ToolFailure::BadArgs.into_result());
    assert_eq!(host.electron_clear(42, element), Ok(()));
    assert_eq!(host.electron_type(42, element, "hello"), Ok(()));
    assert_eq!(
        host.axwrite_first_env("ANTON_CU_SET_VALUE_AXWRITE_FIRST"),
        None
    );
    Ok(())
}

#[test]
fn test_test_platform_select_text_resolve_element_returns_the_fixed_handle() {
    // Arrange
    let platform = TestPlatform::new();

    // Act
    let resolved = crate::input::select_text::SelectTextHost::resolve_element(&platform, 42, 0);

    // Assert
    assert_eq!(resolved, Ok(crate::input::select_text::ElementHandle(1)));
}

#[test]
fn test_test_platform_secondary_action_host_methods_are_deterministic() {
    // Arrange
    let platform = TestPlatform::new();
    let handle = crate::input::secondary_action::ElementHandle(1);

    // Act
    crate::input::secondary_action::SecondaryActionHost::release_context_menu(&platform, 42);
    let blocked = crate::input::secondary_action::SecondaryActionHost::native_sheet_blocked(
        &platform, 42, 0, handle,
    );
    let window =
        crate::input::secondary_action::SecondaryActionHost::host_window_id(&platform, 42, handle);
    crate::input::secondary_action::SecondaryActionHost::burst_invalidate(&platform, 42);
    let open =
        crate::input::secondary_action::SecondaryActionHost::observe_open_menu(&platform, 42);
    crate::input::secondary_action::SecondaryActionHost::sleep(&platform, Duration::from_millis(5));

    // Assert
    assert_eq!((blocked, window, open), (Some(false), Some(7), Some(true)));
}

#[test]
fn test_test_platform_paste_host_window_and_focus_seams_are_deterministic() {
    // Arrange
    let platform = TestPlatform::new();
    let target = crate::input::paste::PasteTarget {
        pid: 42,
        window_id: 7,
    };

    // Act
    let preferred = crate::input::paste::PasteHost::preferred_window_from_list(&platform, 42);
    let resolved = crate::input::paste::PasteHost::resolve_window(&platform, 42);
    let native_focus =
        crate::input::paste::PasteHost::focused_native_text_element(&platform, &target);
    let bound = crate::input::paste::PasteHost::preparation_is_bound(&platform, &target);
    let preserved =
        crate::input::paste::PasteHost::preserve_inactive_text_focus(&platform, &target);
    crate::input::paste::PasteHost::complete_renderer_preparation(&platform, &target);

    // Assert
    assert_eq!(preferred, None);
    assert_eq!(resolved, None);
    assert_eq!(native_focus, None);
    assert!(bound);
    assert_eq!(preserved, None);
}

#[test]
fn test_test_platform_drag_paths_host_clear_anchor_and_pending_are_deterministic() {
    // Arrange
    let platform = TestPlatform::new();

    // Act
    let cleared = crate::input::drag_paths::DragPathsHost::clear_anchor(&platform, 42, Some(7));
    let pending =
        crate::input::drag_paths::DragPathsHost::has_pending_editor_write(&platform, 42, Some(7));

    // Assert
    assert_eq!((cleared, pending), (Ok(()), Some(false)));
}

#[test]
fn test_test_platform_context_menu_recovery_methods_return_ok() {
    // Arrange
    let platform = TestPlatform::new();
    let owner = crate::input::context_menu::ContextMenuOwner {
        session: None,
        request: None,
    };

    // Act
    let armed = crate::input::context_menu::ContextMenuRecovery::arm(&platform, 42, 7, owner);
    let started = crate::input::context_menu::ContextMenuRecovery::start(&platform);
    let maintained = crate::input::context_menu::ContextMenuRecovery::maintain(
        &platform,
        Duration::from_millis(1),
    );
    let stopped = crate::input::context_menu::ContextMenuRecovery::stop(&platform);

    // Assert
    assert_eq!(
        (armed, started, maintained, stopped),
        (Ok(()), Ok(()), Ok(()), Ok(()))
    );
}

#[test]
fn test_test_platform_recording_fake_pushes_and_drains() {
    // Arrange
    let fake = crate::test_platform::RecordingFake::new(4_242);
    let event = crate::record::tap::SyntheticEvent {
        pid: 100,
        timestamp_ms: 5,
        ..crate::record::tap::SyntheticEvent::default()
    };

    // Act
    let accepted = fake.push_tap_event(crate::record::tap::TapEventType::LEFT_MOUSE_DOWN, &event);
    let drained = fake.drain();
    let self_event = crate::record::tap::SyntheticEvent {
        pid: 4_242,
        ..event.clone()
    };
    let dropped = fake.push_tap_event(
        crate::record::tap::TapEventType::LEFT_MOUSE_DOWN,
        &self_event,
    );
    let after = fake.drain();

    // Assert
    assert!(accepted);
    assert_eq!(fake.recorder_pid(), 4_242);
    assert_eq!(
        drained
            .first()
            .map(|value| (value.kind, value.timestamp_ms)),
        Some((crate::record::event::EventKind::MouseClick, 5))
    );
    assert!(!dropped);
    assert_eq!(after.len(), 0);
}

#[test]
fn test_test_platform_recording_fake_exposes_the_sink() {
    // Arrange
    let fake = crate::test_platform::RecordingFake::new(7);
    let event = crate::record::event::RecordedEvent::new(
        crate::record::event::EventKind::KeyDown,
        crate::record::event::EventSource::EventTap,
        12,
    );

    // Act
    let sent = fake.sink().send(event.clone());
    let drained = fake.drain();

    // Assert
    assert_eq!(sent, Ok(()));
    assert_eq!(drained, vec![event]);
}

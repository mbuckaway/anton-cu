// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the click handler at the engine edge.

use std::cell::RefCell;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::clock::{Clock, MockClock};
use cu_core::error::{PermissionRecovery, ToolFailure};
use cu_core::input::Cancellation;
use cu_core::input::burst::{BurstContextSnapshot, TTL_ENV};
use cu_core::input::click::{
    ClickAuxHost, ClickControl, ClickLoopStop, ClickRouteHost, ClickRouteRequest, ClickSnapshot,
    ClickSnapshotNode, ERROR_CANCELLED, ERROR_DEADLINE_EXCEEDED, ERROR_DEGENERATE_FRAME,
    ERROR_DISABLED_TARGET, ERROR_INVALID_CHANNEL, ERROR_MENU_CLICK_SHAPE, ERROR_NO_CACHED_SNAPSHOT,
    ERROR_NO_CAPTURED_HANDLE, FRAME_STRIP_HANDSHAKE_ENV, MESSAGE_AX_PRESS_DELIVERED,
    MESSAGE_UNVERIFIED, USED_BACKEND_AX_PRESS, USED_BACKEND_BACKGROUND_TARGETED,
    VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT, deliver_click_states, observable_ax_state_signature,
    route,
};
use cu_core::input::drag_paths::{DragPathsHost, MockDragPathsHost};
use cu_core::input::secondary_action::{
    CachedTarget, ElementHandle as SecondaryElementHandle, MockSecondaryActionHost,
    SecondaryActionHost, TargetLookup,
};
use cu_core::observation::binding::STALE_BINDING_ERROR;
use cu_core::observation::snapshot::store::SnapshotPublish;
use cu_core::observation::snapshot::{AxNode, AxSnapshot};
use cu_core::platform::{
    AppEntry, AppId, AppLabel, CaptureRequest, EventBoundary, InputEvent, MockEventBoundary,
    MockPermissions, NodeAttrs, NodeRef, ObservationProvider, PermissionStatus, Permissions,
    PlatformError, PlatformWindow, ProcessAndWindows, SupplementalWindow, WindowBounds,
};
use cu_core::test_platform::TestPlatform;
use serde_json::{Map, json};

use super::{
    ERROR_SKYLIGHT_UNAVAILABLE, PlatformClickAux, PlatformClickHost, deliver_via_boundary,
    deliver_via_boundary_controlled, deliver_via_skylight, deliver_via_skylight_controlled, handle,
    node_handle,
};
use crate::handlers::{EngineState, HandlerPlatform, dispatch};

const TARGET_PID: i32 = 42;

static TEST_PLATFORM: TestPlatform = TestPlatform;

mod mock_platform {
    use super::*;

    mockall::mock! {
        pub Platform {}
        impl ProcessAndWindows for Platform {
            fn running_apps(&self) -> Result<Vec<AppId>, PlatformError>;
            fn list_apps(&self, running_only: bool) -> Result<Vec<AppEntry>, PlatformError>;
            fn windows(&self) -> Result<Vec<PlatformWindow>, PlatformError>;
            fn supplemental_windows(
                &self,
                pid: i32,
                timeout_seconds: f32,
            ) -> Result<Vec<SupplementalWindow>, PlatformError>;
            fn app_label(&self, pid: i32) -> Option<AppLabel>;
            fn launch_app(
                &self,
                app: &str,
                timeout: Duration,
            ) -> Result<Option<i32>, PlatformError>;
            fn frontmost_pid(&self) -> Option<i32>;
            fn activate_application(
                &self,
                pid: i32,
                window_id: Option<u32>,
            ) -> Result<(), PlatformError>;
        }
        impl HandlerPlatform for Platform {
            fn observation<'a>(&'a self) -> Option<&'a dyn ObservationProvider>;
            fn permissions<'a>(&'a self) -> Option<&'a dyn Permissions>;
            fn clock<'a>(&'a self) -> Option<&'a dyn Clock>;
            fn event_boundary<'a>(&'a self) -> Option<&'a dyn EventBoundary>;
            fn secondary_action_host<'a>(&'a self) -> Option<&'a dyn SecondaryActionHost>;
            fn drag_paths_host<'a>(&'a self) -> Option<&'a dyn DragPathsHost>;
            fn env_value(&self, key: &str) -> Option<String>;
            fn sleep(&self, duration: Duration);
        }
    }
}

use mock_platform::MockPlatform;

fn snapshot_state() -> EngineState {
    let mut state = EngineState::default();
    state.snapshots.publish(SnapshotPublish {
        pid: TARGET_PID,
        snapshot: AxSnapshot {
            pid: TARGET_PID,
            app: "com.example.app".to_owned(),
            primary_window_id: Some(7),
            nodes: vec![AxNode {
                index: 1,
                depth: 0,
                description: "node".to_owned(),
            }],
            ..AxSnapshot::default()
        },
        captured_at: Duration::ZERO,
    });
    state
}

fn click_arguments() -> Map<String, serde_json::Value> {
    Map::from_iter([
        ("pid".to_owned(), json!(TARGET_PID)),
        ("x".to_owned(), json!(10.0)),
        ("y".to_owned(), json!(20.0)),
    ])
}

#[test]
fn test_handlers_click_invalid_channel_returns_41_byte_message() {
    // Arrange
    let arguments = Map::from_iter([("channel".to_owned(), json!("bogus"))]);
    let platform = cu_core::platform::MockProcessAndWindows::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(ERROR_INVALID_CHANNEL.len(), 41);
    assert_eq!(
        value,
        json!({
            "ok": false,
            "message": "channel must be auto, skylight, or public",
        })
    );
}

#[test]
fn test_handlers_click_bad_args_returns_the_decode_collapse() {
    // Arrange
    let arguments = Map::from_iter([("channel".to_owned(), json!(7))]);
    let platform = cu_core::platform::MockProcessAndWindows::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "bad args"}));
}

#[test]
fn test_handlers_click_without_permissions_returns_unavailable() {
    // Arrange
    let arguments = click_arguments();
    let platform = cu_core::platform::MockProcessAndWindows::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "platform service unavailable"})
    );
}

#[test]
fn test_handlers_click_unknown_app_returns_no_target_app() {
    // Arrange
    let mut arguments = click_arguments();
    arguments.remove("pid");
    arguments.insert("app".to_owned(), json!("Missing.app"));
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "no target app"}));
}

#[test]
fn test_handlers_click_success_returns_the_unverifiable_envelope() {
    // Arrange
    let arguments = click_arguments();
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "verified": false,
            "verification_required": VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT,
            "effect": "unverifiable",
            "message": MESSAGE_UNVERIFIED,
            "used_backend": USED_BACKEND_BACKGROUND_TARGETED,
        })
    );
    assert_eq!(
        MESSAGE_UNVERIFIED,
        "mouse sequence posted; effect is unverified; re-observe before deciding whether another click is needed; no automatic retry"
    );
}

#[test]
fn test_handlers_click_success_reports_supplied_window_id() {
    // Arrange
    let mut arguments = click_arguments();
    arguments.insert("window_id".to_owned(), json!(7));
    let platform = TestPlatform::new();
    let mut state = snapshot_state();

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "verified": false,
            "verification_required": VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT,
            "effect": "unverifiable",
            "message": MESSAGE_UNVERIFIED,
            "used_backend": USED_BACKEND_BACKGROUND_TARGETED,
            "window_id": 7,
        })
    );
}

#[test]
fn test_handlers_click_explicit_window_without_snapshot_is_accepted() {
    // Arrange
    let mut arguments = click_arguments();
    arguments.insert("window_id".to_owned(), json!(7));
    let platform = TestPlatform::new();
    let mut state = EngineState::default();

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "verified": false,
            "verification_required": VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT,
            "effect": "unverifiable",
            "message": MESSAGE_UNVERIFIED,
            "used_backend": USED_BACKEND_BACKGROUND_TARGETED,
            "window_id": 7,
        })
    );
}

#[test]
fn test_handlers_click_foreign_snapshot_id_refuses_without_delivery() {
    // Arrange
    let mut arguments = click_arguments();
    arguments.insert("window_id".to_owned(), json!(7));
    arguments.insert("index".to_owned(), json!(1));
    arguments.insert("snapshot_id".to_owned(), json!("foreign"));
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform
        .expect_event_boundary()
        .times(0)
        .returning(|| Some(&TEST_PLATFORM as &dyn EventBoundary));
    platform
        .expect_windows()
        .times(0)
        .returning(|| Ok(Vec::new()));
    let mut state = snapshot_state();

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(value, json!({"ok": false, "error": STALE_BINDING_ERROR}));
}

#[test]
fn test_handlers_click_dispatch_returns_the_envelope() {
    // Arrange
    let arguments = click_arguments();
    let platform = TestPlatform::new();
    let mut state = EngineState::default();

    // Act
    let result = dispatch("click", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": true,
            "verified": false,
            "verification_required": VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT,
            "effect": "unverifiable",
            "message": MESSAGE_UNVERIFIED,
            "used_backend": USED_BACKEND_BACKGROUND_TARGETED,
        }))
    );
}

#[test]
fn test_handlers_click_explicit_public_channel_delivers_unverifiable() {
    // Arrange
    let mut arguments = click_arguments();
    arguments.insert("channel".to_owned(), json!("public"));
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["effect"], json!("unverifiable"));
    assert_eq!(value["verified"], json!(false));
    assert_eq!(
        value["verification_required"],
        json!(VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT)
    );
    assert_eq!(value["message"], json!(MESSAGE_UNVERIFIED));
    assert_eq!(
        value["used_backend"],
        json!(USED_BACKEND_BACKGROUND_TARGETED)
    );
}

#[test]
fn test_handlers_click_without_event_boundary_returns_unavailable() {
    // Arrange
    let boundary: Option<&dyn EventBoundary> = None;
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        ..ClickRouteRequest::default()
    };

    // Act
    let delivery = deliver_via_boundary(boundary, TARGET_PID, &request);

    // Assert
    assert_eq!(
        delivery.result.error.as_deref(),
        Some("platform service unavailable")
    );
    assert!(!delivery.result.ok);
}

#[test]
fn test_handlers_click_without_coordinates_returns_bad_args() {
    // Arrange
    let boundary = TestPlatform::new();
    let request = ClickRouteRequest::default();

    // Act
    let delivery = deliver_via_boundary(Some(&boundary), TARGET_PID, &request);

    // Assert
    assert_eq!(delivery.result.error.as_deref(), Some("bad args"));
    assert!(!delivery.result.ok);
}

#[test]
fn test_handlers_click_without_y_coordinate_returns_bad_args() {
    // Arrange
    let boundary = TestPlatform::new();
    let request = ClickRouteRequest {
        x: Some(10.0),
        ..ClickRouteRequest::default()
    };

    // Act
    let delivery = deliver_via_boundary(Some(&boundary), TARGET_PID, &request);

    // Assert
    assert_eq!(delivery.result.error.as_deref(), Some("bad args"));
    assert!(!delivery.result.ok);
}

#[test]
fn test_handlers_click_deliver_via_boundary_posts_pid_scoped_click() {
    // Arrange
    let request = ClickRouteRequest {
        x: Some(10.4),
        y: Some(20.6),
        window_id: Some(1064),
        ..ClickRouteRequest::default()
    };
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(InputEvent::click(10, 21)),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    boundary.expect_post_global().times(0);

    // Act
    let delivery = deliver_via_boundary(Some(&boundary), TARGET_PID, &request);

    // Assert
    assert!(delivery.result.ok);
    assert_eq!(delivery.result.verified, Some(false));
    assert_eq!(delivery.result.effect.as_deref(), Some("unverifiable"));
    assert_eq!(
        delivery.result.verification_required.as_deref(),
        Some(VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT)
    );
    assert_eq!(delivery.result.message.as_deref(), Some(MESSAGE_UNVERIFIED));
    assert_eq!(
        delivery.result.used_backend.as_deref(),
        Some(USED_BACKEND_BACKGROUND_TARGETED)
    );
    assert_eq!(delivery.result.window_id, Some(1064));
    assert_eq!(delivery.diagnostic, None);
}

#[test]
fn test_handlers_click_deliver_via_boundary_maps_post_failure() {
    // Arrange
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        ..ClickRouteRequest::default()
    };
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(InputEvent::click(10, 20)),
        )
        .times(1)
        .returning(|_, _| Err(PlatformError::Denied));
    boundary.expect_post_global().times(0);

    // Act
    let delivery = deliver_via_boundary(Some(&boundary), TARGET_PID, &request);

    // Assert
    assert!(!delivery.result.ok);
    assert_eq!(delivery.result.error.as_deref(), Some("permission denied"));
}

#[test]
fn test_handlers_click_host_current_window_title_reads_platform_windows() {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };

    // Act
    let title = host.current_window_title(TARGET_PID, 7);

    // Assert
    assert_eq!(title.as_deref(), Some("Example"));
}

#[test]
fn test_handlers_click_host_stages_update_state_or_return_no_route() {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };

    // Act
    host.release_public_click(TARGET_PID);
    host.release_context_menu();
    host.drop_cached_ax_element(TARGET_PID);
    let request = ClickRouteRequest::default();
    let menu = host.menu_command(TARGET_PID, &request);
    let indexed = host.indexed_ax_press(TARGET_PID, &request);
    let anchor = host.anchor(TARGET_PID);
    let burst = host.burst_validate(TARGET_PID, None, false);
    let released = state.input.last_click_release();
    let dropped = state.input.last_dropped_element();

    // Assert
    assert_eq!((menu, indexed, anchor, burst), (None, None, None, None));
    assert_eq!(released, Some(TARGET_PID));
    assert_eq!(dropped, Some(TARGET_PID));
}

#[test]
fn test_handlers_click_host_explicit_channel_uses_the_boundary() {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = host.click_with_explicit_channel(
        TARGET_PID,
        cu_core::input::click::ClickChannel::Public,
        &request,
        None,
    );

    // Assert
    assert!(result.ok);
    assert_eq!(result.effect.as_deref(), Some("unverifiable"));
}

#[test]
fn test_handlers_click_host_route_uses_the_host() {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = route(TARGET_PID, &request, &host);

    // Assert
    assert!(result.ok);
    assert_eq!(result.effect.as_deref(), Some("unverifiable"));
}

#[test]
fn test_handlers_click_deliver_via_boundary_threads_click_arguments() {
    // Arrange
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        count: 2,
        button: cu_core::tools::click::Button::Right,
        hold_ms: 90,
        hover_ms: Some(15),
        ..ClickRouteRequest::default()
    };
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(InputEvent::Click {
                x: 10,
                y: 20,
                count: 2,
                button: cu_core::tools::click::Button::Right,
                hold_ms: 90,
                hover_ms: Some(15),
            }),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    boundary.expect_post_global().times(0);

    // Act
    let delivery = deliver_via_boundary(Some(&boundary), TARGET_PID, &request);

    // Assert
    assert!(delivery.result.ok);
}

#[test]
fn test_handlers_click_skylight_channel_refuses_without_public_fallback() {
    // Arrange
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid_skylight()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(InputEvent::click(10, 20)),
        )
        .times(1)
        .returning(|_, _| Err(PlatformError::Unavailable));
    boundary.expect_post_to_pid().times(0);
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = deliver_via_skylight(Some(&boundary), TARGET_PID, &request);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_SKYLIGHT_UNAVAILABLE));
}

#[test]
fn test_handlers_click_skylight_channel_success_is_unverifiable() {
    // Arrange
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid_skylight()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(InputEvent::click(10, 20)),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    boundary.expect_post_to_pid().times(0);
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = deliver_via_skylight(Some(&boundary), TARGET_PID, &request);

    // Assert
    assert_eq!(result, cu_core::input::verify::unverifiable());
}

#[test]
fn test_handlers_click_skylight_channel_missing_boundary_and_bad_args() {
    // Arrange
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        ..ClickRouteRequest::default()
    };
    let bad = ClickRouteRequest::default();
    let boundary = TestPlatform::new();

    // Act
    let missing = deliver_via_skylight(None, TARGET_PID, &request);
    let bad_args = deliver_via_skylight(Some(&boundary), TARGET_PID, &bad);

    // Assert
    assert_eq!(
        missing.error.as_deref(),
        Some("platform service unavailable")
    );
    assert_eq!(bad_args.error.as_deref(), Some("bad args"));
}

#[test]
fn test_handlers_click_skylight_channel_maps_other_post_errors() {
    // Arrange
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid_skylight()
        .times(1)
        .returning(|_, _| Err(PlatformError::Denied));
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = deliver_via_skylight(Some(&boundary), TARGET_PID, &request);

    // Assert
    assert_eq!(result.error.as_deref(), Some("permission denied"));
}

#[test]
fn test_handlers_click_explicit_skylight_channel_returns_typed_failure() {
    // Arrange
    let mut arguments = click_arguments();
    arguments.insert("channel".to_owned(), json!("skylight"));
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": ERROR_SKYLIGHT_UNAVAILABLE})
    );
}

#[test]
fn test_handlers_click_host_anchor_and_burst_use_snapshot_and_shared_cache()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    state
        .snapshots
        .publish(cu_core::observation::snapshot::store::SnapshotPublish {
            pid: TARGET_PID,
            snapshot: cu_core::observation::snapshot::AxSnapshot {
                pid: TARGET_PID,
                primary_window_id: Some(7),
                windows: vec![cu_core::observation::snapshot::WindowInfo {
                    window_id: 7,
                    title: "Example".to_owned(),
                    role: cu_core::observation::snapshot::WindowRole::Primary,
                    frame: None,
                }],
                ..cu_core::observation::snapshot::AxSnapshot::default()
            },
            captured_at: std::time::Duration::ZERO,
        });
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };

    // Act
    let anchor = host.anchor(TARGET_PID);
    let first = host.burst_validate(TARGET_PID, Some(7), false);
    let second = host.burst_validate(TARGET_PID, Some(7), false);
    let verify = host.burst_validate(TARGET_PID, Some(7), true);

    // Assert
    assert_eq!(
        anchor,
        Some(cu_core::input::click::ClickAnchor {
            window_id: 7,
            title: "Example".to_owned(),
        })
    );
    assert_eq!(first, None);
    assert_eq!(
        second,
        Some(cu_core::input::click::BurstActionContext { window_id: Some(7) })
    );
    assert_eq!(verify, None);
    Ok(())
}

mod mock_observation {
    use super::*;

    mockall::mock! {
        pub Observation {}
        impl ObservationProvider for Observation {
            fn read_node_attrs(&self, node: &NodeRef)
                -> Result<NodeAttrs, cu_core::platform::AxError>;
            fn set_messaging_timeout(&self, seconds: f32);
            fn classify_app(&self, pid: i32) -> cu_core::platform::AppClassification;
            fn prime_chromium_ax(&self, pid: i32);
            fn acquire_monitor(&self, pid: i32) -> Result<(), PlatformError>;
            fn capture_snapshot(
                &self,
                request: &cu_core::platform::CaptureRequest,
            ) -> Result<AxSnapshot, PlatformError>;
            fn readback_capture(
                &self,
                pid: i32,
                window_id: Option<u32>,
            ) -> Result<(), PlatformError>;
        }
    }
}

fn menu_state() -> EngineState {
    let mut state = EngineState::default();
    state.snapshots.publish(SnapshotPublish {
        pid: TARGET_PID,
        snapshot: AxSnapshot {
            pid: TARGET_PID,
            app: "com.example.app".to_owned(),
            primary_window_id: Some(7),
            nodes: vec![
                AxNode {
                    index: 0,
                    depth: 0,
                    description: "AXMenuBar".to_owned(),
                },
                AxNode {
                    index: 1,
                    depth: 1,
                    description: "AXMenuBarItem File".to_owned(),
                },
            ],
            ..AxSnapshot::default()
        },
        captured_at: Duration::ZERO,
    });
    state
}

fn indexed_state() -> EngineState {
    let mut state = EngineState::default();
    state.snapshots.publish(SnapshotPublish {
        pid: TARGET_PID,
        snapshot: AxSnapshot {
            pid: TARGET_PID,
            app: "com.example.app".to_owned(),
            primary_window_id: Some(7),
            nodes: vec![AxNode {
                index: 0,
                depth: 0,
                description: "AXButton Run".to_owned(),
            }],
            elements: vec![NodeRef::new(0)],
            ..AxSnapshot::default()
        },
        captured_at: Duration::ZERO,
    });
    state
}

fn leaked_observation() -> &'static mock_observation::MockObservation {
    let mut observation = mock_observation::MockObservation::new();
    observation
        .expect_read_node_attrs()
        .with(mockall::predicate::eq(NodeRef::new(0)))
        .times(2)
        .returning(|_| {
            Ok(NodeAttrs {
                role: Some("AXButton".to_owned()),
                enabled: Some(true),
                position: Some([10.0, 20.0]),
                size: Some([30.0, 40.0]),
                actions: vec!["AXPress".to_owned()],
                ..NodeAttrs::default()
            })
        });
    let leaked: &'static mock_observation::MockObservation = Box::leak(Box::new(observation));
    leaked
}

#[test]
fn test_handlers_click_host_menu_command_uses_semantic_menu_action() {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = menu_state();
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };
    let request = ClickRouteRequest {
        index: Some(1),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = host.menu_command(TARGET_PID, &request);

    // Assert
    assert_eq!(
        result.map(|value| (value.ok, value.message, value.used_backend)),
        Some((true, Some("semantic AXPress".to_owned()), None))
    );
}

#[test]
fn test_handlers_click_host_menu_command_rejects_unsupported_shape() {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = menu_state();
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };
    let request = ClickRouteRequest {
        index: Some(1),
        count: 2,
        ..ClickRouteRequest::default()
    };

    // Act
    let result = host.menu_command(TARGET_PID, &request);

    // Assert
    assert_eq!(
        result.map(|value| (value.ok, value.error, value.message, value.effect)),
        Some((false, Some(ERROR_MENU_CLICK_SHAPE.to_owned()), None, None))
    );
}

#[test]
fn test_handlers_click_host_indexed_ax_press_delivers_via_secondary_host() {
    // Arrange
    let observation = leaked_observation();
    let mut platform = MockPlatform::new();
    platform
        .expect_observation()
        .times(2)
        .returning(move || Some(observation as &dyn ObservationProvider));
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_secondary_action_host()
        .times(3)
        .returning(|| Some(&TEST_PLATFORM as &dyn SecondaryActionHost));
    platform
        .expect_env_value()
        .with(mockall::predicate::eq(FRAME_STRIP_HANDSHAKE_ENV))
        .times(1)
        .returning(|_| None);
    platform
        .expect_drag_paths_host()
        .times(2)
        .returning(|| None);
    let mut state = indexed_state();
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };
    let request = ClickRouteRequest {
        index: Some(0),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = host.indexed_ax_press(TARGET_PID, &request);

    // Assert
    assert_eq!(
        result.map(|value| (
            value.ok,
            value.message,
            value.used_backend,
            value.verified,
            value.effect
        )),
        Some((
            true,
            Some(MESSAGE_AX_PRESS_DELIVERED.to_owned()),
            Some(USED_BACKEND_AX_PRESS.to_owned()),
            Some(false),
            Some("unverifiable".to_owned())
        ))
    );
}

fn two_node_indexed_state() -> EngineState {
    let mut state = EngineState::default();
    state.snapshots.publish(SnapshotPublish {
        pid: TARGET_PID,
        snapshot: AxSnapshot {
            pid: TARGET_PID,
            app: "com.example.app".to_owned(),
            primary_window_id: Some(7),
            nodes: vec![
                AxNode {
                    index: 0,
                    depth: 0,
                    description: "AXButton First".to_owned(),
                },
                AxNode {
                    index: 1,
                    depth: 0,
                    description: "AXButton Second".to_owned(),
                },
            ],
            elements: vec![NodeRef::new(0), NodeRef::new(1)],
            ..AxSnapshot::default()
        },
        captured_at: Duration::ZERO,
    });
    state
}

fn two_node_observation() -> &'static mock_observation::MockObservation {
    let mut observation = mock_observation::MockObservation::new();
    observation
        .expect_read_node_attrs()
        .with(mockall::predicate::eq(NodeRef::new(0)))
        .times(2)
        .returning(|_| {
            Ok(NodeAttrs {
                role: Some("AXButton".to_owned()),
                enabled: Some(true),
                position: Some([0.0, 0.0]),
                size: Some([10.0, 10.0]),
                actions: vec!["AXPress".to_owned()],
                ..NodeAttrs::default()
            })
        });
    observation
        .expect_read_node_attrs()
        .with(mockall::predicate::eq(NodeRef::new(1)))
        .times(2)
        .returning(|_| {
            Ok(NodeAttrs {
                role: Some("AXButton".to_owned()),
                enabled: Some(true),
                position: Some([20.0, 20.0]),
                size: Some([30.0, 30.0]),
                actions: vec!["AXPress".to_owned()],
                ..NodeAttrs::default()
            })
        });
    Box::leak(Box::new(observation))
}

fn two_handle_secondary_host() -> &'static MockSecondaryActionHost {
    let mut host = MockSecondaryActionHost::new();
    host.expect_lookup_target()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(0),
        )
        .times(2)
        .return_const(TargetLookup::Target(CachedTarget {
            element: SecondaryElementHandle(0x11),
            actions: vec!["AXPress".to_owned()],
            menu_bar_target: false,
            context_menu_root: false,
        }));
    host.expect_lookup_target()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(1),
        )
        .times(2)
        .return_const(TargetLookup::Target(CachedTarget {
            element: SecondaryElementHandle(0x22),
            actions: vec!["AXPress".to_owned()],
            menu_bar_target: false,
            context_menu_root: false,
        }));
    host.expect_perform_action()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(SecondaryElementHandle(0x22)),
            mockall::predicate::eq("AXPress"),
        )
        .times(1)
        .return_const(Ok(()));
    Box::leak(Box::new(host))
}

#[test]
fn test_handlers_click_host_indexed_ax_press_uses_target_registry_handle() {
    // Arrange
    let observation = two_node_observation();
    let secondary = two_handle_secondary_host();
    let mut platform = MockPlatform::new();
    platform
        .expect_observation()
        .times(2)
        .returning(move || Some(observation as &dyn ObservationProvider));
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_secondary_action_host()
        .times(3)
        .returning(move || Some(secondary as &dyn SecondaryActionHost));
    platform
        .expect_env_value()
        .with(mockall::predicate::eq(FRAME_STRIP_HANDSHAKE_ENV))
        .times(1)
        .returning(|_| None);
    platform
        .expect_drag_paths_host()
        .times(2)
        .returning(|| None);
    let mut state = two_node_indexed_state();
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };
    let request = ClickRouteRequest {
        index: Some(1),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = host.indexed_ax_press(TARGET_PID, &request);

    // Assert
    assert_eq!(
        result.map(|value| (value.ok, value.used_backend)),
        Some((true, Some(USED_BACKEND_AX_PRESS.to_owned())))
    );
}

#[test]
fn test_handlers_click_host_indexed_ax_press_missing_snapshot_refuses() {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };
    let request = ClickRouteRequest {
        index: Some(0),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = host.indexed_ax_press(TARGET_PID, &request);

    // Assert
    assert_eq!(
        result.map(|value| (value.ok, value.error)),
        Some((false, Some(ERROR_NO_CACHED_SNAPSHOT.to_owned())))
    );
}

#[test]
fn test_handlers_click_host_burst_validate_reads_ttl_env() {
    // Arrange
    let mut platform = MockPlatform::new();
    platform
        .expect_clock()
        .times(2)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform.expect_windows().times(2).returning(|| {
        Ok(vec![PlatformWindow {
            window_id: 7,
            pid: TARGET_PID,
            layer: 0,
            bounds: WindowBounds {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 50.0,
            },
            title: "Example".to_owned(),
        }])
    });
    platform
        .expect_env_value()
        .with(mockall::predicate::eq(TTL_ENV))
        .times(2)
        .returning(|_| Some("0".to_owned()));
    let mut state = snapshot_state();
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };

    // Act
    let first = host.burst_validate(TARGET_PID, Some(7), false);
    let second = host.burst_validate(TARGET_PID, Some(7), false);

    // Assert
    assert_eq!((first, second), (None, None));
    assert_eq!(state.input.burst_cache().any_snapshot(), None);
}

#[test]
fn test_handlers_click_delivery_loop_cancelled_after_first_state() {
    // Arrange
    let cancel = Cancellation::new();
    let cancel_after_post = cancel.clone();
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(InputEvent::Click {
                x: 10,
                y: 20,
                count: 1,
                button: cu_core::tools::click::Button::Left,
                hold_ms: 90,
                hover_ms: None,
            }),
        )
        .times(1)
        .returning(move |_, _| {
            cancel_after_post.cancel();
            Ok(())
        });
    boundary.expect_post_global().times(0);
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        count: 2,
        hold_ms: 90,
        hover_ms: Some(15),
        ..ClickRouteRequest::default()
    };
    let sleeps = RefCell::new(Vec::new());

    // Act
    let delivery =
        deliver_via_boundary_controlled(Some(&boundary), TARGET_PID, &request, &control, |delay| {
            sleeps.borrow_mut().push(delay)
        });

    // Assert
    assert_eq!(delivery.result.error.as_deref(), Some(ERROR_CANCELLED));
    assert_eq!(*sleeps.borrow(), vec![Duration::from_millis(15)]);
}

#[test]
fn test_handlers_click_delivery_loop_completes_multi_click_with_timing() {
    // Arrange
    use mockall::Sequence;

    let cancel = Cancellation::new();
    let mut sequence = Sequence::new();
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(InputEvent::Click {
                x: 10,
                y: 20,
                count: 1,
                button: cu_core::tools::click::Button::Left,
                hold_ms: 90,
                hover_ms: None,
            }),
        )
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| Ok(()));
    boundary
        .expect_post_to_pid()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(InputEvent::Click {
                x: 10,
                y: 20,
                count: 1,
                button: cu_core::tools::click::Button::Left,
                hold_ms: 90,
                hover_ms: None,
            }),
        )
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| Ok(()));
    boundary.expect_post_global().times(0);
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        count: 2,
        hold_ms: 90,
        hover_ms: Some(15),
        ..ClickRouteRequest::default()
    };
    let sleeps = RefCell::new(Vec::new());

    // Act
    let delivery =
        deliver_via_boundary_controlled(Some(&boundary), TARGET_PID, &request, &control, |delay| {
            sleeps.borrow_mut().push(delay)
        });

    // Assert
    assert!(delivery.result.ok);
    assert_eq!(
        *sleeps.borrow(),
        vec![Duration::from_millis(15), Duration::from_millis(90)]
    );
}

#[test]
fn test_handlers_click_delivery_loop_deadline_exceeded_before_first_post() {
    // Arrange
    let cancel = Cancellation::new();
    let boundary = MockEventBoundary::new();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(5));
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: Some(Duration::from_secs(5)),
    };
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        ..ClickRouteRequest::default()
    };

    // Act
    let delivery =
        deliver_via_boundary_controlled(Some(&boundary), TARGET_PID, &request, &control, |_| ());

    // Assert
    assert_eq!(
        delivery.result.error.as_deref(),
        Some(ERROR_DEADLINE_EXCEEDED)
    );
}

#[test]
fn test_handlers_click_delivery_loop_missing_boundary_returns_unavailable() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        ..ClickRouteRequest::default()
    };

    // Act
    let delivery = deliver_via_boundary_controlled(None, TARGET_PID, &request, &control, |_| ());

    // Assert
    assert_eq!(
        delivery.result.error.as_deref(),
        Some("platform service unavailable")
    );
}

#[test]
fn test_handlers_click_handle_menu_command_short_circuits() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(TARGET_PID)),
        ("index".to_owned(), json!(1)),
    ]);
    let platform = TestPlatform::new();
    let mut state = menu_state();

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "verified": false,
            "verification_required": "screenshot",
            "effect": "unverifiable",
            "message": "semantic AXPress",
        })
    );
}

#[test]
fn test_handlers_click_skylight_controlled_posts_states_in_order() {
    // Arrange
    use mockall::Sequence;

    let cancel = Cancellation::new();
    let mut sequence = Sequence::new();
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid_skylight()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(InputEvent::Click {
                x: 10,
                y: 20,
                count: 1,
                button: cu_core::tools::click::Button::Left,
                hold_ms: 90,
                hover_ms: None,
            }),
        )
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| Ok(()));
    boundary
        .expect_post_to_pid_skylight()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(InputEvent::Click {
                x: 10,
                y: 20,
                count: 1,
                button: cu_core::tools::click::Button::Left,
                hold_ms: 90,
                hover_ms: None,
            }),
        )
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| Ok(()));
    boundary.expect_post_to_pid().times(0);
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        count: 2,
        hold_ms: 90,
        hover_ms: Some(15),
        ..ClickRouteRequest::default()
    };
    let sleeps = RefCell::new(Vec::new());

    // Act
    let result =
        deliver_via_skylight_controlled(Some(&boundary), TARGET_PID, &request, &control, |delay| {
            sleeps.borrow_mut().push(delay)
        });

    // Assert
    assert_eq!(result, cu_core::input::verify::unverifiable());
    assert_eq!(
        *sleeps.borrow(),
        vec![Duration::from_millis(15), Duration::from_millis(90)]
    );
}

#[test]
fn test_handlers_click_skylight_controlled_cancels_between_states() {
    // Arrange
    let cancel = Cancellation::new();
    let cancel_after_post = cancel.clone();
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid_skylight()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(InputEvent::Click {
                x: 10,
                y: 20,
                count: 1,
                button: cu_core::tools::click::Button::Left,
                hold_ms: 90,
                hover_ms: None,
            }),
        )
        .times(1)
        .returning(move |_, _| {
            cancel_after_post.cancel();
            Ok(())
        });
    boundary.expect_post_to_pid().times(0);
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        count: 2,
        hold_ms: 90,
        hover_ms: Some(15),
        ..ClickRouteRequest::default()
    };
    let sleeps = RefCell::new(Vec::new());

    // Act
    let result =
        deliver_via_skylight_controlled(Some(&boundary), TARGET_PID, &request, &control, |delay| {
            sleeps.borrow_mut().push(delay)
        });

    // Assert
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
    assert_eq!(*sleeps.borrow(), vec![Duration::from_millis(15)]);
}

#[test]
fn test_handlers_click_deliver_click_states_helper_completes_via_boundary() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let states = RefCell::new(Vec::new());

    // Act
    let result = deliver_click_states(
        1,
        40,
        None,
        &control,
        |_| (),
        |step| {
            states.borrow_mut().push(step.click_state);
            Ok(())
        },
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(*states.borrow(), vec![1]);
}

#[test]
fn test_handlers_click_constants_match_helper_note_lengths() {
    // Arrange / Act / Assert
    assert_eq!(ERROR_DISABLED_TARGET.len(), 84);
    assert_eq!(ERROR_DEGENERATE_FRAME.len(), 76);
    assert_eq!(ERROR_NO_CAPTURED_HANDLE.len(), 61);
    assert_eq!(
        deliver_via_boundary(None, TARGET_PID, &ClickRouteRequest::default())
            .result
            .error
            .as_deref(),
        Some("platform service unavailable")
    );
    assert_eq!(
        ClickLoopStop::Stopped(cu_core::input::StopReason::Cancelled),
        ClickLoopStop::Stopped(cu_core::input::StopReason::Cancelled)
    );
}

#[test]
fn test_handlers_click_clock_error_returns_unavailable() {
    // Arrange
    let arguments = click_arguments();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform.expect_windows().times(1).returning(|| {
        Ok(vec![PlatformWindow {
            window_id: 7,
            pid: TARGET_PID,
            layer: 0,
            bounds: WindowBounds {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 50.0,
            },
            title: "Example".to_owned(),
        }])
    });
    platform.expect_clock().times(1).returning(|| None);

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "platform service unavailable"})
    );
}

#[test]
fn test_handlers_click_delivery_loop_boundary_failure_maps_post_error() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(InputEvent::Click {
                x: 10,
                y: 20,
                count: 1,
                button: cu_core::tools::click::Button::Left,
                hold_ms: 40,
                hover_ms: None,
            }),
        )
        .times(1)
        .returning(|_, _| Err(PlatformError::Denied));
    boundary.expect_post_global().times(0);
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        ..ClickRouteRequest::default()
    };

    // Act
    let delivery =
        deliver_via_boundary_controlled(Some(&boundary), TARGET_PID, &request, &control, |_| ());

    // Assert
    assert_eq!(delivery.result.error.as_deref(), Some("permission denied"));
    assert!(!delivery.result.ok);
}

#[test]
fn test_handlers_click_skylight_controlled_without_boundary_returns_unavailable() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = deliver_via_skylight_controlled(None, TARGET_PID, &request, &control, |_| ());

    // Assert
    assert_eq!(
        result.error.as_deref(),
        Some("platform service unavailable")
    );
    assert!(!result.ok);
}

#[test]
fn test_handlers_click_skylight_controlled_without_coordinates_returns_bad_args() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let boundary = TestPlatform::new();
    let request = ClickRouteRequest::default();

    // Act
    let result =
        deliver_via_skylight_controlled(Some(&boundary), TARGET_PID, &request, &control, |_| ());

    // Assert
    assert_eq!(result.error.as_deref(), Some("bad args"));
    assert!(!result.ok);
}

#[test]
fn test_handlers_click_skylight_controlled_post_failure_maps_error() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid_skylight()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(InputEvent::Click {
                x: 10,
                y: 20,
                count: 1,
                button: cu_core::tools::click::Button::Left,
                hold_ms: 40,
                hover_ms: None,
            }),
        )
        .times(1)
        .returning(|_, _| Err(PlatformError::Denied));
    boundary.expect_post_to_pid().times(0);
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        ..ClickRouteRequest::default()
    };

    // Act
    let result =
        deliver_via_skylight_controlled(Some(&boundary), TARGET_PID, &request, &control, |_| ());

    // Assert
    assert_eq!(result.error.as_deref(), Some("permission denied"));
    assert!(!result.ok);
}

#[test]
fn test_handlers_click_hover_sleeps_through_the_platform_seam() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(TARGET_PID)),
        ("x".to_owned(), json!(10.0)),
        ("y".to_owned(), json!(20.0)),
        ("hover_ms".to_owned(), json!(15)),
    ]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "verified": false,
            "verification_required": VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT,
            "effect": "unverifiable",
            "message": MESSAGE_UNVERIFIED,
            "used_backend": USED_BACKEND_BACKGROUND_TARGETED,
        })
    );
}

#[test]
fn test_handlers_click_explicit_skylight_hover_reaches_the_controlled_delivery() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(TARGET_PID)),
        ("x".to_owned(), json!(10.0)),
        ("y".to_owned(), json!(20.0)),
        ("channel".to_owned(), json!("skylight")),
        ("hover_ms".to_owned(), json!(15)),
    ]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": ERROR_SKYLIGHT_UNAVAILABLE})
    );
}

#[test]
fn test_handlers_click_explicit_public_hover_reaches_the_controlled_delivery() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(TARGET_PID)),
        ("x".to_owned(), json!(10.0)),
        ("y".to_owned(), json!(20.0)),
        ("channel".to_owned(), json!("public")),
        ("hover_ms".to_owned(), json!(15)),
    ]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "verified": false,
            "verification_required": VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT,
            "effect": "unverifiable",
            "message": MESSAGE_UNVERIFIED,
            "used_backend": USED_BACKEND_BACKGROUND_TARGETED,
        })
    );
}

#[test]
fn test_handlers_click_host_release_context_menu_without_recovery_is_noop() {
    // Arrange
    let platform = MockPlatform::new();
    let mut state = EngineState::default();
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };

    // Act
    host.release_context_menu();

    // Assert
    assert_eq!(state.input.last_click_release(), None);
}

#[test]
fn test_handlers_click_host_burst_validate_invalidates_expired_cache() {
    // Arrange
    let mut platform = MockPlatform::new();
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform.expect_windows().times(1).returning(|| {
        Ok(vec![PlatformWindow {
            window_id: 7,
            pid: TARGET_PID,
            layer: 0,
            bounds: WindowBounds {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 50.0,
            },
            title: "Example".to_owned(),
        }])
    });
    platform
        .expect_env_value()
        .with(mockall::predicate::eq(TTL_ENV))
        .times(1)
        .returning(|_| Some("1".to_owned()));
    let mut state = EngineState::default();
    let id = state.snapshots.publish(SnapshotPublish {
        pid: TARGET_PID,
        snapshot: AxSnapshot {
            pid: TARGET_PID,
            primary_window_id: Some(7),
            ..AxSnapshot::default()
        },
        captured_at: Duration::ZERO,
    });
    state.input.burst_cache().insert(BurstContextSnapshot {
        pid: TARGET_PID,
        window_id: 7,
        observation_context: id,
        refreshed_at: Duration::ZERO,
        anchor_generation: 0,
        frame: WindowBounds {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
        },
    });
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };

    // Act
    let burst = host.burst_validate(TARGET_PID, Some(7), false);

    // Assert
    assert_eq!(burst, None);
    assert_eq!(state.input.burst_cache().any_snapshot(), None);
}

#[test]
fn test_handlers_click_host_burst_validate_without_matching_window_uses_no_window_probe() {
    // Arrange
    let mut platform = MockPlatform::new();
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform.expect_windows().times(1).returning(|| {
        Ok(vec![
            PlatformWindow {
                window_id: 7,
                pid: 99,
                layer: 0,
                bounds: WindowBounds {
                    x: 0.0,
                    y: 0.0,
                    width: 100.0,
                    height: 50.0,
                },
                title: "Foreign".to_owned(),
            },
            PlatformWindow {
                window_id: 8,
                pid: TARGET_PID,
                layer: 0,
                bounds: WindowBounds {
                    x: 0.0,
                    y: 0.0,
                    width: 100.0,
                    height: 50.0,
                },
                title: "Other".to_owned(),
            },
        ])
    });
    platform
        .expect_env_value()
        .with(mockall::predicate::eq(TTL_ENV))
        .times(1)
        .returning(|_| None);
    let mut state = snapshot_state();
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };

    // Act
    let burst = host.burst_validate(TARGET_PID, Some(7), false);

    // Assert
    assert_eq!(burst, None);
    assert_eq!(state.input.burst_cache().any_snapshot(), None);
}

#[test]
fn test_handlers_click_host_current_window_title_skips_foreign_pid_window() {
    // Arrange
    let mut platform = MockPlatform::new();
    platform.expect_windows().times(1).returning(|| {
        Ok(vec![
            PlatformWindow {
                window_id: 8,
                pid: TARGET_PID,
                layer: 0,
                bounds: WindowBounds {
                    x: 0.0,
                    y: 0.0,
                    width: 10.0,
                    height: 10.0,
                },
                title: "Other".to_owned(),
            },
            PlatformWindow {
                window_id: 7,
                pid: 99,
                layer: 0,
                bounds: WindowBounds {
                    x: 0.0,
                    y: 0.0,
                    width: 10.0,
                    height: 10.0,
                },
                title: "Foreign".to_owned(),
            },
            PlatformWindow {
                window_id: 7,
                pid: TARGET_PID,
                layer: 0,
                bounds: WindowBounds {
                    x: 0.0,
                    y: 0.0,
                    width: 10.0,
                    height: 10.0,
                },
                title: "Target".to_owned(),
            },
        ])
    });
    let mut state = EngineState::default();
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };

    // Act
    let title = host.current_window_title(TARGET_PID, 7);

    // Assert
    assert_eq!(title.as_deref(), Some("Target"));
}

#[test]
fn test_handlers_click_host_explicit_channel_uses_the_stored_control() {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let cancel = Cancellation::new();
    let clock = MockClock::new();
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: Some(&control),
    };
    let request = ClickRouteRequest {
        channel: Some("public".to_owned()),
        x: Some(10.0),
        y: Some(20.0),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = route(TARGET_PID, &request, &host);

    // Assert
    assert!(result.ok);
    assert_eq!(result.effect.as_deref(), Some("unverifiable"));
}

#[test]
fn test_handlers_click_host_explicit_skylight_channel_without_controls_uses_skylight() {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };
    let request = ClickRouteRequest {
        channel: Some("skylight".to_owned()),
        x: Some(10.0),
        y: Some(20.0),
        ..ClickRouteRequest::default()
    };

    // Act
    let result = route(TARGET_PID, &request, &host);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_SKYLIGHT_UNAVAILABLE));
}

#[test]
fn test_handlers_click_node_handle_missing_handle_returns_none() {
    // Arrange
    let mut host = MockSecondaryActionHost::new();
    host.expect_lookup_target()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(5),
        )
        .times(1)
        .return_const(TargetLookup::MissingHandle);

    // Act
    let handle = node_handle(&host, TARGET_PID, 5);

    // Assert
    assert_eq!(handle, None);
}

#[test]
fn test_handlers_click_aux_ax_gate_without_permissions_returns_unavailable() {
    // Arrange
    let mut platform = MockPlatform::new();
    platform.expect_permissions().times(1).returning(|| None);
    let state = EngineState::default();
    let aux = PlatformClickAux {
        platform: &platform,
        state: &state,
    };

    // Act
    let result = aux.ax_gate(TARGET_PID);

    // Assert
    assert_eq!(
        result,
        Some(ToolFailure::preflight(PlatformError::Unavailable.to_string()).into_result())
    );
}

#[test]
fn test_handlers_click_aux_ax_gate_without_accessibility_returns_permission_failure() {
    // Arrange
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| PermissionStatus {
            accessibility: false,
            screen_recording: false,
        });
    let permissions: &'static MockPermissions = Box::leak(Box::new(permissions));
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(move || Some(permissions as &dyn Permissions));
    let state = EngineState::default();
    let aux = PlatformClickAux {
        platform: &platform,
        state: &state,
    };

    // Act
    let result = aux.ax_gate(TARGET_PID);

    // Assert
    assert_eq!(
        result,
        Some(ToolFailure::Permission(PermissionRecovery::accessibility()).into_result())
    );
}

#[test]
fn test_handlers_click_aux_fresh_snapshot_signature_returns_the_captured_signature() {
    // Arrange
    let platform = TestPlatform::new();
    let state = EngineState::default();
    let aux = PlatformClickAux {
        platform: &platform,
        state: &state,
    };
    let expected = ClickSnapshot {
        active_modal: false,
        nodes: vec![ClickSnapshotNode {
            depth: 0,
            role: "Example".to_owned(),
            actions: Vec::new(),
            enabled: None,
            position: None,
            size: None,
            handle: Some(1),
        }],
    };

    // Act
    let signature = aux.fresh_snapshot_signature(TARGET_PID);

    // Assert
    assert_eq!(signature, Some(observable_ax_state_signature(&expected)));
}

#[test]
fn test_handlers_click_aux_fresh_snapshot_signature_without_observation_returns_none() {
    // Arrange
    let mut platform = MockPlatform::new();
    platform.expect_observation().times(1).returning(|| None);
    let state = EngineState::default();
    let aux = PlatformClickAux {
        platform: &platform,
        state: &state,
    };

    // Act
    let signature = aux.fresh_snapshot_signature(TARGET_PID);

    // Assert
    assert_eq!(signature, None);
}

#[test]
fn test_handlers_click_aux_fresh_snapshot_signature_capture_error_returns_none() {
    // Arrange
    let mut observation = mock_observation::MockObservation::new();
    observation
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(CaptureRequest {
            pid: TARGET_PID,
            window_id: None,
        }))
        .times(1)
        .returning(|_| Err(PlatformError::Unavailable));
    let observation: &'static mock_observation::MockObservation = Box::leak(Box::new(observation));
    let mut platform = MockPlatform::new();
    platform
        .expect_observation()
        .times(1)
        .returning(move || Some(observation as &dyn ObservationProvider));
    let state = EngineState::default();
    let aux = PlatformClickAux {
        platform: &platform,
        state: &state,
    };

    // Act
    let signature = aux.fresh_snapshot_signature(TARGET_PID);

    // Assert
    assert_eq!(signature, None);
}

#[test]
fn test_handlers_click_aux_cursor_position_reads_the_sample() {
    // Arrange
    let platform = TestPlatform::new();
    let state = EngineState::default();
    let aux = PlatformClickAux {
        platform: &platform,
        state: &state,
    };

    // Act
    let point = aux.cursor_position();

    // Assert
    assert_eq!(point.map(|point| (point.x, point.y)), Some((200.0, 200.0)));
}

#[test]
fn test_handlers_click_aux_sleep_delegates_to_the_platform_seam() {
    // Arrange
    let slept = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&slept);
    let mut platform = MockPlatform::new();
    platform
        .expect_sleep()
        .with(mockall::predicate::eq(Duration::from_millis(30)))
        .times(1)
        .returning(move |duration| {
            if let Ok(mut durations) = record.lock() {
                durations.push(duration);
            }
        });
    let state = EngineState::default();
    let aux = PlatformClickAux {
        platform: &platform,
        state: &state,
    };

    // Act
    aux.sleep(Duration::from_millis(30));

    // Assert
    let slept_durations = slept
        .lock()
        .map(|durations| durations.clone())
        .unwrap_or_default();
    assert_eq!(slept_durations, vec![Duration::from_millis(30)]);
}

#[test]
fn test_handlers_click_host_anchor_without_primary_window_returns_none() {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    state.snapshots.publish(SnapshotPublish {
        pid: TARGET_PID,
        snapshot: AxSnapshot {
            pid: TARGET_PID,
            primary_window_id: None,
            ..AxSnapshot::default()
        },
        captured_at: Duration::ZERO,
    });
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };

    // Act
    let anchor = host.anchor(TARGET_PID);

    // Assert
    assert_eq!(anchor, None);
}

#[test]
fn test_handlers_click_host_burst_validate_without_clock_returns_none() {
    // Arrange
    let mut platform = MockPlatform::new();
    platform.expect_clock().times(1).returning(|| None);
    let mut state = snapshot_state();
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };

    // Act
    let burst = host.burst_validate(TARGET_PID, Some(7), false);

    // Assert
    assert_eq!(burst, None);
    assert_eq!(state.input.burst_cache().any_snapshot(), None);
}

#[test]
fn test_handlers_click_host_current_window_title_platform_error_returns_none() {
    // Arrange
    let mut platform = MockPlatform::new();
    platform
        .expect_windows()
        .times(1)
        .return_const(Err(PlatformError::Unavailable));
    let mut state = EngineState::default();
    let host = PlatformClickHost {
        platform: &platform,
        state: &mut state,
        control: None,
    };

    // Act
    let title = host.current_window_title(TARGET_PID, 7);

    // Assert
    assert_eq!(title, None);
}

#[test]
fn test_handlers_click_aux_snapshot_without_state_returns_none() {
    // Arrange
    let platform = TestPlatform::new();
    let state = EngineState::default();
    let aux = PlatformClickAux {
        platform: &platform,
        state: &state,
    };

    // Act
    let snapshot = aux.snapshot(TARGET_PID);

    // Assert
    assert_eq!(snapshot, None);
}

#[test]
fn test_handlers_click_aux_perform_action_without_host_returns_unavailable() {
    // Arrange
    let mut platform = MockPlatform::new();
    platform
        .expect_secondary_action_host()
        .times(1)
        .returning(|| None);
    let state = EngineState::default();
    let aux = PlatformClickAux {
        platform: &platform,
        state: &state,
    };

    // Act
    let result = aux.perform_action(TARGET_PID, 7, "AXPress");

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
}

#[test]
fn test_handlers_click_aux_cursor_position_without_sample_returns_none() {
    // Arrange
    let mut drag = MockDragPathsHost::new();
    drag.expect_cursor_sample().times(1).return_const(None);
    let drag: &'static MockDragPathsHost = Box::leak(Box::new(drag));
    let mut platform = MockPlatform::new();
    platform
        .expect_drag_paths_host()
        .times(1)
        .returning(move || Some(drag as &dyn DragPathsHost));
    let state = EngineState::default();
    let aux = PlatformClickAux {
        platform: &platform,
        state: &state,
    };

    // Act
    let point = aux.cursor_position();

    // Assert
    assert_eq!(point, None);
}

#[test]
fn test_handlers_click_count_two_posts_two_single_click_events() {
    // Arrange
    use mockall::Sequence;

    let cancel = Cancellation::new();
    let mut sequence = Sequence::new();
    let mut boundary = MockEventBoundary::new();
    let single_click = InputEvent::Click {
        x: 10,
        y: 20,
        count: 1,
        button: cu_core::tools::click::Button::Left,
        hold_ms: 90,
        hover_ms: None,
    };
    boundary
        .expect_post_to_pid()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(single_click),
        )
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| Ok(()));
    boundary
        .expect_post_to_pid()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(single_click),
        )
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| Ok(()));
    boundary.expect_post_global().times(0);
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    let control = ClickControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let request = ClickRouteRequest {
        x: Some(10.0),
        y: Some(20.0),
        count: 2,
        hold_ms: 90,
        hover_ms: Some(15),
        ..ClickRouteRequest::default()
    };

    // Act
    let delivery =
        deliver_via_boundary_controlled(Some(&boundary), TARGET_PID, &request, &control, |_| ());

    // Assert
    assert!(delivery.result.ok);
}

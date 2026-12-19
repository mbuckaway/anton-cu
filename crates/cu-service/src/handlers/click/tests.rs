// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the click handler at the engine edge.

use std::time::Duration;

use cu_core::clock::Clock;
use cu_core::input::click::{
    ClickRouteHost, ClickRouteRequest, ERROR_INVALID_CHANNEL, MESSAGE_UNVERIFIED,
    USED_BACKEND_BACKGROUND_TARGETED, VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT, route,
};
use cu_core::observation::binding::STALE_BINDING_ERROR;
use cu_core::observation::snapshot::store::SnapshotPublish;
use cu_core::observation::snapshot::{AxNode, AxSnapshot};
use cu_core::platform::{
    AppEntry, AppId, AppLabel, EventBoundary, InputEvent, MockEventBoundary, Permissions,
    PlatformError, PlatformWindow, ProcessAndWindows, SupplementalWindow,
};
use cu_core::test_platform::TestPlatform;
use serde_json::{Map, json};

use super::{
    ERROR_SKYLIGHT_UNAVAILABLE, PlatformClickHost, deliver_via_boundary, deliver_via_skylight,
    handle,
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
            fn permissions<'a>(&'a self) -> Option<&'a dyn Permissions>;
            fn clock<'a>(&'a self) -> Option<&'a dyn Clock>;
            fn event_boundary<'a>(&'a self) -> Option<&'a dyn EventBoundary>;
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
    };

    // Act
    host.release_public_click(TARGET_PID);
    host.release_context_menu();
    host.drop_cached_ax_element(TARGET_PID);
    let menu = host.menu_command(TARGET_PID);
    let indexed = host.indexed_ax_press(TARGET_PID);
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

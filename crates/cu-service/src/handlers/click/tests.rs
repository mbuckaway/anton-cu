// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the click handler at the engine edge.

use cu_core::input::click::{ClickRouteHost, ClickRouteRequest, ERROR_INVALID_CHANNEL, route};
use cu_core::platform::{EventBoundary, InputEvent, MockEventBoundary, PlatformError};
use cu_core::test_platform::TestPlatform;
use serde_json::{Map, json};

use super::{PlatformClickHost, deliver_via_boundary, handle};
use crate::handlers::{EngineState, dispatch};

const TARGET_PID: i32 = 42;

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
    let value = handle(&platform, &arguments);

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
    let value = handle(&platform, &arguments);

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "bad args"}));
}

#[test]
fn test_handlers_click_without_permissions_returns_unavailable() {
    // Arrange
    let arguments = click_arguments();
    let platform = cu_core::platform::MockProcessAndWindows::new();

    // Act
    let value = handle(&platform, &arguments);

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
    let value = handle(&platform, &arguments);

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "no target app"}));
}

#[test]
fn test_handlers_click_success_returns_the_unverifiable_envelope() {
    // Arrange
    let arguments = click_arguments();
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "verified": false,
            "verification_required": "screenshot",
            "effect": "unverifiable",
        })
    );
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
            "verification_required": "screenshot",
            "effect": "unverifiable",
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
    let value = handle(&platform, &arguments);

    // Assert
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["effect"], json!("unverifiable"));
    assert_eq!(value["verified"], json!(false));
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
        ..ClickRouteRequest::default()
    };
    let mut boundary = MockEventBoundary::new();
    boundary
        .expect_post_to_pid()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(InputEvent::Click { x: 10, y: 21 }),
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
            mockall::predicate::eq(InputEvent::Click { x: 10, y: 20 }),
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
fn test_handlers_click_host_current_window_title_returns_none() {
    // Arrange
    let platform = TestPlatform::new();
    let host = PlatformClickHost {
        platform: &platform,
    };

    // Act
    let title = host.current_window_title(TARGET_PID, 7);

    // Assert
    assert_eq!(title, None);
}

#[test]
fn test_handlers_click_host_release_methods_are_no_ops() {
    // Arrange
    let platform = TestPlatform::new();
    let host = PlatformClickHost {
        platform: &platform,
    };

    // Act
    host.release_public_click(TARGET_PID);
    host.release_context_menu();
    host.drop_cached_ax_element(TARGET_PID);
    let menu = host.menu_command(TARGET_PID);
    let indexed = host.indexed_ax_press(TARGET_PID);
    let anchor = host.anchor(TARGET_PID);
    let burst = host.burst_validate(TARGET_PID, None, false);

    // Assert
    assert_eq!((menu, indexed, anchor, burst), (None, None, None, None));
}

#[test]
fn test_handlers_click_host_explicit_channel_uses_the_boundary() {
    // Arrange
    let platform = TestPlatform::new();
    let host = PlatformClickHost {
        platform: &platform,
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
    let host = PlatformClickHost {
        platform: &platform,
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

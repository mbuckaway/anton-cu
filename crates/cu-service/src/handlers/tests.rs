// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the pseudo-tool dispatch at the handler edge.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use cu_core::clock::{Clock, MockClock};
use cu_core::platform::{
    AppEntry, AppId, AppLabel, MockProcessAndWindows, ObservationProvider, Permissions,
    PlatformError, PlatformWindow, ProcessAndWindows, SupplementalWindow, WindowBounds,
};
use cu_core::record::{ConsentDecision, RECORDINGS_DIR};
use cu_core::test_platform::TestPlatform;
use cu_core::tools::registry::{self, ToolTag};
use cu_core::tools::system_state::{
    FocusState, FrontmostState, SubscriptionOwner, SystemStateError, SystemStateNotification,
    SystemStateSnapshot, SystemStateTarget,
};
use serde_json::{Map, json};

use crate::dispatch::METHODS;
use cu_service::admin::{PreviewState, PreviewStore};

use super::{
    EngineState, HandlerPlatform, SharedSystemStateRegistry, dispatch, dispatch_for_owner,
    pseudo_tool_reply,
};

/// A deterministic provider shared by the capability mocks.
static TEST_PLATFORM: TestPlatform = TestPlatform;

fn clock_sequence(values: Vec<Duration>) -> impl FnMut() -> Duration {
    let mut values: VecDeque<Duration> = values.into();
    move || values.pop_front().unwrap_or(Duration::MAX)
}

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
            fn sleep(&self, duration: Duration);
        }
    }
}

use mock_platform::MockPlatform;

fn observation_only_platform() -> MockPlatform {
    let mut platform = MockPlatform::new();
    platform
        .expect_observation()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn ObservationProvider));
    platform
}

fn observation_permissions_platform() -> MockPlatform {
    let mut platform = observation_only_platform();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
}

#[test]
fn test_handlers_pseudo_tool_reply_open_returns_one_ok_reply() {
    // Arrange
    let tool = control_panel_literal_open();

    // Act
    let reply = pseudo_tool_reply(tool);

    // Assert
    assert_eq!(reply, Some(cu_core::tools::control_panel::OK_REPLY));
}

#[test]
fn test_handlers_pseudo_tool_reply_open_bu_returns_one_ok_reply() {
    // Arrange
    let tool = control_panel_literal_open_bu();

    // Act
    let reply = pseudo_tool_reply(tool);

    // Assert
    assert_eq!(reply, Some(cu_core::tools::control_panel::OK_REPLY));
}

#[test]
fn test_handlers_pseudo_tool_reply_rejects_other_bytes_before_json_parsing() {
    // Arrange
    let other = b"{\"tool\":\"list_apps\"}";

    // Act
    let reply = pseudo_tool_reply(other);

    // Assert
    assert_eq!(reply, None);
}

#[test]
fn test_handlers_pseudo_tools_stay_outside_the_method_names() {
    // Arrange
    let open = "control_panel.open";
    let open_bu = "control_panel.open_bu";

    // Act
    let contained = (METHODS.contains(&open), METHODS.contains(&open_bu));

    // Assert
    assert_eq!(contained, (false, false));
}

#[test]
fn test_handlers_dispatch_pseudo_tool_returns_the_ok_value() {
    // Arrange
    let arguments = Map::new();

    // Act
    let result = dispatch(
        "control_panel.open",
        &arguments,
        &MockProcessAndWindows::new(),
        &mut EngineState::default(),
    );

    // Assert
    assert_eq!(result, Some(json!({"ok": true})));
}

/// Return the dispatch error expected for `debug_tap` in this feature state.
fn expected_debug_tap_dispatch_error() -> &'static str {
    if cu_core::tools::debug_tap::available() {
        "pid or app required"
    } else {
        "unknown tool: debug_tap"
    }
}

#[test]
fn test_handlers_dispatch_debug_tap_returns_the_feature_state_refusal() {
    // Arrange
    let arguments = Map::new();

    // Act
    let result = dispatch(
        "debug_tap",
        &arguments,
        &MockProcessAndWindows::new(),
        &mut EngineState::default(),
    );

    // Assert
    assert_eq!(
        result,
        Some(json!({"ok": false, "error": expected_debug_tap_dispatch_error()}))
    );
}

#[test]
fn test_handlers_dispatch_bogus_tool_returns_unknown_tool_failure() {
    // Arrange
    let arguments = Map::new();

    // Act
    let result = dispatch(
        "bogus",
        &arguments,
        &MockProcessAndWindows::new(),
        &mut EngineState::default(),
    );

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "error": "unknown tool: bogus",
        }))
    );
}

#[test]
fn test_handlers_dispatch_follows_registry_tag_order() {
    // Arrange
    let names: Vec<&str> = ToolTag::ALL.iter().map(|tag| tag.name()).collect();

    // Act
    let handled: Vec<bool> = ToolTag::ALL
        .iter()
        .map(|tag| {
            dispatch(
                tag.name(),
                &Map::new(),
                &TestPlatform::new(),
                &mut EngineState::default(),
            )
            .is_some()
        })
        .collect();

    // Assert
    assert_eq!(names, registry::TAG_ORDER.to_vec());
    assert_eq!(
        handled,
        vec![
            true, true, true, true, true, true, true, true, true, true, true, true, true, true,
            true, true, true, true, true, true, true,
        ]
    );
}

#[test]
fn test_handlers_dispatch_list_apps_delegates_to_the_tool_handler() {
    // Arrange
    let arguments = Map::from_iter([("running_only".to_owned(), json!("yes"))]);

    // Act
    let result = dispatch(
        "list_apps",
        &arguments,
        &MockProcessAndWindows::new(),
        &mut EngineState::default(),
    );

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "apps": [],
            "error": "bad args: running_only must be a boolean",
        }))
    );
}

#[test]
fn test_handlers_dispatch_list_windows_returns_the_window_list() {
    // Arrange
    let arguments = Map::new();
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(1).returning(|| {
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
            title: "Main".to_owned(),
        }])
    });
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| {
            Some(AppLabel {
                bundle_id: Some("com.example.ada".to_owned()),
                name: Some("Ada".to_owned()),
            })
        });
    apps.expect_supplemental_windows().never();

    // Act
    let result = dispatch(
        "list_windows",
        &arguments,
        &apps,
        &mut EngineState::default(),
    );

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": true,
            "windows": [{
                "app": "com.example.ada",
                "pid": 42,
                "window_id": 7,
                "title": "Main",
            }],
            "error": null,
        }))
    );
}

#[test]
fn test_handlers_dispatch_list_windows_bad_args_returns_the_pinned_error() {
    // Arrange
    let arguments = Map::from_iter([("pid".to_owned(), json!("not-int"))]);
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().never();

    // Act
    let result = dispatch(
        "list_windows",
        &arguments,
        &apps,
        &mut EngineState::default(),
    );

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "windows": [],
            "error": "invalid window listing arguments",
        }))
    );
}

#[test]
fn test_handlers_dispatch_get_window_success_and_stale() {
    // Arrange
    let success_args = Map::from_iter([("window_id".to_owned(), json!(7))]);
    let stale_args = Map::from_iter([("window_id".to_owned(), json!(8))]);
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(2).returning(|| {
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
            title: "Main".to_owned(),
        }])
    });
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| {
            Some(AppLabel {
                bundle_id: Some("com.example.ada".to_owned()),
                name: Some("Ada".to_owned()),
            })
        });

    // Act
    let success = dispatch(
        "get_window",
        &success_args,
        &apps,
        &mut EngineState::default(),
    );
    let stale = dispatch(
        "get_window",
        &stale_args,
        &apps,
        &mut EngineState::default(),
    );

    // Assert
    assert_eq!(
        success,
        Some(json!({
            "ok": true,
            "window": {
                "app": "com.example.ada",
                "pid": 42,
                "window_id": 7,
                "title": "Main",
            },
        }))
    );
    assert_eq!(
        stale,
        Some(json!({
            "ok": false,
            "error": "window_id 8 is no longer available for this app — call list_windows again",
            "error_code": "stale_window",
        }))
    );
}

#[test]
fn test_handlers_dispatch_get_window_missing_window_id_returns_the_40_byte_error() {
    // Arrange
    let arguments = Map::new();
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().never();

    // Act
    let result = dispatch("get_window", &arguments, &apps, &mut EngineState::default());

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "error": "get_window requires a non-zero window_id",
        }))
    );
}

#[test]
fn test_handlers_dispatch_launch_app_returns_the_success_envelope() {
    // Arrange
    let arguments = Map::from_iter([("app".to_owned(), json!("Safari"))]);
    let mut platform = MockPlatform::new();
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform
        .expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    platform
        .expect_launch_app()
        .with(
            mockall::predicate::eq("Safari"),
            mockall::predicate::eq(std::time::Duration::from_secs(2)),
        )
        .times(1)
        .returning(|_, _| Ok(Some(42)));
    platform
        .expect_frontmost_pid()
        .times(2)
        .returning(|| Some(42));

    // Act
    let result = dispatch(
        "launch_app",
        &arguments,
        &platform,
        &mut EngineState::default(),
    );

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": true,
            "message": "launched Safari",
            "used_backend": "launch_services",
            "foreground_changed": false,
        }))
    );
}

#[test]
fn test_handlers_dispatch_launch_app_wait_uses_injected_clock_and_sleep() {
    // Arrange
    let arguments = Map::from_iter([
        ("app".to_owned(), json!("Safari")),
        ("wait_for_window".to_owned(), json!(true)),
        ("timeout_ms".to_owned(), json!(1)),
    ]);
    let mut clock = MockClock::new();
    clock.expect_now().times(3).returning(clock_sequence(vec![
        Duration::from_millis(0),
        Duration::from_millis(0),
        Duration::from_millis(1),
    ]));
    let clock: &'static MockClock = Box::leak(Box::new(clock));
    let mut platform = MockPlatform::new();
    platform
        .expect_clock()
        .times(1)
        .returning(move || Some(clock as &dyn Clock));
    platform
        .expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    platform
        .expect_launch_app()
        .with(
            mockall::predicate::eq("Safari"),
            mockall::predicate::eq(Duration::from_secs(2)),
        )
        .times(1)
        .returning(|_, _| Ok(Some(42)));
    platform
        .expect_frontmost_pid()
        .times(2)
        .returning(|| Some(42));
    platform
        .expect_windows()
        .times(2)
        .returning(|| Ok(Vec::new()));
    platform
        .expect_sleep()
        .with(mockall::predicate::eq(Duration::from_millis(1)))
        .times(1)
        .returning(|_| ());

    // Act
    let result = dispatch(
        "launch_app",
        &arguments,
        &platform,
        &mut EngineState::default(),
    );

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": true,
            "message": "launched Safari",
            "used_backend": "launch_services",
            "foreground_changed": false,
            "window_ready": false,
            "reused_existing": false,
        }))
    );
}

#[test]
fn test_handlers_default_platform_sleep_is_a_noop() {
    let platform = TestPlatform::new();

    HandlerPlatform::sleep(&platform, Duration::from_millis(7));

    assert_eq!(
        platform.clock().map(|clock| clock.now()),
        Some(Duration::from_millis(500))
    );
}

#[test]
fn test_handlers_mac_platform_sleep_delegates_to_apps_seam() {
    let home = std::env::temp_dir();
    let apps = cu_macos::apps::MacApps::new(home.clone());

    HandlerPlatform::sleep(&apps, Duration::ZERO);

    assert_eq!(apps.home(), home.as_path());
}

#[test]
fn test_handlers_platform_default_permission_runtime_is_none() {
    // Arrange
    let platform = TestPlatform::new();

    // Act
    let runtime = HandlerPlatform::permission_runtime(&platform);

    // Assert
    assert_eq!(runtime.map(std::ptr::from_ref), None);
}

#[test]
fn test_handlers_mac_platform_permission_runtime_returns_the_app_runtime() {
    // Arrange
    let apps = cu_macos::apps::MacApps::new(std::env::temp_dir());

    // Act
    let runtime = HandlerPlatform::permission_runtime(&apps).map(std::ptr::from_ref);
    let expected = std::ptr::from_ref(apps.permission_runtime());

    // Assert
    assert_eq!(runtime, Some(expected));
}

#[test]
fn test_handlers_dispatch_launch_app_missing_app_returns_requires_app() {
    // Arrange
    let arguments = Map::new();
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps().never();
    apps.expect_launch_app().never();

    // Act
    let result = dispatch("launch_app", &arguments, &apps, &mut EngineState::default());

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "error": "launch_app requires app",
        }))
    );
}

#[test]
fn test_handlers_dispatch_activate_window_success_keeps_the_window_binding() {
    // Arrange
    let arguments = Map::from_iter([
        ("window_id".to_owned(), json!(7)),
        ("pid".to_owned(), json!(42)),
    ]);
    let platform = TestPlatform::new();
    let mut state = EngineState::default();

    // Act
    let result = dispatch("activate_window", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": true,
            "used_backend": "foreground_targeted",
            "verified": true,
            "foreground_changed": false,
            "window_id": 7,
        }))
    );
    assert_eq!(
        state
            .bindings
            .keyboard(42)
            .map(|window| (window.pid, window.window_id)),
        Some((42, 7))
    );
    assert_eq!(
        state
            .bindings
            .activation(42)
            .map(|window| (window.pid, window.window_id)),
        Some((42, 7))
    );
}

#[test]
fn test_handlers_dispatch_activate_window_bad_args_returns_bad_args() {
    // Arrange
    let arguments = Map::from_iter([("window_id".to_owned(), json!("7"))]);
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().never();

    // Act
    let result = dispatch(
        "activate_window",
        &arguments,
        &apps,
        &mut EngineState::default(),
    );

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "error": "bad args",
        }))
    );
}

#[test]
fn test_handlers_dispatch_get_app_state_publishes_snapshot_and_renders_text() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("mode".to_owned(), json!("ax")),
    ]);
    let platform = TestPlatform::new();
    let mut state = EngineState::default();

    // Act
    let result = dispatch("get_app_state", &arguments, &platform, &mut state);

    // Assert
    let value = result.unwrap_or_default();
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["pid"], json!(42));
    assert_eq!(value["app_bundle"], json!("com.example.app"));
    assert_eq!(value["node_count"], json!(1));
    assert_eq!(value["has_more"], json!(false));
    assert!(
        value["tree_text"]
            .as_str()
            .is_some_and(|text| text.starts_with("# com.example.app App State"))
    );
    assert_eq!(
        value["snapshot_id"].as_str().map(cu_core::uds::is_uuid),
        Some(true)
    );
    assert_eq!(
        state
            .snapshots
            .entry(42)
            .and_then(|entry| entry.id)
            .as_deref(),
        value["snapshot_id"].as_str()
    );
}

#[test]
fn test_handlers_dispatch_get_app_state_bad_mode_returns_143_byte_error() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("mode".to_owned(), json!("x")),
    ]);
    let platform = TestPlatform::new();
    let mut state = EngineState::default();

    // Act
    let result = dispatch("get_app_state", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result.map(|value| value["error"].clone()),
        Some(json!(
            "invalid observation arguments; mode must be full, image, or ax; view must be compact or interactive; screenshot_detail must be standard or high"
        ))
    );
    assert_eq!(state.snapshots.entry(42), None);
}

#[test]
fn test_handlers_dispatch_get_app_state_without_observation_returns_typed_failure() {
    // Arrange
    let arguments = Map::from_iter([("pid".to_owned(), json!(42))]);
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().never();

    // Act
    let result = dispatch(
        "get_app_state",
        &arguments,
        &apps,
        &mut EngineState::default(),
    );

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "pid": 0,
            "app_bundle": "",
            "tree_text": "",
            "is_electron": false,
            "node_count": 0,
            "truncated": false,
            "has_more": false,
            "has_cef": false,
            "has_chromium_input_surface": false,
            "error": "platform service unavailable",
        }))
    );
}

#[test]
fn test_handlers_dispatch_get_window_state_delegates_and_returns_the_result() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("window_id".to_owned(), json!(7)),
        ("include_screenshot".to_owned(), json!(false)),
        ("include_text".to_owned(), json!(true)),
    ]);
    let platform = TestPlatform::new();
    let mut state = EngineState::default();

    // Act
    let result = dispatch("get_window_state", &arguments, &platform, &mut state);

    // Assert
    let value = result.unwrap_or_default();
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["pid"], json!(42));
    assert_eq!(value["app_bundle"], json!("com.example.app"));
    assert_eq!(value["node_count"], json!(1));
    assert_eq!(
        value["snapshot_id"].as_str().map(cu_core::uds::is_uuid),
        Some(true)
    );
}

#[test]
fn test_handlers_dispatch_get_window_state_bad_args_returns_80_byte_error() {
    // Arrange
    let arguments = Map::from_iter([("screenshot_detail".to_owned(), json!("bogus"))]);
    let platform = TestPlatform::new();
    let mut state = EngineState::default();

    // Act
    let result = dispatch("get_window_state", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result.map(|value| value["error"].clone()),
        Some(json!(
            "invalid window observation arguments; screenshot_detail must be standard or high"
        ))
    );
}

#[test]
fn test_handlers_dispatch_get_window_state_guard_returns_71_byte_error() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("include_screenshot".to_owned(), json!(false)),
        ("include_text".to_owned(), json!(false)),
    ]);
    let platform = TestPlatform::new();
    let mut state = EngineState::default();

    // Act
    let result = dispatch("get_window_state", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result.map(|value| value["error"].clone()),
        Some(json!(
            "get_window_state must request include_text, include_screenshot, or both"
        ))
    );
}

#[test]
fn test_handlers_dispatch_get_window_state_without_services_returns_typed_failure() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("include_text".to_owned(), json!(true)),
    ]);
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().never();

    // Act
    let result = dispatch(
        "get_window_state",
        &arguments,
        &apps,
        &mut EngineState::default(),
    );

    // Assert
    assert_eq!(
        result.map(|value| value["error"].clone()),
        Some(json!("platform service unavailable"))
    );
}

fn control_panel_literal_open() -> &'static [u8] {
    &cu_core::tools::control_panel::OPEN_LITERAL
}

fn control_panel_literal_open_bu() -> &'static [u8] {
    &cu_core::tools::control_panel::OPEN_BU_LITERAL
}

#[test]
fn test_handlers_dispatch_system_state_subscribe_reuses_and_unsubscribes()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let arguments = Map::new();

    // Act
    let first = dispatch("subscribe_system_state", &arguments, &platform, &mut state);
    let repeat = dispatch("subscribe_system_state", &arguments, &platform, &mut state);
    let first_value = first.ok_or_else(|| std::io::Error::other("missing first reply"))?;
    let repeat_value = repeat.ok_or_else(|| std::io::Error::other("missing repeat reply"))?;
    let subscription_id = first_value["subscription_id"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("missing subscription_id"))?
        .to_owned();
    let get_arguments =
        Map::from_iter([("subscription_id".to_owned(), json!(subscription_id.clone()))]);
    let fetched = dispatch("get_system_state", &get_arguments, &platform, &mut state);
    let stopped = dispatch(
        "unsubscribe_system_state",
        &get_arguments,
        &platform,
        &mut state,
    );
    let after_stop = dispatch("get_system_state", &get_arguments, &platform, &mut state);

    // Assert
    assert_eq!(first_value["ok"], json!(true));
    assert_eq!(repeat_value["subscription_id"], json!(subscription_id));
    assert_eq!(first_value["state"], repeat_value["state"]);
    assert_eq!(fetched.map(|value| value["ok"].clone()), Some(json!(true)));
    assert_eq!(
        stopped.map(|value| (value["ok"].clone(), value["subscription_id"].clone())),
        Some((json!(true), json!(subscription_id)))
    );
    assert_eq!(
        after_stop.map(|value| (
            value["ok"].clone(),
            value["error_code"].clone(),
            value["error"].clone()
        )),
        Some((
            json!(false),
            json!("subscription_not_found"),
            json!("system state subscription was not found for this client")
        ))
    );
    Ok(())
}

#[test]
fn test_handlers_dispatch_system_state_foreign_owner_is_refused_without_teardown() {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let owner_a = SubscriptionOwner {
        observation_context: "ctx-a".to_owned(),
        connection_id: "conn-a".to_owned(),
    };
    let owner_b = SubscriptionOwner {
        observation_context: "ctx-b".to_owned(),
        connection_id: "conn-b".to_owned(),
    };
    let arguments = Map::new();

    // Act
    let subscribed = dispatch_for_owner(
        "subscribe_system_state",
        &arguments,
        &platform,
        &mut state,
        &owner_a,
    );
    let subscription_id = subscribed
        .as_ref()
        .and_then(|value| value["subscription_id"].as_str())
        .unwrap_or_default()
        .to_owned();
    let get_arguments = Map::from_iter([("subscription_id".to_owned(), json!(subscription_id))]);
    let foreign_get = dispatch_for_owner(
        "get_system_state",
        &get_arguments,
        &platform,
        &mut state,
        &owner_b,
    );
    let foreign_unsubscribe = dispatch_for_owner(
        "unsubscribe_system_state",
        &get_arguments,
        &platform,
        &mut state,
        &owner_b,
    );
    let owned_get = dispatch_for_owner(
        "get_system_state",
        &get_arguments,
        &platform,
        &mut state,
        &owner_a,
    );

    // Assert
    assert_eq!(
        foreign_get.map(|value| value["error_code"].clone()),
        Some(json!("subscription_not_found"))
    );
    assert_eq!(
        foreign_unsubscribe.map(|value| value["error_code"].clone()),
        Some(json!("subscription_not_found"))
    );
    assert_eq!(
        owned_get.map(|value| value["ok"].clone()),
        Some(json!(true))
    );
}

#[test]
fn test_handlers_system_state_app_target_collects_focus_evidence()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let arguments = Map::from_iter([("app".to_owned(), json!("com.example.app"))]);

    // Act
    let subscribed = dispatch("subscribe_system_state", &arguments, &platform, &mut state)
        .ok_or_else(|| std::io::Error::other("missing subscribe reply"))?;

    // Assert
    assert_eq!(subscribed["ok"], json!(true));
    assert_eq!(subscribed["state"]["frontmost"]["pid"], json!(42));
    assert_eq!(
        subscribed["state"]["frontmost"]["bundle_id"],
        json!("com.example.app")
    );
    assert_eq!(
        subscribed["state"]["focus"]["app_is_frontmost"],
        json!(true)
    );
    assert_eq!(subscribed["state"]["focus"]["ax_available"], json!(true));
    assert_eq!(subscribed["state"]["focus"]["process_alive"], json!(true));
    assert_eq!(subscribed["state"]["focus"]["window_count"], json!(1));
    Ok(())
}

#[test]
fn test_handlers_dispatch_system_state_without_clock_returns_platform_failure() {
    // Arrange
    let mut platform = MockPlatform::new();
    platform.expect_clock().times(1).returning(|| None);
    let mut state = EngineState::default();
    let arguments = Map::new();

    // Act
    let result = dispatch("subscribe_system_state", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "error": "platform service unavailable",
            "error_code": "observer_unavailable",
        }))
    );
    assert_eq!(state.system_state.lock().subscription_count(), 0);
}

#[test]
fn test_handlers_dispatch_system_state_without_permissions_returns_platform_failure() {
    // Arrange
    let mut platform = MockPlatform::new();
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform.expect_permissions().times(1).returning(|| None);
    let mut state = EngineState::default();
    let arguments = Map::from_iter([("pid".to_owned(), json!(7))]);

    // Act
    let result = dispatch("subscribe_system_state", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "error": "platform service unavailable",
            "error_code": "observer_unavailable",
        }))
    );
    assert_eq!(state.system_state.lock().subscription_count(), 0);
}

#[test]
fn test_handlers_dispatch_system_state_windows_error_returns_platform_failure() {
    // Arrange
    let mut platform = MockPlatform::new();
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_frontmost_pid()
        .times(1)
        .returning(|| Some(42));
    platform
        .expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| None);
    platform
        .expect_windows()
        .times(1)
        .returning(|| Err(PlatformError::TimedOut));
    let mut state = EngineState::default();
    let arguments = Map::from_iter([("pid".to_owned(), json!(7))]);

    // Act
    let result = dispatch("subscribe_system_state", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "error": "platform call timed out",
            "error_code": "observer_unavailable",
        }))
    );
    assert_eq!(state.system_state.lock().subscription_count(), 0);
}

#[test]
fn test_handlers_dispatch_system_state_without_observation_succeeds()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut platform = MockPlatform::new();
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform
        .expect_frontmost_pid()
        .times(1)
        .returning(|| Some(42));
    platform
        .expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| {
            Some(AppLabel {
                bundle_id: Some("com.example.front".to_owned()),
                name: Some("Front".to_owned()),
            })
        });
    let mut state = EngineState::default();
    let arguments = Map::new();

    // Act
    let subscribed = dispatch("subscribe_system_state", &arguments, &platform, &mut state)
        .ok_or_else(|| std::io::Error::other("missing subscribe reply"))?;

    // Assert
    assert_eq!(subscribed["ok"], json!(true));
    assert_eq!(subscribed["state"]["frontmost"]["pid"], json!(42));
    assert_eq!(
        subscribed["state"]["frontmost"]["bundle_id"],
        json!("com.example.front")
    );
    assert_eq!(state.system_state.lock().subscription_count(), 1);
    Ok(())
}

#[test]
fn test_handlers_dispatch_system_state_publish_update_for_updates_latest_state()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let subscribed = dispatch("subscribe_system_state", &Map::new(), &platform, &mut state)
        .ok_or_else(|| std::io::Error::other("missing subscribe reply"))?;
    let subscription_id = subscribed["subscription_id"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("missing subscription_id"))?
        .to_owned();
    let updated = SystemStateSnapshot {
        focus: FocusState {
            window_count: 3,
            ..FocusState::default()
        },
        frontmost: FrontmostState {
            bundle_id: Some("com.example.front".to_owned()),
            name: Some("Front".to_owned()),
            pid: Some(42),
        },
        latest_reason: Some("focus_changed".to_owned()),
        observed_at: 12.5,
        revision: 7,
    };

    // Act
    let published = state.system_state.lock().publish_update_for(
        &SubscriptionOwner::default(),
        &subscription_id,
        updated,
    );
    let fetched = dispatch(
        "get_system_state",
        &Map::from_iter([("subscription_id".to_owned(), json!(subscription_id))]),
        &platform,
        &mut state,
    );

    // Assert
    assert_eq!(
        published,
        Ok(SystemStateNotification {
            latest_reason: Some("focus_changed".to_owned()),
            revision: 7,
        })
    );
    let value = fetched.ok_or_else(|| std::io::Error::other("missing get reply"))?;
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["state"]["latest_reason"], json!("focus_changed"));
    assert_eq!(value["state"]["revision"], json!(7));
    assert_eq!(value["state"]["focus"]["window_count"], json!(3));
    Ok(())
}

#[test]
fn test_handlers_dispatch_system_state_observer_publish_update_is_refused_for_foreign_owner()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let owner = SubscriptionOwner {
        observation_context: "ctx-owner".to_owned(),
        connection_id: "conn-owner".to_owned(),
    };
    let subscribed = dispatch_for_owner(
        "subscribe_system_state",
        &Map::new(),
        &platform,
        &mut state,
        &owner,
    )
    .ok_or_else(|| std::io::Error::other("missing subscribe reply"))?;
    let subscription_id = subscribed["subscription_id"]
        .as_str()
        .ok_or_else(|| std::io::Error::other("missing subscription_id"))?
        .to_owned();
    let foreign = SubscriptionOwner {
        observation_context: "ctx-foreign".to_owned(),
        connection_id: "conn-foreign".to_owned(),
    };

    // Act
    let result = state.system_state.lock().publish_update_for(
        &foreign,
        &subscription_id,
        SystemStateSnapshot::default(),
    );

    // Assert
    assert_eq!(result, Err(SystemStateError::SubscriptionNotFound));
    Ok(())
}

#[test]
fn test_handlers_dispatch_system_state_observer_publish_update_returns_newest_notification()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let _subscribed = dispatch("subscribe_system_state", &Map::new(), &platform, &mut state)
        .ok_or_else(|| std::io::Error::other("missing subscribe reply"))?;
    let observer = state
        .system_state
        .lock()
        .observer(&SystemStateTarget::Frontmost)
        .ok_or_else(|| std::io::Error::other("missing observer"))?;
    let updated = SystemStateSnapshot {
        latest_reason: Some("frontmost_changed".to_owned()),
        revision: 4,
        ..SystemStateSnapshot::default()
    };

    // Act
    let notification = observer.publish_update(updated);

    // Assert
    assert_eq!(
        notification,
        SystemStateNotification {
            latest_reason: Some("frontmost_changed".to_owned()),
            revision: 4,
        }
    );
    assert_eq!(
        serde_json::to_value(&notification)?,
        json!({"latest_reason": "frontmost_changed", "revision": 4})
    );
    Ok(())
}

#[test]
fn test_handlers_dispatch_system_state_repeat_frontmost_does_no_platform_reads()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut platform = MockPlatform::new();
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform.expect_permissions().never();
    platform
        .expect_frontmost_pid()
        .times(1)
        .returning(|| Some(42));
    platform
        .expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| None);
    platform.expect_windows().never();
    platform.expect_list_apps().never();
    let mut state = EngineState::default();
    let owner = SubscriptionOwner::default();
    let arguments = Map::new();
    let first = dispatch_for_owner(
        "subscribe_system_state",
        &arguments,
        &platform,
        &mut state,
        &owner,
    )
    .ok_or_else(|| std::io::Error::other("missing first reply"))?;
    let observer = state
        .system_state
        .lock()
        .observer(&SystemStateTarget::Frontmost)
        .ok_or_else(|| std::io::Error::other("missing observer"))?;
    observer.publish_update(SystemStateSnapshot {
        latest_reason: Some("focus_changed".to_owned()),
        revision: 7,
        ..SystemStateSnapshot::default()
    });

    // Act
    let repeat = dispatch_for_owner(
        "subscribe_system_state",
        &arguments,
        &platform,
        &mut state,
        &owner,
    )
    .ok_or_else(|| std::io::Error::other("missing repeat reply"))?;

    // Assert
    assert_eq!(repeat["ok"], json!(true));
    assert_eq!(repeat["subscription_id"], first["subscription_id"]);
    assert_eq!(repeat["state"]["latest_reason"], json!("focus_changed"));
    assert_eq!(repeat["state"]["revision"], json!(7));
    assert_eq!(state.system_state.lock().subscription_count(), 1);
    assert_eq!(state.system_state.lock().active_observer_count(), 1);
    Ok(())
}

#[test]
fn test_handlers_dispatch_system_state_repeat_app_selector_skips_snapshot_reads()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut platform = MockPlatform::new();
    platform
        .expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(2)
        .returning(|_| Ok(vec![AppEntry::new("Example", "com.example.app", 42)]));
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_frontmost_pid()
        .times(1)
        .returning(|| Some(42));
    platform
        .expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(2)
        .returning(|_| {
            Some(AppLabel {
                bundle_id: Some("com.example.app".to_owned()),
                name: Some("Example".to_owned()),
            })
        });
    platform
        .expect_windows()
        .times(1)
        .returning(|| Ok(Vec::new()));
    let mut state = EngineState::default();
    let owner = SubscriptionOwner::default();
    let arguments = Map::from_iter([("app".to_owned(), json!("com.example.app"))]);
    let first = dispatch_for_owner(
        "subscribe_system_state",
        &arguments,
        &platform,
        &mut state,
        &owner,
    )
    .ok_or_else(|| std::io::Error::other("missing first reply"))?;

    // Act
    let repeat = dispatch_for_owner(
        "subscribe_system_state",
        &arguments,
        &platform,
        &mut state,
        &owner,
    )
    .ok_or_else(|| std::io::Error::other("missing repeat reply"))?;

    // Assert
    assert_eq!(repeat["ok"], json!(true));
    assert_eq!(repeat["subscription_id"], first["subscription_id"]);
    assert_eq!(repeat["state"], first["state"]);
    assert_eq!(state.system_state.lock().subscription_count(), 1);
    assert_eq!(state.system_state.lock().active_observer_count(), 1);
    Ok(())
}

#[test]
fn test_handlers_dispatch_system_state_subscribe_does_not_hold_lock_during_platform_work()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let shared = SharedSystemStateRegistry::new();
    let mut state = EngineState::with_system_state(shared.clone());
    let unlocked_during_platform = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&unlocked_during_platform);
    let registry_view = shared.clone();
    let mut platform = MockPlatform::new();
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform.expect_frontmost_pid().times(1).returning(move || {
        flag.store(!registry_view.is_locked(), Ordering::SeqCst);
        Some(42)
    });
    platform
        .expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| None);

    // Act
    let result = dispatch("subscribe_system_state", &Map::new(), &platform, &mut state);

    // Assert
    assert_eq!(result.map(|value| value["ok"].clone()), Some(json!(true)));
    assert!(
        unlocked_during_platform.load(Ordering::SeqCst),
        "platform work runs before the registry lock"
    );
    Ok(())
}

#[test]
fn test_handlers_dispatch_get_app_state_without_permissions_returns_typed_failure() {
    // Arrange
    let mut platform = observation_only_platform();
    platform.expect_permissions().times(1).returning(|| None);
    let arguments = Map::from_iter([("pid".to_owned(), json!(42))]);
    let mut state = EngineState::default();

    // Act
    let result = dispatch("get_app_state", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "pid": 0,
            "app_bundle": "",
            "tree_text": "",
            "is_electron": false,
            "node_count": 0,
            "truncated": false,
            "has_more": false,
            "has_cef": false,
            "has_chromium_input_surface": false,
            "error": "platform service unavailable",
        }))
    );
    assert_eq!(state.snapshots.entry(42), None);
}

#[test]
fn test_handlers_dispatch_get_app_state_without_clock_returns_typed_failure() {
    // Arrange
    let mut platform = observation_permissions_platform();
    platform.expect_clock().times(1).returning(|| None);
    let arguments = Map::from_iter([("pid".to_owned(), json!(42))]);
    let mut state = EngineState::default();

    // Act
    let result = dispatch("get_app_state", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "pid": 0,
            "app_bundle": "",
            "tree_text": "",
            "is_electron": false,
            "node_count": 0,
            "truncated": false,
            "has_more": false,
            "has_cef": false,
            "has_chromium_input_surface": false,
            "error": "platform service unavailable",
        }))
    );
    assert_eq!(state.snapshots.entry(42), None);
}

#[test]
fn test_handlers_dispatch_get_window_state_without_observation_returns_typed_failure() {
    // Arrange
    let mut platform = MockPlatform::new();
    platform.expect_observation().times(1).returning(|| None);
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("include_text".to_owned(), json!(true)),
    ]);
    let mut state = EngineState::default();

    // Act
    let result = dispatch("get_window_state", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result.map(|value| value["error"].clone()),
        Some(json!("platform service unavailable"))
    );
    assert_eq!(state.snapshots.entry(42), None);
}

#[test]
fn test_handlers_dispatch_get_window_state_without_permissions_returns_typed_failure() {
    // Arrange
    let mut platform = observation_only_platform();
    platform.expect_permissions().times(1).returning(|| None);
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("include_text".to_owned(), json!(true)),
    ]);
    let mut state = EngineState::default();

    // Act
    let result = dispatch("get_window_state", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result.map(|value| value["error"].clone()),
        Some(json!("platform service unavailable"))
    );
    assert_eq!(state.snapshots.entry(42), None);
}

#[test]
fn test_handlers_dispatch_get_window_state_without_clock_returns_typed_failure() {
    // Arrange
    let mut platform = observation_permissions_platform();
    platform.expect_clock().times(1).returning(|| None);
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("include_text".to_owned(), json!(true)),
    ]);
    let mut state = EngineState::default();

    // Act
    let result = dispatch("get_window_state", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result.map(|value| value["error"].clone()),
        Some(json!("platform service unavailable"))
    );
    assert_eq!(state.snapshots.entry(42), None);
}

#[test]
fn test_handlers_dispatch_activate_window_without_permissions_returns_typed_failure()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut platform = MockPlatform::new();
    platform.expect_permissions().times(1).returning(|| None);
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("window_id".to_owned(), json!(7)),
    ]);
    let mut state = EngineState::default();

    // Act
    let result = dispatch("activate_window", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "error": "platform service unavailable",
        }))
    );
    assert_eq!(state.bindings.keyboard(42), None);
    Ok(())
}

#[test]
fn test_handlers_shared_registry_lock_recovers_after_poison() {
    let shared = SharedSystemStateRegistry::new();
    let worker = shared.clone();
    let handle = std::thread::spawn(move || {
        let _guard = worker.lock();
        panic!("poison the registry lock");
    });
    assert!(
        handle.join().is_err(),
        "the helper thread poisons the registry lock"
    );
    let mut guard = shared.lock();
    let initial = guard.subscription_count();
    let released = guard.release_owner(&SubscriptionOwner::default());
    let remaining = guard.subscription_count();

    assert_eq!(initial, 0);
    assert_eq!(released.removed_subscriptions.len(), 0);
    assert_eq!(released.stopped_observers, 0);
    assert_eq!(remaining, 0);
}

#[test]
fn test_handlers_dispatch_system_state_subscribe_bad_args_returns_invalid_arguments() {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let arguments = Map::from_iter([("pid".to_owned(), json!("bad"))]);

    // Act
    let result = dispatch("subscribe_system_state", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "error": "invalid system state subscription arguments",
            "error_code": "invalid_arguments",
        }))
    );
    assert_eq!(state.system_state.lock().subscription_count(), 0);
}

#[test]
fn test_handlers_dispatch_system_state_unknown_app_returns_target_not_found() {
    // Arrange
    let mut platform = MockPlatform::new();
    platform
        .expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    let mut state = EngineState::default();
    let arguments = Map::from_iter([("app".to_owned(), json!("Ghost"))]);

    // Act
    let result = dispatch("subscribe_system_state", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "error": "no target app for system state subscription",
            "error_code": "target_not_found",
        }))
    );
    assert_eq!(state.system_state.lock().subscription_count(), 0);
}

#[test]
fn test_handlers_dispatch_system_state_list_apps_error_returns_target_not_found() {
    // Arrange
    let mut platform = MockPlatform::new();
    platform
        .expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Err(PlatformError::Unavailable));
    let mut state = EngineState::default();
    let arguments = Map::from_iter([("app".to_owned(), json!("Ghost"))]);

    // Act
    let result = dispatch("subscribe_system_state", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "error": "no target app for system state subscription",
            "error_code": "target_not_found",
        }))
    );
    assert_eq!(state.system_state.lock().subscription_count(), 0);
}

#[test]
fn test_handlers_dispatch_system_state_empty_app_subscribes_frontmost()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let arguments = Map::from_iter([("app".to_owned(), json!(""))]);

    // Act
    let result = dispatch("subscribe_system_state", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(result.map(|value| value["ok"].clone()), Some(json!(true)));
    let counts = {
        let registry = state.system_state.lock();
        (
            registry.subscription_count(),
            registry.active_observer_count(),
        )
    };
    assert_eq!(counts, (1, 1));
    Ok(())
}

#[test]
fn test_handlers_dispatch_system_state_capacity_returns_subscription_capacity() {
    // Arrange
    let platform = TestPlatform::new();
    let shared = SharedSystemStateRegistry::with_capacities(0, 64);
    let mut state = EngineState::with_system_state(shared);

    // Act
    let result = dispatch("subscribe_system_state", &Map::new(), &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "error": "system state subscription capacity reached; unsubscribe unused targets",
            "error_code": "subscription_capacity",
        }))
    );
    assert_eq!(state.system_state.lock().subscription_count(), 0);
}

#[test]
fn test_handlers_dispatch_system_state_app_target_preserves_absent_process()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut platform = MockPlatform::new();
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_frontmost_pid()
        .times(1)
        .returning(|| Some(42));
    platform
        .expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| {
            Some(AppLabel {
                bundle_id: Some("com.example.front".to_owned()),
                name: Some("Front".to_owned()),
            })
        });
    platform
        .expect_windows()
        .times(1)
        .returning(|| Ok(Vec::new()));
    platform
        .expect_app_label()
        .with(mockall::predicate::eq(7))
        .times(1)
        .returning(|_| None);
    let mut state = EngineState::default();
    let arguments = Map::from_iter([("pid".to_owned(), json!(7))]);

    // Act
    let subscribed = dispatch("subscribe_system_state", &arguments, &platform, &mut state)
        .ok_or_else(|| std::io::Error::other("missing subscribe reply"))?;

    // Assert
    assert_eq!(subscribed["ok"], json!(true));
    assert_eq!(subscribed["state"]["focus"]["process_alive"], json!(false));
    assert_eq!(subscribed["state"]["focus"]["window_count"], json!(0));
    assert_eq!(subscribed["state"]["focus"]["ax_available"], json!(true));
    assert_eq!(subscribed["state"]["observed_at"], json!(0.5));
    Ok(())
}

#[test]
fn test_handlers_get_app_state_renders_tree_and_returns_stale_page_failure() {
    // Arrange
    let platform = TestPlatform::new();
    let mut state = EngineState::default();
    let render_args = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("mode".to_owned(), json!("ax")),
    ]);

    // Act
    let rendered =
        dispatch("get_app_state", &render_args, &platform, &mut state).unwrap_or_default();
    let snapshot_id = rendered["snapshot_id"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let stale_args = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        (
            "snapshot_id".to_owned(),
            json!("00000000-0000-4000-8000-000000000000"),
        ),
    ]);
    let stale = dispatch("get_app_state", &stale_args, &platform, &mut state).unwrap_or_default();

    // Assert
    assert_eq!(rendered["ok"], json!(true));
    assert_eq!(rendered["app_bundle"], json!("com.example.app"));
    assert!(
        rendered["tree_text"]
            .as_str()
            .is_some_and(|text| text.starts_with("# com.example.app App State"))
    );
    assert_eq!(snapshot_id.len(), 36);
    assert_eq!(stale["ok"], json!(false));
    assert_eq!(stale["pid"], json!(0));
    assert_eq!(stale["app_bundle"], json!(""));
    assert_eq!(stale["tree_text"], json!(""));
    assert_eq!(
        stale["error"],
        json!(
            "paginated snapshot_id is stale or belongs to another app/context; start a new AX page"
        )
    );
    assert!(stale.get("error_code").is_none());
}

#[test]
fn test_handlers_get_app_state_mock_platform_missing_seams_and_success() {
    let arguments = Map::from_iter([("pid".to_owned(), json!(42))]);

    let mut platform = MockPlatform::new();
    platform.expect_observation().times(1).returning(|| None);
    let result = dispatch(
        "get_app_state",
        &arguments,
        &platform,
        &mut EngineState::default(),
    );
    assert_eq!(
        result.map(|value| value["error"].clone()),
        Some(json!("platform service unavailable"))
    );

    let mut platform = observation_only_platform();
    platform.expect_permissions().times(1).returning(|| None);
    let result = dispatch(
        "get_app_state",
        &arguments,
        &platform,
        &mut EngineState::default(),
    );
    assert_eq!(
        result.map(|value| value["error"].clone()),
        Some(json!("platform service unavailable"))
    );

    let mut platform = observation_permissions_platform();
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform
        .expect_windows()
        .times(1)
        .returning(|| Ok(Vec::new()));
    platform
        .expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| None);
    let result = dispatch(
        "get_app_state",
        &arguments,
        &platform,
        &mut EngineState::default(),
    );
    assert_eq!(result.map(|value| value["ok"].clone()), Some(json!(true)));
}

#[test]
fn test_handlers_get_window_state_mock_platform_reject_and_success() {
    let mut platform = MockPlatform::new();
    let guard = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("include_screenshot".to_owned(), json!(false)),
        ("include_text".to_owned(), json!(false)),
    ]);
    let result = dispatch(
        "get_window_state",
        &guard,
        &platform,
        &mut EngineState::default(),
    );
    assert_eq!(
        result.map(|value| value["error"].clone()),
        Some(json!(
            "get_window_state must request include_text, include_screenshot, or both"
        ))
    );

    platform
        .expect_observation()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn ObservationProvider));
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform
        .expect_windows()
        .times(1)
        .returning(|| Ok(Vec::new()));
    platform
        .expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| None);
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("include_text".to_owned(), json!(true)),
    ]);
    let result = dispatch(
        "get_window_state",
        &arguments,
        &platform,
        &mut EngineState::default(),
    );
    assert_eq!(result.map(|value| value["ok"].clone()), Some(json!(true)));
}

#[test]
fn test_handlers_activate_window_mock_platform_success() {
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform.expect_windows().times(1).returning(|| {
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
            title: "Main".to_owned(),
        }])
    });
    platform
        .expect_frontmost_pid()
        .times(2)
        .returning(|| Some(42));
    platform
        .expect_activate_application()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(Some(7)))
        .times(1)
        .returning(|_, _| Ok(()));
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("window_id".to_owned(), json!(7)),
    ]);
    let result = dispatch(
        "activate_window",
        &arguments,
        &platform,
        &mut EngineState::default(),
    );
    assert_eq!(result.map(|value| value["ok"].clone()), Some(json!(true)));
}

#[test]
fn test_handlers_engine_state_shares_preview_across_connections() {
    // Arrange
    let preview = PreviewStore::shared();
    let first = EngineState::with_shared(SharedSystemStateRegistry::new(), preview.clone());
    let second = EngineState::with_shared(SharedSystemStateRegistry::new(), preview);
    first.preview.start_session("connection-a");
    assert!(first.preview.put_frame("connection-a", vec![0xFF, 0xD8, 5]));

    // Act
    let reply = second
        .preview
        .preview_get(Some("connection-a"), &|| true)
        .expect("admin peer allowed");

    // Assert
    assert_eq!(reply.state, PreviewState::Live);
    assert_eq!(reply.frame_jpeg, Some(vec![0xFF, 0xD8, 5]));
}

mod capture_platform {
    use super::*;
    use cu_core::platform::Capture;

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
            fn capture(&self) -> Option<Box<dyn Capture>>;
        }
    }
}

#[test]
fn test_handlers_get_window_state_attaches_screenshot_through_capture_seam()
-> Result<(), Box<dyn std::error::Error>> {
    use cu_core::platform::MockCapture;
    use cu_core::screenshot::{CaptureMode, CaptureResult, ScreenshotDetail, ScreenshotRequest};

    // Arrange: a fake capture seam returning fixed image bytes for the
    // requested window capture.
    let mut capture = MockCapture::new();
    capture
        .expect_capture()
        .with(mockall::predicate::eq(ScreenshotRequest {
            pid: 42,
            mode: CaptureMode::WindowById,
            crop_to_rect: None,
            window_id: Some(7),
            subregion: None,
            detail: ScreenshotDetail::Standard,
            maintain_window_capture: false,
            session_owner: None,
        }))
        .times(1)
        .returning(|_| {
            Ok(CaptureResult {
                image_data: vec![0x01, 0x02, 0x03],
                pixel_width: 16,
                pixel_height: 16,
                sampled_rect_in_window: None,
                is_blank: false,
                frame_readiness_failure: None,
            })
        });
    let mut platform = capture_platform::MockPlatform::new();
    platform
        .expect_observation()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn ObservationProvider));
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform
        .expect_capture()
        .times(1)
        .return_once(move || Some(Box::new(capture)));
    platform.expect_windows().times(1).returning(|| {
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
    });
    platform
        .expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .return_const(None);
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("window_id".to_owned(), json!(7)),
        ("include_screenshot".to_owned(), json!(true)),
        ("include_text".to_owned(), json!(true)),
    ]);
    let mut state = EngineState::default();

    // Act
    let result = dispatch("get_window_state", &arguments, &platform, &mut state);

    // Assert: the handler result carries the tree text and the screenshot
    // attachment built from the capture seam bytes.
    let value = result.ok_or("get_window_state result")?;
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["pid"], json!(42));
    assert!(
        value["tree_text"]
            .as_str()
            .is_some_and(|text| text.contains("Example window"))
    );
    assert_eq!(
        value["attachments"],
        json!([{
            "id": "screenshot",
            "screenshot_id": "screenshot",
            "mime_type": "image/jpeg",
            "byte_length": 3,
            "data_base64": "AQID",
            "sha256": "039058c6f2c0cb492c533b0a4d14ef77cc0f78abccced5287d84a1a2011cfb81",
        }])
    );
    assert_eq!(
        value["snapshot_id"].as_str().map(cu_core::uds::is_uuid),
        Some(true)
    );
    Ok(())
}

#[test]
fn test_handlers_default_platform_optional_seams_are_none() {
    // Arrange
    let platform = MockProcessAndWindows::new();

    // Act / Assert
    assert!(platform.event_boundary().is_none());
    assert!(platform.type_text_host().is_none());
    assert!(platform.press_key_host().is_none());
    assert!(platform.scroll_host().is_none());
    assert!(platform.set_value_host().is_none());
    assert!(platform.select_text_host().is_none());
    assert!(platform.secondary_action_host().is_none());
    assert!(platform.paste_host().is_none());
    assert!(platform.drag_host().is_none());
    assert!(platform.drag_paths_host().is_none());
    assert!(platform.context_menu_recovery().is_none());
    assert_eq!(platform.launch_date_bits(42), None);
}

#[test]
fn test_handlers_mac_platform_optional_seams_are_wired() {
    // Arrange
    let apps = cu_macos::apps::MacApps::new(std::env::temp_dir());

    // Act / Assert
    assert!(HandlerPlatform::observation(&apps).is_some());
    assert!(HandlerPlatform::permissions(&apps).is_some());
    assert!(HandlerPlatform::clock(&apps).is_some());
    assert!(HandlerPlatform::capture(&apps).is_some());
    assert!(HandlerPlatform::event_boundary(&apps).is_some());
    assert!(HandlerPlatform::type_text_host(&apps).is_some());
    assert!(HandlerPlatform::press_key_host(&apps).is_some());
    assert!(HandlerPlatform::scroll_host(&apps).is_some());
    assert!(HandlerPlatform::set_value_host(&apps).is_some());
    assert!(HandlerPlatform::select_text_host(&apps).is_some());
    assert!(HandlerPlatform::secondary_action_host(&apps).is_some());
    assert!(HandlerPlatform::paste_host(&apps).is_some());
    assert!(HandlerPlatform::drag_host(&apps).is_some());
    assert!(HandlerPlatform::drag_paths_host(&apps).is_some());
    assert!(HandlerPlatform::context_menu_recovery(&apps).is_some());
    assert_eq!(HandlerPlatform::launch_date_bits(&apps, i32::MAX), None);
}

#[test]
fn test_handlers_mac_platform_secondary_action_host_reads_the_shared_pending_table() {
    // Arrange
    let apps = cu_macos::apps::MacApps::new(std::env::temp_dir());
    let pending = HandlerPlatform::pending_editor_writes(&apps).expect("pending table");
    let _id = pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .record_unverified(
            cu_core::input::pending_writes::Scope {
                pid: 424_244,
                launch_date: cu_core::input::pending_writes::LaunchDate::from_bits(0),
                window: Some("9".to_owned()),
            },
            cu_core::input::pending_writes::Operation::Other,
        );
    let host = HandlerPlatform::secondary_action_host(&apps).expect("secondary host");

    // Act
    let result = host.perform_semantic_menu_action(424_244, 1, "AXShowMenu", Some(9));

    // Assert
    assert!(!result.ok);
    assert!(
        result
            .error
            .as_deref()
            .is_some_and(|error| error.starts_with("pending editor write "))
    );
}

#[test]
fn test_handlers_dispatch_launch_app_without_clock_returns_unavailable() {
    // Arrange
    let arguments = Map::from_iter([("app".to_owned(), json!("Safari"))]);
    let platform = MockProcessAndWindows::new();

    // Act
    let result = dispatch(
        "launch_app",
        &arguments,
        &platform,
        &mut EngineState::default(),
    );

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": false,
            "error": "platform service unavailable",
        }))
    );
}

#[test]
fn test_handlers_mac_apps_wires_recording_source_and_secure_probe()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let apps = cu_macos::apps::MacApps::new(std::env::temp_dir());
    let root = std::env::temp_dir().join("anton-cu-handler-recordings");

    // Act
    let mut source = HandlerPlatform::recording_source(&apps)
        .ok_or_else(|| std::io::Error::other("recording source missing"))?;
    let _probe = HandlerPlatform::secure_input_probe(&apps)
        .ok_or_else(|| std::io::Error::other("secure-input probe missing"))?;
    let coordinator = HandlerPlatform::recording_coordinator(&apps, root)
        .ok_or_else(|| std::io::Error::other("recording coordinator missing"))?;
    source.stop();

    // Assert
    assert!(format!("{coordinator:?}").starts_with("RecordingCoordinator {"));
    Ok(())
}

#[test]
fn test_handlers_default_platform_recording_capture_is_none() {
    // Arrange
    let platform = MockProcessAndWindows::new();

    // Act
    let capture = HandlerPlatform::recording_capture(&platform);

    // Assert
    assert_eq!(capture.map(|_| ()), None);
}

#[test]
fn test_handlers_mac_platform_recording_capture_is_wired() {
    // Arrange
    let apps = cu_macos::apps::MacApps::new(std::env::temp_dir());

    // Act
    let capture = HandlerPlatform::recording_capture(&apps);

    // Assert
    assert_eq!(capture.map(|_| ()), Some(()));
}

#[test]
fn test_handlers_test_platform_recording_capture_is_wired() {
    // Arrange
    let platform = TestPlatform::new();

    // Act
    let capture = HandlerPlatform::recording_capture(&platform);

    // Assert
    assert_eq!(capture.map(|_| ()), Some(()));
}

#[test]
fn test_handlers_test_platform_recording_coordinator_produces_preview_frame()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let platform = TestPlatform::new();
    let coordinator =
        HandlerPlatform::recording_coordinator(&platform, temp.path().join(RECORDINGS_DIR))
            .ok_or_else(|| std::io::Error::other("recording coordinator missing"))?;

    // Act
    let started = coordinator.start(ConsentDecision::Granted, false)?;
    let preview = coordinator.preview_store();
    let reply = preview
        .preview_get(Some(&started.session_id), &|| true)
        .map_err(|_| std::io::Error::other("preview.get refused"))?;
    coordinator.stop(&started.session_id)?;

    // Assert
    assert_eq!(reply.state, PreviewState::Live);
    assert_eq!(reply.frame_jpeg, Some(vec![0xFF, 0xD8]));
    Ok(())
}

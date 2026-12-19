// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `type_text` handler at the engine edge (RE4 RT38).

use std::time::Duration;

use cu_core::clock::Clock;
use cu_core::input::type_text::{
    MESSAGE_DELIVERED_VERIFIED, MESSAGE_POSTCONDITION_UNVERIFIED, SUFFIX_SUBMIT_SKIPPED_REOBSERVE,
    TypeTextHost,
};
use cu_core::observation::binding::STALE_BINDING_ERROR;
use cu_core::observation::page::PageLease;
use cu_core::observation::snapshot::store::SnapshotPublish;
use cu_core::observation::snapshot::{AxNode, AxSnapshot};
use cu_core::platform::{
    AppEntry, AppId, AppLabel, Permissions, PlatformError, PlatformWindow, ProcessAndWindows,
    SupplementalWindow,
};
use cu_core::test_platform::TestPlatform;
use serde_json::{Map, json};

use super::handle;
use crate::handlers::{EngineState, HandlerPlatform, dispatch};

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
            fn type_text_host<'a>(&'a self) -> Option<&'a dyn TypeTextHost>;
            fn clock<'a>(&'a self) -> Option<&'a dyn Clock>;
            fn launch_date_bits(&self, pid: i32) -> Option<u64>;
        }
    }
}

use mock_platform::MockPlatform;

fn indexed_arguments() -> Map<String, serde_json::Value> {
    Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("text".to_owned(), json!("hello")),
        ("index".to_owned(), json!(1)),
    ])
}

fn bound_state(lease_started_at: Option<f64>) -> (EngineState, String) {
    let mut state = EngineState::default();
    let id = state.snapshots.publish(SnapshotPublish {
        pid: 42,
        snapshot: AxSnapshot {
            pid: 42,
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
    if let Some(started_at) = lease_started_at {
        state.snapshots.set_page_lease(Some(PageLease {
            pid: 42,
            id: id.clone(),
            filter: String::new(),
            bundle: "com.example.app".to_owned(),
            app_selector: Some("Example".to_owned()),
            started_at,
        }));
    }
    (state, id)
}

#[test]
fn test_handlers_type_text_bad_args_returns_the_decode_collapse() {
    // Arrange
    let arguments = Map::new();
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "bad args"}));
}

#[test]
fn test_handlers_type_text_without_permissions_returns_unavailable() {
    // Arrange
    let arguments = indexed_arguments();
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
fn test_handlers_type_text_unknown_app_returns_no_target_app() {
    // Arrange
    let arguments = Map::from_iter([
        ("app".to_owned(), json!("Missing.app")),
        ("text".to_owned(), json!("hello")),
    ]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "no target app"}));
}

#[test]
fn test_handlers_type_text_without_host_returns_unavailable() {
    // Arrange
    let arguments = indexed_arguments();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform.expect_type_text_host().times(1).returning(|| None);
    let (mut state, _id) = bound_state(None);

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "platform service unavailable"})
    );
}

#[test]
fn test_handlers_type_text_indexed_verifies_on_platform_fake() {
    // Arrange
    let arguments = indexed_arguments();
    let platform = TestPlatform::new();
    let (mut state, _id) = bound_state(None);

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "verified": true,
            "verification_required": "screenshot",
            "foreground_changed": false,
            "effect": "foreground_targeted",
            "message": MESSAGE_DELIVERED_VERIFIED,
            "used_backend": "ax_insert",
        })
    );
}

#[test]
fn test_handlers_type_text_coordinate_input_skips_submit_on_platform_fake() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("text".to_owned(), json!("hello")),
        ("x".to_owned(), json!(10.0)),
        ("y".to_owned(), json!(20.0)),
        ("submit".to_owned(), json!(true)),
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
            "verification_required": "screenshot",
            "foreground_changed": false,
            "effect": "unverifiable",
            "message": format!("{MESSAGE_POSTCONDITION_UNVERIFIED}{SUFFIX_SUBMIT_SKIPPED_REOBSERVE}"),
            "used_backend": "ax_insert",
        })
    );
}

#[test]
fn test_handlers_type_text_dispatch_returns_the_envelope() {
    // Arrange
    let arguments = indexed_arguments();
    let platform = TestPlatform::new();
    let (mut state, _id) = bound_state(None);

    // Act
    let result = dispatch("type_text", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": true,
            "verified": true,
            "verification_required": "screenshot",
            "foreground_changed": false,
            "effect": "foreground_targeted",
            "message": MESSAGE_DELIVERED_VERIFIED,
            "used_backend": "ax_insert",
        }))
    );
}

#[test]
fn test_handlers_type_text_missing_snapshot_id_preflight_refuses() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("text".to_owned(), json!("hello")),
        ("snapshot_id".to_owned(), json!("missing")),
    ]);
    let platform = TestPlatform::new();
    let mut state = EngineState::default();

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": false,
            "error": STALE_BINDING_ERROR,
        })
    );
}

#[test]
fn test_handlers_type_text_blocked_pending_write_refuses_typed() {
    // Arrange
    let arguments = indexed_arguments();
    let platform = TestPlatform::new();
    let (mut state, _id) = bound_state(None);
    state.input.pending().record_unverified(
        cu_core::input::pending_writes::Scope {
            pid: 42,
            launch_date: cu_core::input::pending_writes::LaunchDate::from_bits(0),
            window: None,
        },
        cu_core::input::pending_writes::Operation::Edit {
            text: "hello".to_owned(),
            clear: false,
            format: "text".to_owned(),
        },
    );

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(value["ok"], json!(false));
    assert!(
        value["error"]
            .as_str()
            .is_some_and(|error| error.contains("pending editor write"))
    );
}

#[test]
fn test_handlers_type_text_foreign_snapshot_id_refuses_without_delivery() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("text".to_owned(), json!("hello")),
        ("index".to_owned(), json!(1)),
        ("snapshot_id".to_owned(), json!("foreign")),
    ]);
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform.expect_type_text_host().times(0).returning(|| None);
    platform
        .expect_windows()
        .times(0)
        .returning(|| Ok(Vec::new()));
    let (mut state, _id) = bound_state(Some(0.0));

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(value, json!({"ok": false, "error": STALE_BINDING_ERROR}));
}

#[test]
fn test_handlers_type_text_expired_lease_refuses_without_delivery() {
    // Arrange
    let (mut state, id) = bound_state(Some(-60.0));
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("text".to_owned(), json!("hello")),
        ("index".to_owned(), json!(1)),
        ("snapshot_id".to_owned(), json!(id)),
    ]);
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform.expect_type_text_host().times(0).returning(|| None);
    platform
        .expect_windows()
        .times(0)
        .returning(|| Ok(Vec::new()));

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(value, json!({"ok": false, "error": STALE_BINDING_ERROR}));
}

#[test]
fn test_handlers_type_text_matching_binding_accepts_and_delivers() {
    // Arrange
    let (mut state, id) = bound_state(Some(0.0));
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("text".to_owned(), json!("hello")),
        ("index".to_owned(), json!(1)),
        ("snapshot_id".to_owned(), json!(id)),
        ("app".to_owned(), json!("com.example.app")),
        ("window_id".to_owned(), json!(7)),
    ]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "verified": true,
            "verification_required": "screenshot",
            "foreground_changed": false,
            "effect": "foreground_targeted",
            "message": MESSAGE_DELIVERED_VERIFIED,
            "used_backend": "ax_insert",
            "window_id": 7,
        })
    );
}

#[test]
fn test_handlers_type_text_clock_error_returns_unavailable() {
    // Arrange
    let arguments = indexed_arguments();
    let mut sequence = mockall::Sequence::new();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_clock()
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform
        .expect_type_text_host()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn TypeTextHost));
    platform
        .expect_clock()
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|| None);
    let (mut state, _id) = bound_state(None);

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "platform service unavailable"})
    );
}

#[test]
fn test_handlers_type_text_unverified_result_without_launch_date_returns_scope_error() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("text".to_owned(), json!("hello")),
        ("x".to_owned(), json!(10.0)),
        ("y".to_owned(), json!(20.0)),
    ]);
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_type_text_host()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn TypeTextHost));
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform.expect_windows().times(1).returning(|| {
        Ok(vec![PlatformWindow {
            window_id: 7,
            pid: 42,
            layer: 0,
            bounds: cu_core::platform::WindowBounds {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 50.0,
            },
            title: "Example".to_owned(),
        }])
    });
    platform
        .expect_launch_date_bits()
        .with(mockall::predicate::eq(42))
        .times(2)
        .returning(|_| None);

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": false,
            "error": "pending editor write tracking is unavailable: launch date is unknown",
        })
    );
}

#[test]
fn test_handlers_type_text_unverified_result_records_pending_and_returns_envelope() {
    // Arrange
    let arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("text".to_owned(), json!("hello")),
        ("x".to_owned(), json!(10.0)),
        ("y".to_owned(), json!(20.0)),
    ]);
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_type_text_host()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn TypeTextHost));
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform.expect_windows().times(1).returning(|| {
        Ok(vec![PlatformWindow {
            window_id: 7,
            pid: 42,
            layer: 0,
            bounds: cu_core::platform::WindowBounds {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 50.0,
            },
            title: "Example".to_owned(),
        }])
    });
    platform
        .expect_launch_date_bits()
        .with(mockall::predicate::eq(42))
        .times(2)
        .return_const(Some(0));
    let mut state = EngineState::default();

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["verified"], json!(false));
    assert_eq!(value["effect"], json!("unverifiable"));
    assert!(state.input.has_pending(42, None));
}

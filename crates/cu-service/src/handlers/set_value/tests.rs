// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `set_value` handler at the engine edge (RE4 RT41).

use std::time::Duration;

use cu_core::clock::Clock;
use cu_core::input::set_value::{NATIVE_SHEET_BACKEND, SetValueHost, USED_BACKEND_AX_VALUE};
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
            fn set_value_host<'a>(&'a self) -> Option<&'a dyn SetValueHost>;
            fn clock<'a>(&'a self) -> Option<&'a dyn Clock>;
            fn launch_date_bits(&self, pid: i32) -> Option<u64>;
        }
    }
}

use mock_platform::MockPlatform;

fn set_value_arguments() -> Map<String, serde_json::Value> {
    Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("index".to_owned(), json!(1)),
        ("value".to_owned(), json!("hello")),
    ])
}

fn bound_state(index: i64) -> EngineState {
    let mut state = EngineState::default();
    state.snapshots.publish(SnapshotPublish {
        pid: 42,
        snapshot: AxSnapshot {
            pid: 42,
            app: "com.example.app".to_owned(),
            primary_window_id: Some(7),
            nodes: vec![AxNode {
                index,
                depth: 0,
                description: "node".to_owned(),
            }],
            ..AxSnapshot::default()
        },
        captured_at: Duration::ZERO,
    });
    state
}

#[test]
fn test_handlers_set_value_bad_args_returns_the_decode_collapse() {
    // Arrange
    let arguments = Map::new();
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "bad args"}));
}

#[test]
fn test_handlers_set_value_without_permissions_returns_unavailable() {
    // Arrange
    let arguments = set_value_arguments();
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
fn test_handlers_set_value_unknown_app_returns_no_target_app() {
    // Arrange
    let arguments = Map::from_iter([
        ("app".to_owned(), json!("Missing.app")),
        ("index".to_owned(), json!(1)),
        ("value".to_owned(), json!("hello")),
    ]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "no target app"}));
}

#[test]
fn test_handlers_set_value_without_host_returns_unavailable() {
    // Arrange
    let arguments = set_value_arguments();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_clock()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform.expect_set_value_host().times(1).returning(|| None);
    let mut state = bound_state(1);

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "platform service unavailable"})
    );
}

#[test]
fn test_handlers_set_value_indexed_request_returns_verified_envelope() {
    // Arrange
    let arguments = set_value_arguments();
    let platform = TestPlatform::new();
    let mut state = bound_state(1);

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": true,
            "verified": true,
            "used_backend": USED_BACKEND_AX_VALUE,
        })
    );
    assert_ne!(NATIVE_SHEET_BACKEND, USED_BACKEND_AX_VALUE);
}

#[test]
fn test_handlers_set_value_dispatch_returns_the_envelope() {
    // Arrange
    let arguments = set_value_arguments();
    let platform = TestPlatform::new();
    let mut state = bound_state(1);

    // Act
    let result = dispatch("set_value", &arguments, &platform, &mut state);

    // Assert
    assert_eq!(
        result,
        Some(json!({
            "ok": true,
            "verified": true,
            "used_backend": USED_BACKEND_AX_VALUE,
        }))
    );
}

#[test]
fn test_handlers_set_value_clock_error_returns_unavailable() {
    // Arrange
    let arguments = set_value_arguments();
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
        .expect_clock()
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|| None);
    platform
        .expect_set_value_host()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn SetValueHost));
    let mut state = bound_state(1);

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({"ok": false, "error": "platform service unavailable"})
    );
}

#[test]
fn test_handlers_set_value_blocked_pending_write_returns_typed_refusal() {
    // Arrange
    let arguments = set_value_arguments();
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_clock()
        .times(2)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform
        .expect_set_value_host()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn SetValueHost));
    platform
        .expect_launch_date_bits()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| None);
    let mut state = bound_state(1);
    let id = state.input.pending().record_unverified(
        cu_core::input::pending_writes::Scope {
            pid: 42,
            launch_date: cu_core::input::pending_writes::LaunchDate::from_bits(0),
            window: None,
        },
        cu_core::input::pending_writes::Operation::Other,
    );

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": false,
            "error": format!(
                "pending editor write {id} blocks this write; observe the field with get_app_state before retrying"
            ),
        })
    );
}

#[test]
fn test_handlers_set_value_unverified_result_without_launch_date_returns_scope_error()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let arguments = set_value_arguments();
    let mut host = cu_core::input::set_value::MockSetValueHost::new();
    host.expect_cached_element()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(1))
        .times(1)
        .return_const(None);
    host.expect_pending_editor_write_guard()
        .with(
            mockall::predicate::eq(42),
            mockall::predicate::eq(None),
            mockall::predicate::eq(cu_core::input::set_value::PENDING_EDITOR_WRITE_OPERATION),
        )
        .times(1)
        .returning(|_, _, _| Some(cu_core::input::verify::unverifiable()));
    let host: &'static cu_core::input::set_value::MockSetValueHost = Box::leak(Box::new(host));
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_clock()
        .times(2)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform
        .expect_set_value_host()
        .times(1)
        .returning(move || Some(host as &dyn SetValueHost));
    platform
        .expect_launch_date_bits()
        .with(mockall::predicate::eq(42))
        .times(2)
        .returning(|_| None);
    let mut state = bound_state(1);

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(
        value,
        json!({
            "ok": false,
            "error": "pending editor write tracking is unavailable: launch date is unknown",
        })
    );
    Ok(())
}

#[test]
fn test_handlers_set_value_unverified_result_records_pending_and_returns_envelope() {
    // Arrange
    let arguments = set_value_arguments();
    let mut host = cu_core::input::set_value::MockSetValueHost::new();
    host.expect_cached_element()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(1))
        .times(1)
        .return_const(None);
    host.expect_pending_editor_write_guard()
        .with(
            mockall::predicate::eq(42),
            mockall::predicate::eq(None),
            mockall::predicate::eq(cu_core::input::set_value::PENDING_EDITOR_WRITE_OPERATION),
        )
        .times(1)
        .returning(|_, _, _| Some(cu_core::input::verify::unverifiable()));
    let host: &'static cu_core::input::set_value::MockSetValueHost = Box::leak(Box::new(host));
    let mut platform = MockPlatform::new();
    platform
        .expect_permissions()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn Permissions));
    platform
        .expect_clock()
        .times(2)
        .returning(|| Some(&TEST_PLATFORM as &dyn Clock));
    platform
        .expect_set_value_host()
        .times(1)
        .returning(move || Some(host as &dyn SetValueHost));
    platform
        .expect_launch_date_bits()
        .with(mockall::predicate::eq(42))
        .times(2)
        .return_const(Some(0));
    let mut state = bound_state(1);

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["verified"], json!(false));
    assert_eq!(value["effect"], json!("unverifiable"));
    assert_eq!(value["verification_required"], json!("screenshot"));
    assert!(state.input.has_pending(42, None));
}

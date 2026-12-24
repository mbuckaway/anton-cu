// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `perform_secondary_action` handler at the engine edge
//! (RE4 RT42).

use std::time::Duration;

use cu_core::clock::Clock;
use cu_core::input::secondary_action::SecondaryActionHost;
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
            fn secondary_action_host<'a>(&'a self) -> Option<&'a dyn SecondaryActionHost>;
            fn clock<'a>(&'a self) -> Option<&'a dyn Clock>;
        }
    }
}

use mock_platform::MockPlatform;

fn secondary_arguments() -> Map<String, serde_json::Value> {
    Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("index".to_owned(), json!(1)),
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

fn semantic_envelope() -> serde_json::Value {
    json!({
        "ok": true,
        "verified": false,
        "verification_required": "screenshot",
        "effect": "unverifiable",
        "message": "semantic AXShowMenu",
    })
}

#[test]
fn test_handlers_secondary_action_bad_args_returns_the_decode_collapse() {
    // Arrange
    let arguments = Map::new();
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "bad args"}));
}

#[test]
fn test_handlers_secondary_action_without_permissions_returns_unavailable() {
    // Arrange
    let arguments = secondary_arguments();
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
fn test_handlers_secondary_action_unknown_app_returns_no_target_app() {
    // Arrange
    let arguments = Map::from_iter([
        ("app".to_owned(), json!("Missing.app")),
        ("index".to_owned(), json!(1)),
    ]);
    let platform = TestPlatform::new();

    // Act
    let value = handle(&platform, &arguments, &mut EngineState::default());

    // Assert
    assert_eq!(value, json!({"ok": false, "error": "no target app"}));
}

#[test]
fn test_handlers_secondary_action_without_host_returns_unavailable() {
    // Arrange
    let arguments = secondary_arguments();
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
        .expect_secondary_action_host()
        .times(1)
        .returning(|| None);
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
fn test_handlers_secondary_action_indexed_request_returns_the_semantic_envelope() {
    // Arrange
    let arguments = secondary_arguments();
    let platform = TestPlatform::new();
    let mut state = bound_state(1);

    // Act
    let value = handle(&platform, &arguments, &mut state);

    // Assert
    assert_eq!(value, semantic_envelope());
}

#[test]
fn test_handlers_secondary_action_dispatch_returns_the_envelope() {
    // Arrange
    let arguments = secondary_arguments();
    let platform = TestPlatform::new();
    let mut state = bound_state(1);

    // Act
    let result = dispatch(
        "perform_secondary_action",
        &arguments,
        &platform,
        &mut state,
    );

    // Assert
    assert_eq!(result, Some(semantic_envelope()));
}

#[test]
fn test_handlers_secondary_action_mac_platform_exposes_recovery() {
    // Arrange
    let apps = cu_macos::apps::MacApps::new(std::env::temp_dir());

    // Act
    let stopped = apps.context_menu_recovery().map(|recovery| recovery.stop());

    // Assert
    assert_eq!(stopped, Some(Ok(())));
}

#[test]
fn test_handlers_secondary_action_clock_error_returns_unavailable() {
    // Arrange
    let arguments = secondary_arguments();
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
        .expect_secondary_action_host()
        .times(1)
        .returning(|| Some(&TEST_PLATFORM as &dyn SecondaryActionHost));
    platform
        .expect_clock()
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|| None);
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
fn test_handlers_secondary_action_pending_write_blocks_the_semantic_menu_guard() {
    // Arrange
    let arguments = secondary_arguments();
    let platform = TestPlatform::new();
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

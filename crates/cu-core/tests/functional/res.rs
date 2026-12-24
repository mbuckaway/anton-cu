// SPDX-License-Identifier: LicenseRef-Proprietary

//! Functional tests for the tool result envelopes.

use std::time::Duration;

use cu_core::error::ToolFailure;
use cu_core::input::Cancellation;
use cu_core::input::select_text::{
    CachedNodeLookup, ElementHandle, SelectTextControl, SelectTextRequest, SelectTextSelection,
    select_text,
};
use cu_core::observation::snapshot::store::ObservedSnapshotStore;
use cu_core::observation::snapshot::{ActiveSurfaceMetadata, AxNode, AxSnapshot};
use cu_core::platform::{
    AppClassification, AppLabel, CaptureRequest, PermissionStatus, PlatformWindow, WindowBounds,
};
use cu_core::result::PermissionRecovery;
use cu_core::tools::get_app_state::{
    AppStateNode, ArgsError as GetAppStateArgsError, BoundedScreenshot, ERROR_INVALID_ARGS,
    Result as GetAppStateResult, RunContext, View, from_arguments as get_app_state_from_arguments,
    run_arguments as get_app_state_run_arguments,
};
use cu_core::tools::get_window::{
    Args, ERROR_CODE_STALE_WINDOW, ERROR_WINDOW_ID_REQUIRED, Result as GetWindowResult,
    WindowIdError, from_arguments, validate_window_id,
};
use cu_core::tools::list_windows::WindowEntry;
use serde_json::{Map, Value, json};

mod get_app_state_platform {
    use std::time::Duration;

    use cu_core::observation::snapshot::AxSnapshot;
    use cu_core::platform::{
        AppClassification, AppEntry, AppId, AppLabel, AxError, CaptureRequest, NodeAttrs, NodeRef,
        ObservationProvider, PermissionStatus, Permissions, PlatformError, PlatformWindow,
        ProcessAndWindows, SupplementalWindow,
    };

    mockall::mock! {
        pub Apps {}
        impl ProcessAndWindows for Apps {
            fn running_apps(&self) -> Result<Vec<AppId>, PlatformError>;
            fn list_apps(&self, running_only: bool) -> Result<Vec<AppEntry>, PlatformError>;
            fn windows(&self) -> Result<Vec<PlatformWindow>, PlatformError>;
            fn supplemental_windows(&self, pid: i32, timeout_seconds: f32) -> Result<Vec<SupplementalWindow>, PlatformError>;
            fn app_label(&self, pid: i32) -> Option<AppLabel>;
            fn launch_app(&self, app: &str, timeout: Duration) -> Result<Option<i32>, PlatformError>;
            fn frontmost_pid(&self) -> Option<i32>;
            fn activate_application(&self, pid: i32, window_id: Option<u32>) -> Result<(), PlatformError>;
        }
    }

    mockall::mock! {
        pub Provider {}
        impl ObservationProvider for Provider {
            fn read_node_attrs(&self, node: &NodeRef) -> Result<NodeAttrs, AxError>;
            fn set_messaging_timeout(&self, seconds: f32);
            fn classify_app(&self, pid: i32) -> AppClassification;
            fn prime_chromium_ax(&self, pid: i32);
            fn acquire_monitor(&self, pid: i32) -> Result<(), PlatformError>;
            fn capture_snapshot(&self, request: &CaptureRequest) -> Result<AxSnapshot, PlatformError>;
            fn readback_capture(&self, pid: i32, window_id: Option<u32>) -> Result<(), PlatformError>;
        }
    }

    mockall::mock! {
        pub PermissionsProbe {}
        impl Permissions for PermissionsProbe {
            fn status(&self) -> PermissionStatus;
        }
    }
}

fn keys_outside_fixture(
    value: &Value,
    expected: &[String],
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    Ok(sorted_keys(value)?
        .into_iter()
        .filter(|key| expected.binary_search(key).is_err())
        .collect())
}

mod select_text_host {
    use cu_core::input::select_text::{
        CachedNodeLookup, ElementHandle, SelectTextHost, SelectTextSelection,
    };
    use cu_core::platform::PlatformError;

    mockall::mock! {
        pub Host {}
        impl SelectTextHost for Host {
            fn cached_node(&self, pid: i32, index: i64) -> CachedNodeLookup;
            fn cached_element(&self, pid: i32, index: i64) -> Option<ElementHandle>;
            fn resolve_element(&self, pid: i32, index: i64) -> Result<ElementHandle, String>;
            fn record_action(&self, pid: i32, index: i64, kind: u8);
            fn ax_select_text(
                &self,
                pid: i32,
                element: ElementHandle,
                selection: &SelectTextSelection,
            ) -> Result<String, PlatformError>;
            fn ax_set_selected_text_range(
                &self,
                pid: i32,
                element: ElementHandle,
                start: i64,
                length: i64,
            ) -> Result<(), PlatformError>;
        }
    }
}

mod select_text_clock {
    use std::time::Duration;

    mockall::mock! {
        pub Clock {}
        impl cu_core::clock::Clock for Clock {
            fn now(&self) -> Duration;
        }
    }
}

fn select_text_fixture() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/kimicu-0.7.10/result/select-text-envelope.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn get_app_state_subshapes_fixture() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/kimicu-0.7.10/result/get-app-state-subshapes.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn sorted_keys(value: &Value) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let object = value
        .as_object()
        .ok_or_else(|| std::io::Error::other("value is an object"))?;
    let mut keys: Vec<String> = object.keys().cloned().collect();
    keys.sort();
    Ok(keys)
}

fn fixture_string_list(value: &Value) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let items = value
        .as_array()
        .ok_or_else(|| std::io::Error::other("value is an array"))?;
    let mut strings = Vec::new();
    for item in items {
        let text = item
            .as_str()
            .ok_or_else(|| std::io::Error::other("array item is a string"))?;
        strings.push(text.to_owned());
    }
    Ok(strings)
}

#[test]
fn res04_get_window_stale() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let missing = Map::new();
    let mut zero_args = Map::new();
    zero_args.insert("window_id".to_owned(), json!(0));
    let entry = WindowEntry {
        app: "com.apple.Safari".to_owned(),
        pid: 4321,
        window_id: 98765,
        title: Some("Apple — Start Page".to_owned()),
    };

    // Act
    let decode_error = from_arguments(&missing);
    let decoded_zero = from_arguments(&zero_args)?;
    let validate_zero = validate_window_id(0);
    let validate_one = validate_window_id(1);
    let missing_failure = GetWindowResult::failure(ERROR_WINDOW_ID_REQUIRED);
    let zero_failure = GetWindowResult::failure(ERROR_WINDOW_ID_REQUIRED);
    let stale = GetWindowResult::stale(12345);
    let success = GetWindowResult {
        ok: true,
        window: Some(entry),
        error: None,
        error_code: None,
    };

    // Assert
    assert_eq!(ERROR_WINDOW_ID_REQUIRED.len(), 40);
    assert_eq!(decode_error, Err(WindowIdError::Required));
    assert_eq!(
        decoded_zero,
        Args {
            app: None,
            pid: None,
            window_id: 0
        }
    );
    assert_eq!(
        (validate_zero, validate_one),
        (Err(WindowIdError::Required), Ok(()))
    );
    assert_eq!(validate_window_id(decoded_zero.window_id), validate_zero);
    assert_eq!(
        serde_json::to_value(&missing_failure)?,
        json!({
            "ok": false,
            "error": "get_window requires a non-zero window_id",
        })
    );
    assert_eq!(
        serde_json::to_value(&zero_failure)?,
        json!({
            "ok": false,
            "error": "get_window requires a non-zero window_id",
        })
    );
    assert_eq!(
        serde_json::to_value(&stale)?,
        json!({
            "ok": false,
            "error": "window_id 12345 is no longer available for this app — call list_windows again",
            "error_code": "stale_window",
        })
    );
    assert_eq!(ERROR_CODE_STALE_WINDOW, "stale_window");
    assert_eq!(
        serde_json::to_value(&success)?,
        json!({
            "ok": true,
            "window": {
                "app": "com.apple.Safari",
                "pid": 4321,
                "window_id": 98765,
                "title": "Apple — Start Page",
            },
        })
    );
    Ok(())
}

#[test]
fn res05_get_app_state_shape() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let mut bad_mode = Map::new();
    bad_mode.insert("mode".to_owned(), json!("bogus"));
    let failure = GetAppStateResult::failure("no target app");
    let permission = GetAppStateResult::permission_failure(
        PermissionRecovery::accessibility(),
        "permission denied",
    );
    let subshapes = get_app_state_subshapes_fixture()?;
    let observed = &subshapes["observed"];
    let node = AppStateNode {
        index: 3,
        path: Some(vec![0, 1, 3]),
        role: Some("AXButton".to_owned()),
        name: Some("Save".to_owned()),
        value: Some("1".to_owned()),
        description: Some("save button".to_owned()),
        help: Some("save".to_owned()),
        url: Some("https://example.test".to_owned()),
        identifier: Some("save".to_owned()),
        enabled: Some(true),
        focused: Some(false),
        actions: vec!["AXPress".to_owned()],
        interactive: true,
        handle_key: Some("h-1".to_owned()),
    };
    let minimal_node = AppStateNode {
        index: 0,
        ..AppStateNode::default()
    };
    let shot = BoundedScreenshot {
        id: "screenshot".to_owned(),
        window_id: 7,
        z_index: 1,
        origin_x: 10.0,
        origin_y: 20.0,
        width: 300.0,
        height: 200.0,
        screenshot_width: 600,
        screenshot_height: 400,
        image_base64: Some("QQ==".to_owned()),
        screenshot_detail: Some(cu_core::screenshot::ScreenshotDetail::High),
    };
    let minimal_shot = BoundedScreenshot {
        id: "screenshot".to_owned(),
        window_id: 7,
        z_index: 0,
        origin_x: 0.0,
        origin_y: 0.0,
        width: 1.0,
        height: 1.0,
        screenshot_width: 1,
        screenshot_height: 1,
        image_base64: None,
        screenshot_detail: None,
    };
    let mut apps = get_app_state_platform::MockApps::new();
    apps.expect_windows().times(1).returning(|| {
        Ok(vec![PlatformWindow {
            window_id: 7,
            pid: 42,
            layer: 0,
            bounds: WindowBounds {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 100.0,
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
    apps.expect_list_apps().times(0);
    apps.expect_launch_app().times(0);
    let mut provider = get_app_state_platform::MockProvider::new();
    provider
        .expect_classify_app()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| AppClassification {
            is_electron: true,
            has_cef: true,
            has_chromium_input_surface: true,
        });
    provider
        .expect_prime_chromium_ax()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| ());
    provider
        .expect_acquire_monitor()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Ok(()));
    provider
        .expect_capture_snapshot()
        .with(mockall::predicate::eq(CaptureRequest {
            pid: 42,
            window_id: Some(7),
        }))
        .times(1)
        .returning(|_| {
            Ok(AxSnapshot {
                pid: 42,
                app: "com.example.ada".to_owned(),
                node_count: 2,
                nodes: vec![
                    AxNode {
                        index: 1,
                        depth: 0,
                        description: "AXButton Save".to_owned(),
                    },
                    AxNode {
                        index: 2,
                        depth: 1,
                        description: "AXButton Hello".to_owned(),
                    },
                ],
                active_surface: ActiveSurfaceMetadata {
                    kind: "AXDialog".to_owned(),
                    title: Some("Surface".to_owned()),
                    parent_window_id: Some(7),
                    is_modal: true,
                },
                is_electron: true,
                has_cef: true,
                element_count: 2,
                ..AxSnapshot::default()
            })
        });
    let mut permissions = get_app_state_platform::MockPermissionsProbe::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| PermissionStatus {
            accessibility: true,
            screen_recording: false,
        });
    let mut clock = select_text_clock::MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(5));
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };
    let production_arguments = Map::from_iter([
        ("pid".to_owned(), json!(42)),
        ("mode".to_owned(), json!("ax")),
        ("view".to_owned(), json!("interactive")),
        ("limit".to_owned(), json!(1)),
    ]);
    let default_value = serde_json::to_value(GetAppStateResult::default())?;

    // Act
    let decode_error = get_app_state_from_arguments(&bad_mode);
    let failure_value = serde_json::to_value(&failure)?;
    let permission_value = serde_json::to_value(&permission)?;
    let production_result = get_app_state_run_arguments(context, &production_arguments);
    let production_value = serde_json::to_value(&production_result)?;
    let node_value = serde_json::to_value(&node)?;
    let minimal_node_value = serde_json::to_value(&minimal_node)?;
    let shot_value = serde_json::to_value(&shot)?;
    let minimal_shot_value = serde_json::to_value(&minimal_shot)?;
    let mut expected_coding_keys = fixture_string_list(&observed["top_level"]["coding_keys"])?;
    expected_coding_keys.sort();
    let mut expected_node_keys = fixture_string_list(&observed["nodes_element"]["coding_keys"])?;
    expected_node_keys.sort();
    let mut expected_shot_keys =
        fixture_string_list(&observed["screenshots_element"]["coding_keys"])?;
    expected_shot_keys.sort();

    // Assert
    assert_eq!(decode_error, Err(GetAppStateArgsError::InvalidArguments));
    assert_eq!(ERROR_INVALID_ARGS.len(), 143);
    assert_eq!(
        failure_value,
        json!({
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
            "error": "no target app",
        })
    );
    assert!(
        !failure_value
            .as_object()
            .is_some_and(|object| object.contains_key("error_code"))
    );
    assert_eq!(
        permission_value["recovery"],
        json!({
            "permission": "accessibility",
            "entrypoint": "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
            "retry_after": "1",
        })
    );
    assert_eq!(
        (
            production_result.ok,
            production_result.pid,
            production_result.app_bundle.as_str(),
            production_result.is_electron,
            production_result.has_cef,
            production_result.has_chromium_input_surface,
            production_result.node_count,
            production_result.truncated,
            production_result.has_more,
            production_result.next_offset,
        ),
        (
            true,
            42,
            "com.example.ada",
            true,
            true,
            true,
            2,
            false,
            true,
            Some(1),
        )
    );
    assert_eq!(
        (
            production_result.view,
            production_result.active_surface.as_deref(),
            production_result.active_surface_title.as_deref(),
            production_result.parent_window_id,
            production_result.is_modal,
        ),
        (
            Some(View::Interactive),
            Some("AXDialog"),
            Some("Surface"),
            Some(7),
            Some(true),
        )
    );
    assert_eq!(
        production_result
            .snapshot_id
            .as_deref()
            .map(cu_core::uds::is_uuid),
        Some(true)
    );
    assert!(
        production_result
            .tree_text
            .starts_with("# com.example.ada App State")
    );
    assert!(
        production_result
            .tree_text
            .contains("- active_surface: AXDialog")
    );
    assert!(
        production_result
            .tree_text
            .contains("- view: interactive (action targets and their labels; structured nodes retain the current observation scope)")
    );
    assert!(production_result.tree_text.contains("- AXButton Save"));
    assert!(production_result.tree_text.contains("  - AXButton Hello"));
    assert_eq!(production_value["ok"], json!(true));
    assert_eq!(production_value["pid"], json!(42));
    assert_eq!(production_value["app_bundle"], json!("com.example.ada"));
    assert_eq!(production_value["is_electron"], json!(true));
    assert_eq!(production_value["has_cef"], json!(true));
    assert_eq!(production_value["has_chromium_input_surface"], json!(true));
    assert_eq!(production_value["node_count"], json!(2));
    assert_eq!(production_value["truncated"], json!(false));
    assert_eq!(production_value["has_more"], json!(true));
    assert_eq!(production_value["next_offset"], json!(1));
    assert_eq!(production_value["view"], json!("interactive"));
    assert_eq!(production_value["active_surface"], json!("AXDialog"));
    assert_eq!(production_value["active_surface_title"], json!("Surface"));
    assert_eq!(production_value["parent_window_id"], json!(7));
    assert_eq!(production_value["is_modal"], json!(true));
    assert_eq!(
        production_value["snapshot_id"]
            .as_str()
            .map(cu_core::uds::is_uuid),
        Some(true)
    );
    assert_eq!(
        production_value["tree_text"],
        json!(production_result.tree_text)
    );
    assert_eq!(production_value.get("error_code"), None);
    assert_eq!(production_value.get("error"), None);
    assert_eq!(observed["top_level"]["coding_keys_count"], json!(44));
    assert_eq!(observed["top_level"]["struct_size_bytes"], json!(672));
    assert_eq!(expected_coding_keys.len(), 44);
    assert_eq!(
        keys_outside_fixture(&production_value, &expected_coding_keys)?,
        Vec::<String>::new()
    );
    assert_eq!(
        keys_outside_fixture(&failure_value, &expected_coding_keys)?,
        Vec::<String>::new()
    );
    assert_eq!(
        keys_outside_fixture(&permission_value, &expected_coding_keys)?,
        Vec::<String>::new()
    );
    assert_eq!(observed["nodes_element"]["element_field_count"], json!(14));
    assert_eq!(observed["nodes_element"]["coding_keys_count"], json!(14));
    assert_eq!(sorted_keys(&node_value)?, expected_node_keys);
    assert_eq!(
        node_value,
        json!({
            "index": 3,
            "path": [0, 1, 3],
            "role": "AXButton",
            "name": "Save",
            "value": "1",
            "description": "save button",
            "help": "save",
            "url": "https://example.test",
            "identifier": "save",
            "enabled": true,
            "focused": false,
            "actions": ["AXPress"],
            "interactive": true,
            "handle_key": "h-1",
        })
    );
    assert_eq!(
        minimal_node_value,
        json!({"index": 0, "actions": [], "interactive": false})
    );
    assert_eq!(
        observed["screenshots_element"]["element_field_count"],
        json!(11)
    );
    assert_eq!(
        observed["screenshots_element"]["coding_keys_count"],
        json!(11)
    );
    assert_eq!(sorted_keys(&shot_value)?, expected_shot_keys);
    assert_eq!(
        shot_value,
        json!({
            "id": "screenshot",
            "window_id": 7,
            "z_index": 1,
            "origin_x": 10.0,
            "origin_y": 20.0,
            "width": 300.0,
            "height": 200.0,
            "screenshot_width": 600,
            "screenshot_height": 400,
            "image_base64": "QQ==",
            "screenshot_detail": "high",
        })
    );
    assert_eq!(
        sorted_keys(&minimal_shot_value)?,
        vec![
            "height".to_owned(),
            "id".to_owned(),
            "origin_x".to_owned(),
            "origin_y".to_owned(),
            "screenshot_height".to_owned(),
            "screenshot_width".to_owned(),
            "width".to_owned(),
            "window_id".to_owned(),
            "z_index".to_owned(),
        ]
    );
    assert_eq!(observed["observation_scope"]["type"], json!("String?"));
    assert_eq!(observed["observation_scope"]["optional"], json!(true));
    assert_eq!(observed["observation_scope"]["value_format"], Value::Null);
    assert_eq!(
        observed["active_surface_payload"]["value_vocabulary"],
        Value::Null
    );
    let surface_fields: Vec<(String, String, bool)> =
        observed["active_surface_payload"]["result_fields"]
            .as_array()
            .ok_or_else(|| std::io::Error::other("active_surface result_fields"))?
            .iter()
            .map(|field| {
                Ok((
                    field["wire_key"]
                        .as_str()
                        .ok_or_else(|| std::io::Error::other("wire_key"))?
                        .to_owned(),
                    field["type"]
                        .as_str()
                        .ok_or_else(|| std::io::Error::other("type"))?
                        .to_owned(),
                    field["optional"]
                        .as_bool()
                        .ok_or_else(|| std::io::Error::other("optional"))?,
                ))
            })
            .collect::<Result<Vec<(String, String, bool)>, std::io::Error>>()?;
    assert_eq!(
        surface_fields,
        vec![
            ("active_surface".to_owned(), "String?".to_owned(), true),
            (
                "active_surface_title".to_owned(),
                "String?".to_owned(),
                true
            ),
            ("parent_window_id".to_owned(), "UInt32?".to_owned(), true),
            ("is_modal".to_owned(), "Bool?".to_owned(), true),
        ]
    );
    assert_eq!(
        observed["active_surface_payload"]["result_fields"][0]["source_field"],
        json!("AXTree.ActiveSurfaceMetadata.kind (String)")
    );
    assert_eq!(
        observed["active_surface_payload"]["result_fields"][1]["source_field"],
        json!("AXTree.ActiveSurfaceMetadata.title (String?)")
    );
    assert_eq!(
        observed["active_surface_payload"]["result_fields"][2]["source_field"],
        json!("AXTree.ActiveSurfaceMetadata.parentWindowID (UInt32?)")
    );
    assert_eq!(
        observed["active_surface_payload"]["result_fields"][3]["source_field"],
        json!("AXTree.ActiveSurfaceMetadata.isModal (Bool)")
    );
    assert_eq!(default_value.get("observation_scope"), None);
    assert_eq!(default_value.get("active_surface"), None);
    assert_eq!(default_value.get("active_surface_title"), None);
    assert_eq!(default_value.get("parent_window_id"), None);
    assert_eq!(default_value.get("is_modal"), None);
    Ok(())
}

#[test]
fn res06_drag_paths_envelope() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the RD-13/D-20 target envelope adds a top-level ok and carries
    // every recovered field; error is null on success and results are true.
    let success = cu_core::input::drag_paths::Result::success(vec![true, true], 42, Some(false));

    // Act
    let success_value = serde_json::to_value(&success)?;

    // Assert
    assert_eq!(
        success_value,
        json!({
            "ok": true,
            "error": null,
            "results": [true, true],
            "delivered": 2,
            "total": 2,
            "ms": 42,
            "cursor_in_window": false,
        })
    );
    assert_eq!(success_value["ok"], json!(true));

    // Arrange: cursor_in_window is optional and omitted when absent.
    let without_cursor = cu_core::input::drag_paths::Result::success(vec![true], 0, None);

    // Act
    let without_cursor_value = serde_json::to_value(&without_cursor)?;

    // Assert
    assert_eq!(
        without_cursor_value,
        json!({
            "ok": true,
            "error": null,
            "results": [true],
            "delivered": 1,
            "total": 1,
            "ms": 0,
        })
    );

    // Arrange: a failure carries error, results replicated false, delivered 0.
    let failure = cu_core::input::drag_paths::Result::failure(
        "paths[0]: hold_ms must be in 0...1000",
        2,
        7,
        Some(true),
    );

    // Act
    let failure_value = serde_json::to_value(&failure)?;

    // Assert
    assert_eq!(
        failure_value,
        json!({
            "ok": false,
            "error": "paths[0]: hold_ms must be in 0...1000",
            "results": [false, false],
            "delivered": 0,
            "total": 2,
            "ms": 7,
            "cursor_in_window": true,
        })
    );
    assert_eq!(failure_value["ok"], json!(false));
    Ok(())
}

const TARGET_PID: i32 = 42;
const INDEX: i64 = 5;
const ELEMENT: ElementHandle = ElementHandle(1);

fn present_select_text_host() -> select_text_host::MockHost {
    let mut host = select_text_host::MockHost::new();
    host.expect_cached_node()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(INDEX),
        )
        .times(1)
        .return_const(CachedNodeLookup::Present);
    host.expect_cached_element()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(INDEX),
        )
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_record_action()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(INDEX),
            mockall::predicate::eq(10_u8),
        )
        .times(1)
        .return_const(());
    host
}

#[test]
fn res07_select_text_echo() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let fixture = select_text_fixture()?;
    let observed = &fixture["observed"];
    let args: cu_core::tools::select_text::Args = serde_json::from_value(json!({
        "app": "Ada",
        "index": INDEX,
        "pid": TARGET_PID,
        "prefix": "pre",
        "selection": "text",
        "snapshot_id": "snap-1",
        "suffix": "post",
        "text": "hello",
    }))?;
    let request = SelectTextRequest::from_args(TARGET_PID, &args);
    let mut host = present_select_text_host();
    host.expect_resolve_element().times(0);
    host.expect_ax_set_selected_text_range().times(0);
    host.expect_ax_select_text()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(ELEMENT),
            mockall::predicate::eq(SelectTextSelection {
                text: "hello".to_owned(),
                prefix: Some("pre".to_owned()),
                suffix: Some("post".to_owned()),
                selection: cu_core::tools::select_text::Selection::Text,
            }),
        )
        .times(1)
        .return_const(Ok("selected".to_owned()));
    let cancel = Cancellation::new();
    let mut clock = select_text_clock::MockClock::new();
    clock.expect_now().times(0);
    let control = SelectTextControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let failure_shapes = observed["failure_envelope"]["failure_shapes"]
        .as_array()
        .ok_or_else(|| std::io::Error::other("failure_shapes"))?;
    let failure_json = |trigger: &str| -> Result<Value, Box<dyn std::error::Error>> {
        let shape = failure_shapes
            .iter()
            .find(|item| item["trigger"].as_str() == Some(trigger))
            .ok_or_else(|| std::io::Error::other(format!("missing failure shape {trigger}")))?;
        Ok(shape["json"].clone())
    };
    let no_text_request = SelectTextRequest {
        text: None,
        start: None,
        length: None,
        ..request.clone()
    };
    let mut no_text_host = present_select_text_host();
    no_text_host.expect_resolve_element().times(0);
    no_text_host.expect_ax_select_text().times(0);
    no_text_host.expect_ax_set_selected_text_range().times(0);
    let mut missing_host = select_text_host::MockHost::new();
    missing_host
        .expect_cached_node()
        .with(
            mockall::predicate::eq(TARGET_PID),
            mockall::predicate::eq(INDEX),
        )
        .times(1)
        .return_const(CachedNodeLookup::MissingSnapshot);
    missing_host.expect_cached_element().times(0);
    missing_host.expect_record_action().times(0);
    missing_host.expect_resolve_element().times(0);
    missing_host.expect_ax_select_text().times(0);
    missing_host.expect_ax_set_selected_text_range().times(0);

    // Act
    let result = select_text(&request, &host, &control);
    let result_value = serde_json::to_value(&result)?;
    let result_text = serde_json::to_string(&result)?;
    let no_text_result = select_text(&no_text_request, &no_text_host, &control);
    let missing_result = select_text(&request, &missing_host, &control);
    let bad_args_value = serde_json::to_value(ToolFailure::BadArgs.into_result())?;

    // Assert
    assert_eq!(request.snapshot_id.as_deref(), Some("snap-1"));
    assert_eq!(observed["handler"]["snapshot_id"]["decoded"], json!(true));
    assert_eq!(
        observed["handler"]["snapshot_id"]["read_by_handler"],
        json!(false)
    );
    assert_eq!(
        observed["handler"]["selected_text"]["emitted_on_success"],
        json!(false)
    );
    assert_eq!(
        observed["handler"]["selected_text"]["always_nil"],
        json!(true)
    );
    assert_eq!(result.selected_text, None);
    assert_eq!(result_value, observed["success_envelope"]["json"]);
    assert_eq!(
        result_text,
        observed["success_envelope"]["serialized"]
            .as_str()
            .ok_or_else(|| std::io::Error::other("serialized envelope"))?
    );
    assert_eq!(result_value, json!({"ok": true}));
    assert_eq!(
        observed["handler"]["schema_promise"]["echo_clause"],
        json!("Content selections echo selected_text.")
    );
    assert_eq!(
        observed["failure_envelope"]["general_shape"]["ok"],
        json!(false)
    );
    assert_eq!(
        bad_args_value,
        failure_json("malformed/missing body (JSON decode throws)")?
    );
    assert_eq!(
        serde_json::to_value(&missing_result)?,
        failure_json("cached index missing and snapshotIndexError returns nil")?
    );
    assert_eq!(
        serde_json::to_value(&no_text_result)?,
        failure_json("neither text nor complete start+length range")?
    );
    assert_eq!(
        cu_core::input::select_text::ERROR_SELECT_TEXT_ARGS,
        "select_text needs {text} or {start,length}"
    );
    assert_eq!(
        cu_core::input::select_text::ERROR_NO_CACHED_SNAPSHOT,
        "no cached snapshot \u{2014} call get_app_state first"
    );
    Ok(())
}

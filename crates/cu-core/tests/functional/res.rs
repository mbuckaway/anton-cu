// SPDX-License-Identifier: LicenseRef-Proprietary

//! Functional tests for the tool result envelopes.

use cu_core::result::PermissionRecovery;
use cu_core::tools::get_app_state::{
    ArgsError as GetAppStateArgsError, ERROR_INVALID_ARGS, Result as GetAppStateResult,
    from_arguments as get_app_state_from_arguments,
};
use cu_core::tools::get_window::{
    Args, ERROR_CODE_STALE_WINDOW, ERROR_WINDOW_ID_REQUIRED, Result as GetWindowResult,
    WindowIdError, from_arguments, validate_window_id,
};
use cu_core::tools::list_windows::WindowEntry;
use serde_json::{Map, json};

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
    let success = GetAppStateResult {
        ok: true,
        pid: 42,
        app_bundle: "com.example.ada".to_owned(),
        is_electron: true,
        node_count: 2,
        truncated: false,
        tree_text: "# com.example.ada App State".to_owned(),
        snapshot_id: Some("8421f7fb-16ea-4e68-81f9-ed13efbe45a1".to_owned()),
        has_more: false,
        next_offset: None,
        has_cef: false,
        has_chromium_input_surface: true,
        recovery: None,
        attachments: Vec::new(),
        error: None,
    };

    // Act
    let decode_error = get_app_state_from_arguments(&bad_mode);
    let failure_value = serde_json::to_value(&failure)?;
    let permission_value = serde_json::to_value(&permission)?;
    let success_value = serde_json::to_value(&success)?;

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
        success_value,
        json!({
            "ok": true,
            "pid": 42,
            "app_bundle": "com.example.ada",
            "is_electron": true,
            "node_count": 2,
            "truncated": false,
            "tree_text": "# com.example.ada App State",
            "snapshot_id": "8421f7fb-16ea-4e68-81f9-ed13efbe45a1",
            "has_more": false,
            "has_cef": false,
            "has_chromium_input_surface": true,
        })
    );
    Ok(())
}

#[test]
fn res06_drag_paths_envelope() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the RD-13/D-20 target envelope adds a top-level ok and carries
    // every recovered field; error is null on success and results are true.
    let success = cu_core::tools::drag_paths::Result::success(vec![true, true], 42, Some(false));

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
    let without_cursor = cu_core::tools::drag_paths::Result::success(vec![true], 0, None);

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
    let failure = cu_core::tools::drag_paths::Result::failure(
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

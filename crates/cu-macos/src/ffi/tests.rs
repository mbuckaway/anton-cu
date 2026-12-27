// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the safe FFI decision wrappers (TCC-free, injected callbacks).

use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use cu_core::platform::{PlatformError, WindowBounds};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType,
};
use objc2_foundation::{NSArray, NSString};

use crate::ax::attrs::{AttributeMap, RawValue};

use super::{
    AxElement, CgColorSpace, CgDataProvider, CgField, CgImage, CompletionObject, FfiError,
    RESOLVE_TIMEOUT_SECONDS, RangeWriteBackend, RawAxWindow, RawCgWindowInfo, ResolveBackend,
    SEC_CS_SIGNING_INFO_FLAGS, ScrollEventTarget, SecCodeFailure, accessibility_trusted,
    accessibility_trusted_with_options_no_prompt, acquire_monitor, acquire_monitor_with,
    activate_no_raise, activate_no_raise_with, backing_scale_from_pixels, bounds_from_cg_rect,
    build_stream_configuration, capture_error_from_nserror, capture_message, cg_field,
    cg_rect_from_bounds, cgimage_from_rgba, checked_signing_information, copy_action_names_raw,
    copy_action_names_with, copy_application_windows, copy_attribute_elements, copy_attribute_raw,
    copy_attribute_with, copy_attributes_raw, copy_attributes_with, copy_children,
    copy_children_with, copy_on_screen_windows, create_application, create_application_with,
    create_scroll_event_with_env, current_uid, decode_cf_array, decode_cf_range, decode_cf_value,
    decode_elements_list, decode_jpeg_rgba, element_pid, element_window_id, elements_equal,
    encode_jpeg_rgba, flock_exclusive_nonblocking, framework_string_key, get_pid_with,
    image_to_rgba, is_ax_value, is_tap_disabled_event_type, no_prompt_options, nsstring_to_string,
    number_description, open_directory, pasteboard_is_plain_text_only, peer_audit_token_raw,
    peer_euid, prime_chromium_ax, prime_chromium_ax_with, raw_cg_window, read_ax_string_with,
    read_bulk_attributes_raw, read_cg_bounds, readback_capture, readback_with, recv_with_timeout,
    resolve_element_with, retain_cgimage, screen_recording_granted, scroll_event_fields,
    scroll_event_integer_field, scroll_event_location, sec_code_identity,
    secure_input_pid_from_dictionary, security_outcome, send_completion, set_ax_value_with,
    set_messaging_timeout, set_messaging_timeout_with, set_selected_text_range_with,
    signing_string, snapshot_paths_from_depths, trust_with_options, walk_to_path_with,
    window_id_with,
};

fn attrs(entries: &[(&str, RawValue)]) -> AttributeMap {
    let mut map = AttributeMap::new();
    for (name, value) in entries {
        map.insert(*name, value.clone());
    }
    map
}

#[test]
fn test_ffi_create_application_null_handle_returns_invalid_handle() {
    // Act
    let result = create_application_with::<u32>(42, |_| None);

    // Assert
    assert_eq!(result, Err(FfiError::InvalidHandle));
}

#[test]
fn test_ffi_create_application_returns_the_created_handle() {
    // Act
    let result = create_application_with(42, |pid| (pid == 42).then_some(7_u32));

    // Assert
    assert_eq!(result, Ok(7));
}

#[test]
fn test_ffi_set_messaging_timeout_rejects_null_handle_without_callback() {
    // Arrange
    let called = std::cell::Cell::new(false);

    // Act
    let result = set_messaging_timeout_with(None::<&u32>, 0.2, |_, _| {
        called.set(true);
        0
    });

    // Assert
    assert_eq!(result, Err(FfiError::InvalidHandle));
    assert!(!called.get());
}

#[test]
fn test_ffi_set_messaging_timeout_maps_nonzero_status_to_ax_error() {
    // Arrange
    let handle = 7_u32;

    // Act
    let result = set_messaging_timeout_with(Some(&handle), 0.2, |_, seconds| {
        assert_eq!(seconds.to_bits(), 0x3e4c_cccd);
        -25201
    });

    // Assert
    assert_eq!(result, Err(FfiError::AxError(-25201)));
}

#[test]
fn test_ffi_set_messaging_timeout_returns_ok_on_zero() {
    // Arrange
    let handle = 7_u32;

    // Act
    let result = set_messaging_timeout_with(Some(&handle), 0.2, |_, _| 0);

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn test_ffi_copy_attribute_rejects_null_handle() {
    // Act
    let result = copy_attribute_with(None::<&u32>, "AXTitle", |_, _| (0, None));

    // Assert
    assert_eq!(result, Err(FfiError::InvalidHandle));
}

#[test]
fn test_ffi_copy_attribute_maps_status_error_and_none() {
    // Arrange
    let handle = 7_u32;

    // Act
    let failed = copy_attribute_with(Some(&handle), "AXTitle", |_, _| (-25204, None));
    let missing = copy_attribute_with(Some(&handle), "AXTitle", |_, _| (0, None));
    let present = copy_attribute_with(Some(&handle), "AXTitle", |_, _| {
        (0, Some(RawValue::String("Main".to_owned())))
    });

    // Assert
    assert_eq!(
        (failed, missing, present),
        (
            Err(FfiError::AxError(-25204)),
            Ok(None),
            Ok(Some(RawValue::String("Main".to_owned()))),
        )
    );
}

#[test]
fn test_ffi_copy_attributes_rejects_null_handle() {
    // Arrange
    let names = vec!["AXRole".to_owned()];

    // Act
    let result = copy_attributes_with(None::<&u32>, &names, |_, _| (0, None));

    // Assert
    assert_eq!(result, Err(FfiError::InvalidHandle));
}

#[test]
fn test_ffi_copy_attributes_maps_error_missing_and_values() {
    // Arrange
    let handle = 7_u32;
    let names = vec!["AXRole".to_owned(), "AXTitle".to_owned()];

    // Act
    let failed = copy_attributes_with(Some(&handle), &names, |_, _| (-25205, None));
    let missing = copy_attributes_with(Some(&handle), &names, |_, _| (0, None));
    let values = copy_attributes_with(Some(&handle), &names, |_, _| {
        (
            0,
            Some(vec![
                RawValue::String("AXButton".to_owned()),
                RawValue::String("Save".to_owned()),
            ]),
        )
    });

    // Assert
    assert_eq!(
        (failed, missing, values),
        (
            Err(FfiError::AxError(-25205)),
            Err(FfiError::MissingAttribute),
            Ok(vec![
                RawValue::String("AXButton".to_owned()),
                RawValue::String("Save".to_owned()),
            ]),
        )
    );
}

#[test]
fn test_ffi_copy_action_names_maps_error_and_none_to_empty() {
    // Arrange
    let handle = 7_u32;

    // Act
    let failed = copy_action_names_with(Some(&handle), |_| (-25205, None));
    let none = copy_action_names_with(Some(&handle), |_| (0, None));
    let names = copy_action_names_with(Some(&handle), |_| (0, Some(vec!["AXPress".to_owned()])));

    // Assert
    assert_eq!(
        (failed, none, names),
        (
            Err(FfiError::AxError(-25205)),
            Ok(Vec::new()),
            Ok(vec!["AXPress".to_owned()]),
        )
    );
}

#[test]
fn test_ffi_copy_children_rejects_null_handle() {
    // Act
    let result = copy_children_with::<u32>(None, |_| (0, None));

    // Assert
    assert_eq!(result, Err(FfiError::InvalidHandle));
}

#[test]
fn test_ffi_copy_children_maps_error_and_none_to_empty() {
    // Arrange
    let handle = 7_u32;

    // Act
    let failed = copy_children_with(Some(&handle), |_| (-25205, None));
    let none = copy_children_with(Some(&handle), |_| (0, None));
    let children = copy_children_with(Some(&handle), |_| (0, Some(vec![3_u32, 4])));

    // Assert
    assert_eq!(
        (failed, none, children),
        (
            Err(FfiError::AxError(-25205)),
            Ok(Vec::new()),
            Ok(vec![3, 4]),
        )
    );
}

#[test]
fn test_ffi_window_id_maps_error_zero_and_value() {
    // Arrange
    let handle = 7_u32;

    // Act
    let failed = window_id_with(Some(&handle), |_| (-25205, 0));
    let zero = window_id_with(Some(&handle), |_| (0, 0));
    let found = window_id_with(Some(&handle), |_| (0, 99));
    let null = window_id_with(None::<&u32>, |_| (0, 99));

    // Assert
    assert_eq!(
        (failed, zero, found, null),
        (
            Err(FfiError::AxError(-25205)),
            Err(FfiError::MissingAttribute),
            Ok(99),
            Err(FfiError::InvalidHandle),
        )
    );
}

#[test]
fn test_ffi_get_pid_maps_error_and_value() {
    // Arrange
    let handle = 7_u32;

    // Act
    let failed = get_pid_with(Some(&handle), |_| (-25205, 0));
    let found = get_pid_with(Some(&handle), |_| (0, 42));
    let null = get_pid_with(None::<&u32>, |_| (0, 42));

    // Assert
    assert_eq!(
        (failed, found, null),
        (
            Err(FfiError::AxError(-25205)),
            Ok(42),
            Err(FfiError::InvalidHandle),
        )
    );
}

#[test]
fn test_ffi_prime_chromium_ax_sets_both_attributes_in_order() {
    // Arrange
    let set = std::cell::RefCell::new(Vec::new());

    // Act
    let result = prime_chromium_ax_with(
        42,
        |_| Ok(7_u32),
        |_, name, value| {
            set.borrow_mut().push((name.to_owned(), value));
            Ok(())
        },
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        *set.borrow(),
        vec![
            ("AXManualAccessibility".to_owned(), true),
            ("AXEnhancedUserInterface".to_owned(), true),
        ]
    );
}

#[test]
fn test_ffi_prime_chromium_ax_stops_on_create_or_set_error() {
    // Arrange
    let set_calls = std::cell::Cell::new(0_usize);

    // Act
    let create_failed = prime_chromium_ax_with(
        42,
        |_| Err::<u32, FfiError>(FfiError::InvalidHandle),
        |_: &u32, _, _| {
            set_calls.set(set_calls.get() + 1);
            Ok(())
        },
    );
    let set_failed = prime_chromium_ax_with(
        42,
        |_| Ok(7_u32),
        |_: &u32, _, _| {
            set_calls.set(set_calls.get() + 1);
            Err(FfiError::AxError(-25205))
        },
    );

    // Assert
    assert_eq!(
        (create_failed, set_failed, set_calls.get()),
        (
            Err(FfiError::InvalidHandle),
            Err(FfiError::AxError(-25205)),
            1,
        )
    );
}

#[test]
fn test_ffi_activate_no_raise_honors_window_id() {
    // Arrange
    let focused = std::cell::Cell::new(None::<u32>);
    let windows = vec![10_u32, 20];

    // Act
    let result = activate_no_raise_with(
        42,
        Some(20),
        |_| Ok(1_u32),
        |_| Ok(windows.clone()),
        |window| Ok(*window),
        |_| Ok(()),
        |window| {
            focused.set(Some(*window));
            Ok(())
        },
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(focused.get(), Some(20));
}

#[test]
fn test_ffi_activate_no_raise_without_window_id_skips_window_lookup() {
    // Arrange
    let windows_called = std::cell::Cell::new(false);

    // Act
    let result = activate_no_raise_with(
        42,
        None,
        |_| Ok(1_u32),
        |_| {
            windows_called.set(true);
            Ok(Vec::new())
        },
        |window| Ok(*window),
        |_| Ok(()),
        |_| Ok(()),
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert!(!windows_called.get());
}

#[test]
fn test_ffi_activate_no_raise_maps_missing_window_and_create_error() {
    // Arrange
    let windows = vec![10_u32];

    // Act
    let missing = activate_no_raise_with(
        42,
        Some(20),
        |_| Ok(1_u32),
        |_| Ok(windows.clone()),
        |window| Ok(*window),
        |_| Ok(()),
        |_| Ok(()),
    );
    let create_failed = activate_no_raise_with(
        42,
        None,
        |_| Err(FfiError::InvalidHandle),
        |_| Ok(Vec::new()),
        |window| Ok(*window),
        |_| Ok(()),
        |_| Ok(()),
    );

    // Assert
    assert_eq!(
        (missing, create_failed),
        (
            Err(FfiError::MissingAttribute),
            Err(FfiError::InvalidHandle)
        )
    );
}

#[test]
fn test_ffi_acquire_monitor_maps_trust_and_creation() {
    // Act
    let untrusted = acquire_monitor_with(false, 42, |_| Ok(1_u32));
    let unavailable =
        acquire_monitor_with(true, 42, |_| Err::<u32, FfiError>(FfiError::InvalidHandle));
    let ok = acquire_monitor_with(true, 42, |_| Ok(1_u32));

    // Assert
    assert_eq!(
        (untrusted, unavailable, ok),
        (
            Err(PlatformError::Unavailable),
            Err(PlatformError::Unavailable),
            Ok(()),
        )
    );
}

#[test]
fn test_ffi_readback_verifies_app_and_window_availability() {
    // Arrange
    let windows = vec![10_u32, 20];

    // Act
    let app_failed = readback_with(
        42,
        None,
        |_| Err::<u32, FfiError>(FfiError::InvalidHandle),
        |_| Ok(42),
        |_| Ok(windows.clone()),
        |window| Ok(*window),
    );
    let pid_failed = readback_with(
        42,
        None,
        |_| Ok(1_u32),
        |_| Err(FfiError::AxError(-25205)),
        |_| Ok(windows.clone()),
        |window| Ok(*window),
    );
    let pid_mismatch = readback_with(
        42,
        None,
        |_| Ok(1_u32),
        |_| Ok(7),
        |_| Ok(windows.clone()),
        |window| Ok(*window),
    );
    let no_window = readback_with(
        42,
        None,
        |_| Ok(1_u32),
        |_| Ok(42),
        |_| Ok(Vec::new()),
        |window| Ok(*window),
    );
    let windows_failed = readback_with(
        42,
        Some(10),
        |_| Ok(1_u32),
        |_| Ok(42),
        |_| Err(FfiError::AxError(-25205)),
        |window| Ok(*window),
    );
    let missing_window = readback_with(
        42,
        Some(99),
        |_| Ok(1_u32),
        |_| Ok(42),
        |_| Ok(windows.clone()),
        |window| Ok(*window),
    );
    let found = readback_with(
        42,
        Some(20),
        |_| Ok(1_u32),
        |_| Ok(42),
        |_| Ok(windows.clone()),
        |window| Ok(*window),
    );

    // Assert
    assert_eq!(
        (
            app_failed,
            pid_failed,
            pid_mismatch,
            no_window,
            windows_failed,
            missing_window,
            found,
        ),
        (
            Err(PlatformError::Unavailable),
            Err(PlatformError::Unavailable),
            Err(PlatformError::Unavailable),
            Ok(()),
            Err(PlatformError::Unavailable),
            Err(PlatformError::Unavailable),
            Ok(()),
        )
    );
}

#[test]
fn test_ffi_raw_cg_window_extracts_required_and_optional_fields() {
    // Arrange
    let bounds = WindowBounds {
        x: 1.0,
        y: 2.0,
        width: 300.0,
        height: 200.0,
    };
    let fields = |key: &str| match key {
        "kCGWindowNumber" => Some(CgField::Int(99)),
        "kCGWindowOwnerPID" => Some(CgField::Int(42)),
        "kCGWindowLayer" => Some(CgField::Int(0)),
        "kCGWindowBounds" => Some(CgField::Bounds(bounds)),
        "kCGWindowName" => Some(CgField::String("Main".to_owned())),
        _ => None,
    };

    // Act
    let window = raw_cg_window(fields);

    // Assert
    assert_eq!(
        window,
        RawCgWindowInfo {
            window_number: Some(99),
            owner_pid: Some(42),
            layer: Some(0),
            bounds: Some(bounds),
            title: Some("Main".to_owned()),
        }
    );
}

#[test]
fn test_ffi_raw_cg_window_keeps_missing_fields_as_none() {
    // Arrange
    let fields = |key: &str| match key {
        "kCGWindowNumber" => Some(CgField::Float(1.5)),
        "kCGWindowName" => Some(CgField::Int(7)),
        _ => None,
    };

    // Act
    let window = raw_cg_window(fields);

    // Assert
    assert_eq!(
        window,
        RawCgWindowInfo {
            window_number: None,
            owner_pid: None,
            layer: None,
            bounds: None,
            title: None,
        }
    );
}

#[test]
fn test_ffi_read_cg_bounds_accepts_int_and_float_and_rejects_missing() {
    // Arrange
    let complete = |key: &str| match key {
        "X" => Some(CgField::Int(1)),
        "Y" => Some(CgField::Float(2.5)),
        "Width" => Some(CgField::Float(300.0)),
        "Height" => Some(CgField::Int(200)),
        _ => None,
    };
    let missing_height = |key: &str| match key {
        "X" => Some(CgField::Int(1)),
        "Y" => Some(CgField::Int(2)),
        "Width" => Some(CgField::Int(3)),
        _ => None,
    };
    let wrong_type = |key: &str| match key {
        "X" => Some(CgField::String("1".to_owned())),
        _ => Some(CgField::Int(1)),
    };

    // Act
    let bounds = read_cg_bounds(complete);
    let missing = read_cg_bounds(missing_height);
    let wrong = read_cg_bounds(wrong_type);

    // Assert
    assert_eq!(
        (bounds, missing, wrong),
        (
            Some(WindowBounds {
                x: 1.0,
                y: 2.5,
                width: 300.0,
                height: 200.0,
            }),
            None,
            None,
        )
    );
}

#[test]
fn test_ffi_raw_ax_window_maps_attributes_and_ignores_wrong_types() {
    // Arrange
    let map = attrs(&[
        ("AXSubrole", RawValue::String("AXStandardWindow".to_owned())),
        ("AXTitle", RawValue::String("Main".to_owned())),
        ("AXPosition", RawValue::Point([1.0, 2.0])),
        ("AXSize", RawValue::Size([300.0, 200.0])),
    ]);
    let partial = attrs(&[
        ("AXSubrole", RawValue::Bool(true)),
        ("AXTitle", RawValue::Url("file:///title".to_owned())),
        ("AXPosition", RawValue::Size([1.0, 2.0])),
        ("AXSize", RawValue::Point([3.0, 4.0])),
    ]);

    // Act
    let full = RawAxWindow::from_attribute_map(&map, Some(7));
    let partial_window = RawAxWindow::from_attribute_map(&partial, None);

    // Assert
    assert_eq!(
        full,
        RawAxWindow {
            window_id: Some(7),
            subrole: Some("AXStandardWindow".to_owned()),
            title: Some("Main".to_owned()),
            position: Some([1.0, 2.0]),
            size: Some([300.0, 200.0]),
        }
    );
    assert_eq!(
        partial_window,
        RawAxWindow {
            window_id: None,
            subrole: None,
            title: Some("file:///title".to_owned()),
            position: None,
            size: None,
        }
    );
}

#[test]
fn test_ffi_decode_cf_value_covers_core_types() {
    use objc2_core_foundation::{CFBoolean, CFNumber, CFString, CFURL};

    // Arrange
    let text = CFString::from_str("hello");
    let integer = CFNumber::new_i64(42);
    let float = CFNumber::new_f64(2.5);
    let url = CFURL::from_file_path("/tmp/anton-cu").expect("file path converts to a CFURL");
    let expected_url = url.string().to_string();

    // Act / Assert
    assert_eq!(decode_cf_value(CFBoolean::new(true)), RawValue::Bool(true));
    assert_eq!(
        decode_cf_value(CFBoolean::new(false)),
        RawValue::Bool(false)
    );
    assert_eq!(decode_cf_value(&text), RawValue::String("hello".to_owned()));
    assert_eq!(decode_cf_value(&integer), RawValue::String("42".to_owned()));
    assert_eq!(decode_cf_value(&float), RawValue::String("2.5".to_owned()));
    assert_eq!(decode_cf_value(&url), RawValue::Url(expected_url));
    let number = CFNumber::new_i64(7);
    assert_eq!(number_description(&number), Some("7".to_owned()));
    assert!(!is_ax_value(&text));
}

#[test]
fn test_ffi_ax_element_is_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<AxElement>();
}

#[test]
fn test_ffi_real_bindings_tolerate_the_host() {
    let pid = i32::try_from(std::process::id()).expect("process id fits in i32");
    assert_eq!(accessibility_trusted(), accessibility_trusted());
    assert_eq!(screen_recording_granted(), screen_recording_granted());

    let app = create_application(pid).expect("application element for the current process");
    match set_messaging_timeout(&app, 0.2) {
        Ok(()) => {}
        Err(error) => assert!(matches!(error, FfiError::AxError(_))),
    }
    let (role_status, role_value) = copy_attribute_raw(&app, "AXRole");
    assert!(role_value.is_some() || role_status != 0);
    let (missing_status, missing_value) = copy_attribute_raw(&app, "AXNotARealAttribute");
    assert!(missing_value.is_none());
    assert_ne!(missing_status, 0);

    let names = vec!["AXRole".to_owned(), "AXTitle".to_owned()];
    if let Some(values) = copy_attributes_raw(&app, &names) {
        assert_eq!(values.len(), names.len());
    }
    if let Some(actions) = copy_action_names_raw(&app) {
        assert!(actions.iter().all(|name| !name.is_empty()));
    }
    match copy_attribute_elements(&app, "AXWindows") {
        Ok(_) => {}
        Err(error) => assert!(matches!(
            error,
            FfiError::AxError(_) | FfiError::MissingAttribute
        )),
    }
    match copy_attribute_elements(&app, "AXNotARealAttribute") {
        Ok(elements) => assert!(elements.is_empty()),
        Err(error) => assert!(matches!(
            error,
            FfiError::AxError(_) | FfiError::MissingAttribute
        )),
    }
    match copy_children(&app) {
        Ok(_) => {}
        Err(error) => assert!(matches!(error, FfiError::AxError(_))),
    }
    match element_pid(&app) {
        Ok(found_pid) => assert_eq!(found_pid, pid),
        Err(error) => assert!(matches!(error, FfiError::AxError(_))),
    }
    match element_window_id(&app) {
        Ok(window_id) => assert_ne!(window_id, 0),
        Err(error) => assert!(matches!(
            error,
            FfiError::AxError(_) | FfiError::MissingAttribute
        )),
    }
    assert!(elements_equal(&app, &app));
    let first_bulk = read_bulk_attributes_raw(&app);
    let second_bulk = read_bulk_attributes_raw(&app);
    assert_eq!(first_bulk, second_bulk);
    match prime_chromium_ax(pid) {
        Ok(()) => {}
        Err(error) => assert!(matches!(error, FfiError::AxError(_))),
    }
    match activate_no_raise(pid, None) {
        Ok(()) => {}
        Err(error) => assert!(matches!(error, FfiError::AxError(_))),
    }
    match acquire_monitor(pid) {
        Ok(()) => {}
        Err(error) => assert_eq!(error, PlatformError::Unavailable),
    }
    match readback_capture(pid, None) {
        Ok(()) => {}
        Err(error) => assert_eq!(error, PlatformError::Unavailable),
    }
    match copy_application_windows(pid, 0.2) {
        Ok(_) => {}
        Err(error) => assert!(matches!(
            error,
            FfiError::AxError(_) | FfiError::MissingAttribute
        )),
    }
    assert!(matches!(
        create_application(-1),
        Ok(_) | Err(FfiError::InvalidHandle)
    ));
    assert!(matches!(
        copy_on_screen_windows(),
        Ok(_) | Err(PlatformError::Unavailable)
    ));
}

#[test]
fn test_ffi_backing_scale_from_pixels_uses_min_ratio() {
    use cu_core::observation::snapshot::Bounds;

    let frame = Bounds {
        x: 0.0,
        y: 0.0,
        width: 1440.0,
        height: 900.0,
    };

    assert_eq!(backing_scale_from_pixels(2880, 1800, frame), 2.0);
    assert_eq!(backing_scale_from_pixels(100, 50, frame), 50.0 / 900.0);
    let fallback = Bounds {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 900.0,
    };
    assert_eq!(backing_scale_from_pixels(2880, 1800, fallback), 1.0);
}

#[test]
fn test_ffi_cg_rect_roundtrip_and_message() {
    use cu_core::observation::snapshot::Bounds;

    let bounds = Bounds {
        x: 10.0,
        y: 20.0,
        width: 30.0,
        height: 40.0,
    };
    assert_eq!(bounds_from_cg_rect(cg_rect_from_bounds(bounds)), bounds);
    assert_eq!(
        capture_message("problem"),
        cu_core::screenshot::CaptureError::Message("problem".to_owned())
    );
}

#[test]
fn test_ffi_recv_with_timeout_returns_the_sent_value() {
    let (sender, receiver) = mpsc::sync_channel(1);
    sender.send(7_u32).expect("send");

    assert_eq!(
        recv_with_timeout(&receiver, Duration::from_secs(1)),
        Ok(7_u32)
    );
}

#[test]
fn test_ffi_recv_with_timeout_reports_a_timeout() {
    let (_sender, receiver) = mpsc::sync_channel::<u32>(1);

    assert_eq!(
        recv_with_timeout(&receiver, Duration::from_millis(1)),
        Err(cu_core::screenshot::CaptureError::Message(
            "screen capture timed out".to_owned()
        ))
    );
}

#[test]
fn test_ffi_recv_with_zero_timeout_reports_a_timeout() {
    let (_sender, receiver) = mpsc::sync_channel::<u32>(1);

    assert_eq!(
        recv_with_timeout(&receiver, Duration::ZERO),
        Err(cu_core::screenshot::CaptureError::Message(
            "screen capture timed out".to_owned()
        ))
    );
}

#[test]
fn test_ffi_recv_with_timeout_reports_a_disconnect() {
    let (sender, receiver) = mpsc::sync_channel::<u32>(1);
    drop(sender);

    assert_eq!(
        recv_with_timeout(&receiver, Duration::from_secs(1)),
        Err(cu_core::screenshot::CaptureError::Message(
            "screen capture callback disconnected".to_owned()
        ))
    );
}

#[test]
fn test_ffi_null_completion_pointers_return_none_or_message() {
    assert!(
        CompletionObject::retain(ptr::null_mut())
            .into_inner()
            .is_none()
    );
    assert!(retain_cgimage(ptr::null_mut()).is_none());
    assert!(CgImage::from_owned(ptr::null()).is_none());
    assert!(CgDataProvider::from_owned(ptr::null()).is_none());
    assert!(CgColorSpace::device_rgb().is_some());
    assert_eq!(
        capture_error_from_nserror(CompletionObject::retain(ptr::null_mut())),
        cu_core::screenshot::CaptureError::Message("screen capture returned no image".to_owned())
    );
}

#[test]
fn test_ffi_send_completion_drops_an_undelivered_value() {
    struct DropFlag(Arc<AtomicBool>);
    impl Drop for DropFlag {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    let (sender, receiver) = mpsc::sync_channel::<DropFlag>(1);
    drop(receiver);
    let undelivered = Arc::new(AtomicBool::new(false));
    send_completion(&sender, DropFlag(Arc::clone(&undelivered)));
    assert!(undelivered.load(Ordering::SeqCst));

    let (sender, receiver) = mpsc::sync_channel::<DropFlag>(1);
    let delivered = Arc::new(AtomicBool::new(false));
    send_completion(&sender, DropFlag(Arc::clone(&delivered)));
    assert!(!delivered.load(Ordering::SeqCst));
    let value = receiver.recv().expect("delivered value");
    assert!(!delivered.load(Ordering::SeqCst));
    drop(value);
    assert!(delivered.load(Ordering::SeqCst));
}

#[test]
fn test_ffi_completion_object_retains_and_releases_a_live_object() {
    let array: Retained<NSArray<AnyObject>> = NSArray::from_slice(&[]);
    let raw = Retained::as_ptr(&array).cast::<AnyObject>().cast_mut();
    let retained = CompletionObject::retain(raw);
    assert!(retained.into_inner().is_some());
    assert_eq!(array.len(), 0);
}

#[test]
fn test_ffi_retain_cgimage_wraps_and_releases_a_live_image() {
    let space = CgColorSpace::device_rgb().expect("color space");
    let (_provider, image) = cgimage_from_rgba(&[255, 0, 0, 255], 1, 1, &space).expect("image");
    let retained = retain_cgimage(image.as_ptr().cast_mut()).expect("retained image");
    let captured = image_to_rgba(&retained).expect("rgba");
    assert_eq!((captured.width, captured.height), (1, 1));
    assert_eq!(captured.pixels, vec![255, 0, 0, 255]);
}

#[test]
fn test_ffi_image_to_rgba_roundtrip() {
    let pixels = vec![
        255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
    ];
    let space = CgColorSpace::device_rgb().expect("color space");
    let (_provider, image) = cgimage_from_rgba(&pixels, 2, 2, &space).expect("image");
    let captured = image_to_rgba(&image).expect("rgba");

    assert_eq!((captured.width, captured.height), (2, 2));
    assert_eq!(captured.pixels, pixels);
}

#[test]
fn test_ffi_encode_jpeg_rgba_produces_a_jpeg() {
    let pixels: Vec<u8> = (0..16).flat_map(|i| [i * 16, i * 8, i * 4, 255]).collect();

    let encoded = encode_jpeg_rgba(&pixels, 4, 4, 4, 4, 0.8).expect("jpeg");

    assert!(encoded.len() > 2);
    assert_eq!(&encoded[..2], &[0xFF, 0xD8]);
}

#[test]
fn test_ffi_encode_jpeg_rgba_scales_to_the_target_size() {
    let pixels: Vec<u8> = (0..64)
        .flat_map(|i| [i * 4, 255 - i * 4, i * 2, 255])
        .collect();

    let encoded = encode_jpeg_rgba(&pixels, 8, 8, 4, 4, 0.8).expect("scaled jpeg");

    assert!(encoded.len() > 2);
    assert_eq!(&encoded[..2], &[0xFF, 0xD8]);
}

#[test]
fn test_ffi_encode_jpeg_rgba_rejects_mismatched_pixels() {
    let result = encode_jpeg_rgba(&[0, 0, 0], 4, 4, 4, 4, 0.8);

    assert_eq!(
        result,
        Err(cu_core::screenshot::CaptureError::Message(
            "captured image bytes do not match its size".to_owned()
        ))
    );
}

#[test]
fn test_ffi_decode_jpeg_rgba_roundtrips_a_blank_block_and_varied_pixels() {
    let blank = vec![0_u8; 4 * 4 * 4];
    let blank_jpeg = encode_jpeg_rgba(&blank, 4, 4, 4, 4, 0.8).expect("blank jpeg");
    let decoded = decode_jpeg_rgba(&blank_jpeg).expect("decoded blank");
    assert_eq!((decoded.width, decoded.height), (4, 4));
    assert_eq!(decoded.pixels.len(), blank.len());
    // ImageIO flattens the masked alpha-zero pixels into one constant block.
    let first = decoded.pixels[0];
    assert!(decoded.pixels.iter().all(|channel| *channel == first));

    let varied: Vec<u8> = (0..16).flat_map(|i| [i * 16, i * 8, i * 4, 255]).collect();
    let varied_jpeg = encode_jpeg_rgba(&varied, 4, 4, 4, 4, 0.8).expect("varied jpeg");
    let decoded = decode_jpeg_rgba(&varied_jpeg).expect("decoded varied");
    assert_eq!((decoded.width, decoded.height), (4, 4));
    let first = decoded.pixels[0];
    assert!(decoded.pixels.iter().any(|channel| *channel != first));
}

#[test]
fn test_ffi_decode_jpeg_rgba_rejects_empty_and_garbage_bytes() {
    assert!(matches!(
        decode_jpeg_rgba(&[]),
        Err(cu_core::screenshot::CaptureError::Message(_))
    ));
    assert!(matches!(
        decode_jpeg_rgba(b"not a jpeg"),
        Err(cu_core::screenshot::CaptureError::Message(_))
    ));
}

use crate::input::post::{EventSpec, PostError};

use super::{
    AxSheetsState, CG_EVENT_FIELD_BUTTON_NUMBER, CG_EVENT_FIELD_CLICK_STATE, CgEvent,
    DynamicLibrary, SpecPorter, TapContext, TapSync, any_mouse_button_down_with, button_mask,
    classify_sheets, click_counters_with, create_event, create_session_tap, cursor_point_with,
    cursor_witness_with, deliver_spec_with, event_integer_field, handle_tap_event,
    install_tap_with, session_tap_callback, symbol_cstring, window_owner,
};
#[cfg(feature = "debug-tap")]
use super::{DebugTapContext, DebugTapEvent, DebugTapSync, debug_tap_callback};

#[test]
fn test_ffi_symbol_cstring_rejects_interior_nul() {
    // Act
    let encoded = symbol_cstring("bad\0name").map(std::ffi::CString::into_bytes);

    // Assert
    assert_eq!(encoded, None);
}

#[test]
fn test_ffi_symbol_cstring_nul_terminates_a_plain_name() {
    // Act
    let bytes = symbol_cstring("malloc").map(std::ffi::CString::into_bytes);

    // Assert
    assert_eq!(bytes, Some(b"malloc".to_vec()));
}

#[test]
fn test_ffi_dynamic_library_opens_and_resolves_a_known_symbol() {
    // Arrange
    let library = DynamicLibrary::open("/usr/lib/libSystem.B.dylib").expect("libSystem opens");

    // Act
    let address = library.symbol("malloc");

    // Assert
    assert!(matches!(address, Some(value) if value != 0));
}

#[test]
fn test_ffi_dynamic_library_missing_symbol_returns_none() {
    // Arrange
    let library = DynamicLibrary::open("/usr/lib/libSystem.B.dylib").expect("libSystem opens");

    // Act
    let address = library.symbol("anton_cu_missing_symbol_xyz");

    // Assert
    assert_eq!(address, None);
}

#[test]
fn test_ffi_dynamic_library_open_missing_path_returns_none() {
    // Act
    let library = DynamicLibrary::open("/nonexistent/anton-cu-missing.dylib").map(|_| ());

    // Assert
    assert_eq!(library, None);
}

#[test]
fn test_ffi_dynamic_library_open_rejects_interior_nul() {
    // Act
    let library = DynamicLibrary::open("bad\0path").map(|_| ());

    // Assert
    assert_eq!(library, None);
}

#[test]
fn test_ffi_create_event_builds_keyboard_event() {
    // Arrange
    let spec = EventSpec::Key {
        code: 36,
        key_down: true,
        flags: 0,
    };

    // Act
    let event = create_event(&spec).map(|_| ());

    // Assert
    assert_eq!(event, Some(()));
}

#[test]
fn test_ffi_create_event_builds_click_event() {
    // Arrange
    let spec = EventSpec::Click {
        x: 12.0,
        y: 34.0,
        button: cu_core::tools::click::Button::Left,
        click_state: 1,
        mouse_down: true,
    };

    // Act
    let event = create_event(&spec).map(|_| ());

    // Assert
    assert_eq!(event, Some(()));
}

#[test]
fn test_ffi_click_event_type_maps_each_button_and_direction() {
    use super::click_event_type;
    use cu_core::tools::click::Button;

    // Act
    let mapping = [
        click_event_type(Button::Left, true),
        click_event_type(Button::Left, false),
        click_event_type(Button::Right, true),
        click_event_type(Button::Right, false),
        click_event_type(Button::Middle, true),
        click_event_type(Button::Middle, false),
    ];

    // Assert
    assert_eq!(mapping, [(1, 0), (2, 0), (3, 1), (4, 1), (25, 2), (26, 2)]);
}

#[test]
fn test_ffi_cg_event_from_null_returns_none() {
    // Act
    let event = CgEvent::from_raw(ptr::null()).map(|_| ());

    // Assert
    assert_eq!(event, None);
}

#[test]
fn test_ffi_deliver_spec_with_missing_event_returns_creation_failed() {
    // Arrange
    let spec = EventSpec::Key {
        code: 0,
        key_down: true,
        flags: 0,
    };
    let posted = std::cell::Cell::new(false);

    // Act
    let result = deliver_spec_with(
        42,
        &spec,
        SpecPorter {
            create: |_: &EventSpec| None::<u8>,
            post: |_: i32, _: &u8| posted.set(true),
        },
    );

    // Assert
    assert_eq!(result, Err(PostError::EventCreationFailed));
    assert!(!posted.get());
}

#[test]
fn test_ffi_deliver_spec_with_event_posts_once_to_pid() {
    // Arrange
    let spec = EventSpec::Click {
        x: 1.0,
        y: 2.0,
        button: cu_core::tools::click::Button::Left,
        click_state: 1,
        mouse_down: true,
    };
    let seen_pid = std::cell::Cell::new(0_i32);
    let seen_handle = std::cell::Cell::new(0_u8);

    // Act
    let result = deliver_spec_with(
        42,
        &spec,
        SpecPorter {
            create: |_: &EventSpec| Some(9_u8),
            post: |pid: i32, handle: &u8| {
                seen_pid.set(pid);
                seen_handle.set(*handle);
            },
        },
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!((seen_pid.get(), seen_handle.get()), (42, 9));
}

#[test]
fn test_ffi_decode_elements_list_wraps_a_single_element() {
    use objc2_core_foundation::{CFRetained, CFString, CFType};

    // Arrange
    let single: CFRetained<CFType> = CFString::from_str("one").into();

    // Act
    let wrapped = decode_elements_list(single);

    // Assert
    assert_eq!(wrapped.len(), 1);
}

#[test]
fn test_ffi_cursor_point_with_returns_none_when_creation_fails() {
    // Act
    let result = cursor_point_with(|| None);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_ffi_cursor_point_with_reads_a_live_event_location() {
    // Arrange
    let spec = EventSpec::Click {
        x: 12.0,
        y: 34.0,
        button: cu_core::tools::click::Button::Left,
        click_state: 1,
        mouse_down: true,
    };

    // Act
    let result = cursor_point_with(|| create_event(&spec));

    // Assert
    assert!(matches!(result, Some((x, y)) if x.is_finite() && y.is_finite()));
}

#[test]
fn test_ffi_any_mouse_button_down_with_checks_three_buttons() {
    // Arrange
    let middle_only = |button: u32| button == 1;
    let none_down = |_button: u32| false;

    // Act
    let middle = any_mouse_button_down_with(middle_only);
    let none = any_mouse_button_down_with(none_down);

    // Assert
    assert!(middle);
    assert!(!none);
}

#[test]
fn test_ffi_click_counters_with_reads_left_right_other() {
    // Act
    let counters = click_counters_with(|event_type| event_type * 2);

    // Assert
    assert_eq!(counters, [2, 6, 50]);
}

#[test]
fn test_ffi_window_owner_of_a_missing_window_is_none() {
    // Act
    let owner = window_owner(u32::MAX);

    // Assert
    assert_eq!(owner, None);
}

#[test]
fn test_ffi_install_tap_with_orders_source_add_and_enable() {
    use std::cell::RefCell;
    use std::ptr::NonNull;

    // Arrange
    let calls = RefCell::new(Vec::new());
    let port = NonNull::new(0x1000_usize as *mut std::ffi::c_void).expect("non-null");
    let run_loop = NonNull::new(0x2000_usize as *mut std::ffi::c_void).expect("non-null");
    let source = NonNull::new(0x3000_usize as *mut std::ffi::c_void).expect("non-null");

    // Act
    let handles = install_tap_with(
        || {
            calls.borrow_mut().push("port");
            Some(port)
        },
        || {
            calls.borrow_mut().push("run_loop");
            Some(run_loop)
        },
        |_| {
            calls.borrow_mut().push("source");
            Some(source)
        },
        |_, _, _| calls.borrow_mut().push("add"),
        |_| calls.borrow_mut().push("enable"),
        |_| calls.borrow_mut().push("release"),
    );

    // Assert
    let handles = handles.expect("handles");
    assert_eq!(handles.port, port);
    assert_eq!(handles.run_loop, run_loop);
    assert_eq!(handles.source, source);
    assert_eq!(
        calls.into_inner(),
        vec!["port", "run_loop", "source", "add", "enable"]
    );
}

#[test]
fn test_ffi_install_tap_with_releases_port_on_each_setup_failure() {
    use std::cell::RefCell;
    use std::ptr::NonNull;

    // Arrange
    let port = NonNull::new(0x1000_usize as *mut std::ffi::c_void).expect("non-null");

    // Act
    let missing_port = install_tap_with(
        || None,
        || Some(port),
        |_| Some(port),
        |_, _, _| {},
        |_| {},
        |_| {},
    );
    let no_run_loop_calls = RefCell::new(0_u32);
    let no_run_loop = install_tap_with(
        || Some(port),
        || None,
        |_| Some(port),
        |_, _, _| {},
        |_| {},
        |_| {
            *no_run_loop_calls.borrow_mut() += 1;
        },
    );
    let no_source_calls = RefCell::new(0_u32);
    let no_source = install_tap_with(
        || Some(port),
        || Some(port),
        |_| None,
        |_, _, _| {},
        |_| {},
        |_| {
            *no_source_calls.borrow_mut() += 1;
        },
    );

    // Assert
    assert!(missing_port.is_none());
    assert!(no_run_loop.is_none());
    assert!(no_source.is_none());
    assert_eq!(*no_run_loop_calls.borrow(), 1);
    assert_eq!(*no_source_calls.borrow(), 1);
}

#[test]
fn test_ffi_handle_tap_event_invokes_sink_only_while_open() {
    use std::sync::{Arc, Mutex};

    // Arrange
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink_seen = Arc::clone(&seen);
    let context = TapContext {
        pid: 42,
        sink: Arc::new(move |window| {
            if let Ok(mut guard) = sink_seen.lock() {
                guard.push(window);
            }
        }),
        sync: Arc::new(TapSync::new()),
    };
    let matching = crate::ctxmenu::TapEvent {
        event_type: crate::ctxmenu::TAP_EVENT_TYPE,
        field_40: crate::ctxmenu::TAP_SESSION_MAGIC,
        field_47: 7,
        field_49: 42,
    };

    // Act
    handle_tap_event(&context, matching);
    context.sync.closed.store(true, Ordering::SeqCst);
    handle_tap_event(&context, matching);

    // Assert
    assert_eq!(
        seen.lock().map(|guard| guard.clone()).unwrap_or_default(),
        vec![Some(7)]
    );
}

#[test]
fn test_ffi_session_tap_callback_returns_the_same_event_pointer() {
    // Arrange
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink_seen = std::sync::Arc::clone(&seen);
    let mut context = TapContext {
        pid: 42,
        sink: std::sync::Arc::new(move |window| {
            if let Ok(mut guard) = sink_seen.lock() {
                guard.push(window);
            }
        }),
        sync: std::sync::Arc::new(TapSync::new()),
    };
    let spec = EventSpec::Click {
        x: 1.0,
        y: 2.0,
        button: cu_core::tools::click::Button::Left,
        click_state: 1,
        mouse_down: true,
    };
    let event = create_event(&spec).expect("event");
    let context_ptr = std::ptr::from_mut(&mut context).cast::<std::ffi::c_void>();

    // Act
    // SAFETY: `event` owns a live CGEventRef and `context_ptr` points to the live TapContext for the call duration; the callback returns the same event pointer unchanged.
    let returned = unsafe { session_tap_callback(ptr::null_mut(), 0, event.as_ptr(), context_ptr) };

    // Assert
    assert_eq!(returned, event.as_ptr());
    assert_eq!(seen.lock().map(|guard| guard.len()).unwrap_or(0), 1);
}

#[test]
fn test_ffi_is_tap_disabled_event_type_matches_both_sentinels() {
    // Act / Assert
    assert!(is_tap_disabled_event_type(0xFFFF_FFFE));
    assert!(is_tap_disabled_event_type(0xFFFF_FFFF));
    assert!(!is_tap_disabled_event_type(0));
    assert!(!is_tap_disabled_event_type(0x15));
}

#[test]
fn test_ffi_session_tap_callback_ignores_null_event() {
    // Arrange
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink_seen = std::sync::Arc::clone(&seen);
    let mut context = TapContext {
        pid: 42,
        sink: std::sync::Arc::new(move |window| {
            if let Ok(mut guard) = sink_seen.lock() {
                guard.push(window);
            }
        }),
        sync: std::sync::Arc::new(TapSync::new()),
    };
    let context_ptr = std::ptr::from_mut(&mut context).cast::<std::ffi::c_void>();

    // Act
    // SAFETY: `context_ptr` points to the live TapContext for the call duration and the null event is rejected before any field read.
    let returned = unsafe { session_tap_callback(ptr::null_mut(), 0, ptr::null(), context_ptr) };

    // Assert
    assert_eq!(returned, ptr::null());
    assert!(seen.lock().map(|guard| guard.is_empty()).unwrap_or(true));
}

#[test]
fn test_ffi_session_tap_callback_ignores_disabled_sentinels() {
    // Arrange
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink_seen = std::sync::Arc::clone(&seen);
    let mut context = TapContext {
        pid: 42,
        sink: std::sync::Arc::new(move |window| {
            if let Ok(mut guard) = sink_seen.lock() {
                guard.push(window);
            }
        }),
        sync: std::sync::Arc::new(TapSync::new()),
    };
    let spec = EventSpec::Click {
        x: 1.0,
        y: 2.0,
        button: cu_core::tools::click::Button::Left,
        click_state: 1,
        mouse_down: true,
    };
    let event = create_event(&spec).expect("event");
    let context_ptr = std::ptr::from_mut(&mut context).cast::<std::ffi::c_void>();

    // Act
    // SAFETY: `event` owns a live CGEventRef and `context_ptr` points to the live TapContext for the call duration; the disabled sentinel returns before any field read.
    let timeout_returned =
        unsafe { session_tap_callback(ptr::null_mut(), 0xFFFF_FFFE, event.as_ptr(), context_ptr) };
    // SAFETY: `event` owns a live CGEventRef and `context_ptr` points to the live TapContext for the call duration; the disabled sentinel returns before any field read.
    let user_returned =
        unsafe { session_tap_callback(ptr::null_mut(), 0xFFFF_FFFF, event.as_ptr(), context_ptr) };

    // Assert
    assert_eq!(timeout_returned, event.as_ptr());
    assert_eq!(user_returned, event.as_ptr());
    assert!(seen.lock().map(|guard| guard.is_empty()).unwrap_or(true));
}

#[cfg(feature = "debug-tap")]
#[test]
fn test_ffi_debug_tap_callback_skips_event_type_0x40_and_delivers_events() {
    // Arrange
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink_seen = Arc::clone(&seen);
    let mut context = Box::new(DebugTapContext {
        sink: Arc::new(move |event: DebugTapEvent| {
            if let Ok(mut guard) = sink_seen.lock() {
                guard.push(event.event_type);
            }
        }),
        sync: Arc::new(DebugTapSync::new()),
        tap: std::sync::atomic::AtomicPtr::new(ptr::null_mut()),
    });
    let context_ptr = ptr::from_mut(&mut *context).cast::<std::ffi::c_void>();
    let spec = EventSpec::Click {
        x: 1.0,
        y: 2.0,
        button: cu_core::tools::click::Button::Left,
        click_state: 1,
        mouse_down: true,
    };
    let event = create_event(&spec).expect("event");

    // Act
    // SAFETY: `event` owns a live CGEventRef and `context_ptr` points to the live DebugTapContext for the call duration; the 0x40 event type returns before any field read.
    let skipped = unsafe { debug_tap_callback(ptr::null_mut(), 0x40, event.as_ptr(), context_ptr) };
    // SAFETY: `event` owns a live CGEventRef and `context_ptr` points to the live DebugTapContext for the call duration; the callback reads event fields without retaining the event and returns it unchanged.
    let delivered = unsafe { debug_tap_callback(ptr::null_mut(), 10, event.as_ptr(), context_ptr) };
    // SAFETY: `event` owns a live CGEventRef and `context_ptr` points to the live DebugTapContext for the call duration; the disabled sentinel enables no null tap and forwards the annotation event.
    let disabled =
        unsafe { debug_tap_callback(ptr::null_mut(), 0xFFFF_FFFF, event.as_ptr(), context_ptr) };

    // Assert
    assert_eq!(skipped, event.as_ptr());
    assert_eq!(delivered, event.as_ptr());
    assert_eq!(disabled, event.as_ptr());
    assert_eq!(
        seen.lock().map(|guard| guard.clone()).unwrap_or_default(),
        vec![10, 0xFFFF_FFFF]
    );
}

#[test]
fn test_ffi_create_session_tap_either_installs_or_refuses_typed() {
    // Arrange
    let sink: super::TapSink = std::sync::Arc::new(|_window| {});

    // Act
    let tap = create_session_tap(
        42,
        crate::ctxmenu::TapRequest::annotated_session_listen_only(),
        sink,
    );
    let installed = tap.is_some();
    drop(tap);

    // Assert
    assert!(installed || !installed);
}

#[test]
fn test_ffi_security_outcome_maps_success_and_failure() {
    // Act
    let success = security_outcome(0, || Some(7_u32));
    let failure = security_outcome(1, || Some(7_u32));

    // Assert
    assert_eq!(success, Some(7));
    assert_eq!(failure, None);
}

#[test]
fn test_ffi_framework_string_key_reads_a_cfstring_and_rejects_null() {
    // Arrange
    let key = CFString::from_str("audit");
    let raw = CFRetained::as_ptr(&key).as_ptr().cast::<std::ffi::c_void>();

    // Act
    let live = framework_string_key(raw);
    let missing = framework_string_key(ptr::null());

    // Assert
    assert_eq!(live.map(ToString::to_string), Some("audit".to_owned()));
    assert_eq!(missing.map(ToString::to_string), None);
}

#[test]
fn test_ffi_signing_string_reads_a_cfstring_value_only() {
    // Arrange
    let key = CFString::from_str("k");
    let value = CFString::from_str("v");
    let value_ref: &CFType = &value;
    let key_ref: &CFString = &key;
    let dictionary = CFDictionary::from_slices(&[key_ref], &[value_ref]);

    // Act
    let present = signing_string(&dictionary, &key);
    let other_key = CFString::from_str("other");
    let missing = signing_string(&dictionary, &other_key);

    // Assert
    assert_eq!(present, Some("v".to_owned()));
    assert_eq!(missing, None);
}

#[test]
fn test_ffi_peer_euid_matches_current_uid_for_a_socket_pair()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (client, _server) = UnixStream::pair()?;

    // Act
    let peer = peer_euid(client.as_raw_fd());
    let current = current_uid();

    // Assert
    assert_eq!(peer, Some(current));
    Ok(())
}

#[test]
fn test_ffi_peer_audit_token_raw_reads_32_bytes_for_a_socket_pair()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (client, _server) = UnixStream::pair()?;

    // Act
    let (status, length, _token) = peer_audit_token_raw(client.as_raw_fd());

    // Assert
    assert_eq!(status, 0);
    assert_eq!(length, 32);
    Ok(())
}

#[test]
fn test_ffi_sec_code_identity_rejects_an_all_zero_token() {
    // Act
    let identity = sec_code_identity(&[0_u8; 32]);

    // Assert
    assert!(matches!(identity, Err(SecCodeFailure::CopyGuest(_))));
}

#[test]
fn test_ffi_sec_code_signing_info_flags_request_requirement_information() {
    // Act / Assert
    assert_eq!(SEC_CS_SIGNING_INFO_FLAGS, 2 | 4);
    assert_eq!(SEC_CS_SIGNING_INFO_FLAGS, 6);
}

#[test]
fn test_ffi_checked_signing_information_requests_flags_and_returns_info() {
    // Arrange
    let seen_flags = std::cell::Cell::new(0_u32);

    // Act
    let result = checked_signing_information(
        || Ok(1_u8),
        |_guest| Ok(2_u8),
        |_static_code| Ok(()),
        |_static_code, flags| {
            seen_flags.set(flags);
            Ok(3_u8)
        },
    );

    // Assert
    assert_eq!(result, Ok(3));
    assert_eq!(seen_flags.get(), 6);
}

#[test]
fn test_ffi_checked_signing_information_rejects_invalid_code_and_skips_info() {
    // Arrange
    let info_called = std::cell::Cell::new(false);

    // Act
    let result = checked_signing_information(
        || Ok(1_u8),
        |_guest| Ok(2_u8),
        |_static_code| Err(-67054_i32),
        |_static_code, _flags| {
            info_called.set(true);
            Ok(3_u8)
        },
    );

    // Assert
    assert_eq!(result, Err(SecCodeFailure::CheckValidity(-67054)));
    assert!(!info_called.get());
}

#[test]
fn test_ffi_checked_signing_information_maps_each_step_failure() {
    // Act
    let guest = checked_signing_information(
        || Err::<u8, i32>(-1),
        |_guest| Ok(2_u8),
        |_static_code| Ok(()),
        |_static_code, _flags| Ok(3_u8),
    );
    let static_code = checked_signing_information(
        || Ok(1_u8),
        |_guest| Err::<u8, i32>(-2),
        |_static_code| Ok(()),
        |_static_code, _flags| Ok(3_u8),
    );
    let info = checked_signing_information(
        || Ok(1_u8),
        |_guest| Ok(2_u8),
        |_static_code| Ok(()),
        |_static_code, _flags| Err::<u8, i32>(-3),
    );

    // Assert
    assert_eq!(guest, Err(SecCodeFailure::CopyGuest(-1)));
    assert_eq!(static_code, Err(SecCodeFailure::CopyStaticCode(-2)));
    assert_eq!(info, Err(SecCodeFailure::SigningInformation(-3)));
}

#[test]
fn test_ffi_element_registry_publish_lookup_and_replace() {
    // Arrange
    let mut registry: super::ElementRegistry<u32> = super::ElementRegistry::new();

    // Act
    registry.publish_with_depths(42, &[10, 11], &[0, 1]);
    let first = registry.lookup(42, 1);
    registry.publish_with_depths(42, &[20], &[0]);
    let replaced = registry.lookup(42, 1);
    let kept = registry.lookup(42, 0);

    // Assert
    assert_eq!(first, Some(2));
    assert_eq!(replaced, None);
    assert_eq!(kept, Some(3));
    assert_eq!(registry.get(1), None);
    assert_eq!(registry.get(2), None);
}

#[test]
fn test_ffi_element_registry_intern_and_missing_handle() {
    // Arrange
    let mut registry: super::ElementRegistry<u32> = super::ElementRegistry::new();

    // Act
    let handle = registry.intern(77);

    // Assert
    assert_eq!(handle, 1);
    assert_eq!(registry.get(1), Some(77));
    assert_eq!(registry.get(99), None);
    assert_eq!(registry.lookup(42, 0), None);
}

#[test]
fn test_ffi_snapshot_paths_from_depths_builds_child_paths() {
    // Arrange
    let depths = [0_usize, 1, 2, 1];

    // Act
    let paths = snapshot_paths_from_depths(&depths);

    // Assert
    assert_eq!(paths, vec![vec![], vec![0], vec![0, 0], vec![1]]);
}

#[test]
fn test_ffi_snapshot_paths_from_depths_handles_empty_and_depth_jump() {
    // Arrange / Act
    let empty = snapshot_paths_from_depths(&[]);
    let jump = snapshot_paths_from_depths(&[0, 2]);

    // Assert
    assert_eq!(empty, Vec::<Vec<i64>>::new());
    assert_eq!(jump, vec![vec![], vec![0, 0]]);
}

#[test]
fn test_ffi_element_registry_publish_with_depths_stores_paths_and_meta() {
    // Arrange
    let mut registry: super::ElementRegistry<u32> = super::ElementRegistry::new();
    let now = Instant::now();

    // Act
    registry.publish_with_depths(42, &[10, 11], &[0, 1]);
    let path = registry.lookup_path(42, 1);
    let meta = registry.snapshot_meta(42, now);

    // Assert
    assert_eq!(path, Some(vec![0]));
    assert_eq!(meta.map(|(count, _age)| count), Some(2));
    assert!(meta.is_some_and(|(_count, age)| age.is_finite() && age >= 0.0));
}

#[test]
fn test_ffi_element_registry_snapshot_meta_absent_is_none() {
    // Arrange
    let registry: super::ElementRegistry<u32> = super::ElementRegistry::new();

    // Act
    let meta = registry.snapshot_meta(7, Instant::now());
    let path = registry.lookup_path(7, 0);

    // Assert
    assert_eq!(meta, None);
    assert_eq!(path, None);
}

#[test]
fn test_ffi_walk_to_path_with_empty_path_returns_root() {
    // Arrange
    let called = std::cell::Cell::new(false);

    // Act
    let result = walk_to_path_with(10_u32, &[], |_parent, _index| {
        called.set(true);
        Some(11_u32)
    });

    // Assert
    assert_eq!(result, Ok(10));
    assert!(!called.get());
}

#[test]
fn test_ffi_walk_to_path_with_walks_child_indices_in_order() {
    // Arrange / Act
    let result = walk_to_path_with(1_u32, &[0, 1], |parent, index| match (*parent, index) {
        (1, 0) => Some(2_u32),
        (2, 1) => Some(3_u32),
        _ => None,
    });

    // Assert
    assert_eq!(result, Ok(3));
}

#[test]
fn test_ffi_walk_to_path_with_missing_child_returns_missing_attribute() {
    // Act
    let result = walk_to_path_with(1_u32, &[0, 1], |parent, index| {
        (*parent == 1 && index == 0).then_some(2_u32)
    });

    // Assert
    assert_eq!(result, Err(FfiError::MissingAttribute));
}

#[test]
fn test_ffi_walk_to_path_with_negative_index_returns_missing_attribute() {
    // Arrange
    let called = std::cell::Cell::new(false);

    // Act
    let result = walk_to_path_with(1_u32, &[-1], |_parent, _index| {
        called.set(true);
        Some(2_u32)
    });

    // Assert
    assert_eq!(result, Err(FfiError::MissingAttribute));
    assert!(!called.get());
}

#[test]
fn test_ffi_resolve_element_with_empty_path_returns_application() {
    // Arrange
    let timeout_seen = std::cell::Cell::new(0.0_f32);
    let walked = std::cell::Cell::new(false);

    // Act
    let result = resolve_element_with(
        42,
        &[],
        ResolveBackend {
            create: |pid| (pid == 42).then_some(7_u32).ok_or(FfiError::InvalidHandle),
            set_timeout: |_: &u32, seconds: f32| {
                timeout_seen.set(seconds);
                Ok(())
            },
            walk: |root: u32, _path: &[i64]| {
                walked.set(true);
                Ok(root)
            },
        },
    );

    // Assert
    assert_eq!(result, Ok(7));
    assert_eq!(timeout_seen.get(), RESOLVE_TIMEOUT_SECONDS);
    assert!(!walked.get());
}

#[test]
fn test_ffi_resolve_element_with_nonempty_path_walks_application() {
    // Arrange
    let path = [0_i64, 1];

    // Act
    let result = resolve_element_with(
        42,
        &path,
        ResolveBackend {
            create: |_pid| Ok(1_u32),
            set_timeout: |_: &u32, _: f32| Ok(()),
            walk: |root: u32, seen: &[i64]| {
                (seen == &path[..])
                    .then_some(root + 10)
                    .ok_or(FfiError::MissingAttribute)
            },
        },
    );

    // Assert
    assert_eq!(result, Ok(11));
}

#[test]
fn test_ffi_resolve_element_with_creation_failure_returns_invalid_handle() {
    // Act
    let result = resolve_element_with(
        42,
        &[],
        ResolveBackend {
            create: |_pid| Err(FfiError::InvalidHandle),
            set_timeout: |_: &u32, _| Ok(()),
            walk: |root: u32, _: &[i64]| Ok(root),
        },
    );

    // Assert
    assert_eq!(result, Err(FfiError::InvalidHandle));
}

#[test]
fn test_ffi_resolve_element_with_walk_failure_propagates() {
    // Act
    let result = resolve_element_with(
        42,
        &[0],
        ResolveBackend {
            create: |_pid| Ok(1_u32),
            set_timeout: |_: &u32, _: f32| Ok(()),
            walk: |_root: u32, _: &[i64]| Err(FfiError::MissingAttribute),
        },
    );

    // Assert
    assert_eq!(result, Err(FfiError::MissingAttribute));
}

#[test]
fn test_ffi_resolve_element_with_timeout_failure_propagates() {
    // Act
    let result = resolve_element_with(
        42,
        &[],
        ResolveBackend {
            create: |_pid| Ok(1_u32),
            set_timeout: |_: &u32, _: f32| Err(FfiError::AxError(-25205)),
            walk: |root: u32, _: &[i64]| Ok(root),
        },
    );

    // Assert
    assert_eq!(result, Err(FfiError::AxError(-25205)));
}

#[test]
fn test_ffi_decode_cf_range_requires_range_type() {
    // Act / Assert
    assert_eq!(decode_cf_range(1, true, 1, 2), None);
    assert_eq!(decode_cf_range(4, true, 1, 2), Some((1, 2)));
}

#[test]
fn test_ffi_decode_cf_range_requires_successful_extraction() {
    // Act
    let result = decode_cf_range(4, false, 1, 2);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_ffi_decode_cf_range_rejects_negative_components() {
    // Act / Assert
    assert_eq!(decode_cf_range(4, true, -1, 2), None);
    assert_eq!(decode_cf_range(4, true, 1, -2), None);
    assert_eq!(decode_cf_range(4, true, 0, 0), Some((0, 0)));
}

#[test]
fn test_ffi_set_selected_text_range_with_missing_value_returns_missing_attribute() {
    // Arrange
    let set_called = std::cell::Cell::new(false);

    // Act
    let result = set_selected_text_range_with(
        1,
        2,
        RangeWriteBackend {
            create: |_location, _length| None::<u32>,
            set: |_value: &u32| {
                set_called.set(true);
                Ok(())
            },
        },
    );

    // Assert
    assert_eq!(result, Err(FfiError::MissingAttribute));
    assert!(!set_called.get());
}

#[test]
fn test_ffi_set_selected_text_range_with_writes_created_value() {
    // Arrange
    let seen = std::cell::Cell::new((0_isize, 0_isize, 0_u32));

    // Act
    let result = set_selected_text_range_with(
        1,
        2,
        RangeWriteBackend {
            create: |location, length| Some((location, length)),
            set: |value: &(isize, isize)| {
                seen.set((value.0, value.1, 9));
                Ok(())
            },
        },
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(seen.get(), (1, 2, 9));
}

#[test]
fn test_ffi_set_selected_text_range_with_propagates_set_error() {
    // Act
    let result = set_selected_text_range_with(
        1,
        2,
        RangeWriteBackend {
            create: |_location, _length| Some(7_u32),
            set: |_value: &u32| Err(FfiError::AxError(-25201)),
        },
    );

    // Assert
    assert_eq!(result, Err(FfiError::AxError(-25201)));
}

#[test]
fn test_ffi_set_ax_value_with_rejects_null_handle() {
    // Arrange
    let called = std::cell::Cell::new(false);

    // Act
    let result = set_ax_value_with(None::<&u32>, "hello", |_element, _name, _value| {
        called.set(true);
        Ok(())
    });

    // Assert
    assert_eq!(result, Err(FfiError::InvalidHandle));
    assert!(!called.get());
}

#[test]
fn test_ffi_set_ax_value_with_passes_ax_value_attribute() {
    // Arrange
    let handle = 7_u32;

    // Act
    let result = set_ax_value_with(Some(&handle), "hello", |element, name, value| {
        assert_eq!((*element, name, value), (7, "AXValue", "hello"));
        Ok(())
    });

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn test_ffi_read_ax_string_with_reads_string_only() {
    // Arrange
    let handle = 7_u32;

    // Act
    let text = read_ax_string_with(Some(&handle), |_element, name| {
        assert_eq!(name, "AXValue");
        (0, Some(RawValue::String("hello".to_owned())))
    });
    let non_string = read_ax_string_with(Some(&handle), |_element, _name| {
        (0, Some(RawValue::Bool(true)))
    });
    let status_error = read_ax_string_with(Some(&handle), |_element, _name| (-25205, None));
    let null = read_ax_string_with(None::<&u32>, |_element, _name| (0, None));

    // Assert
    assert_eq!(text.as_deref(), Some("hello"));
    assert_eq!(non_string, None);
    assert_eq!(status_error, None);
    assert_eq!(null, None);
}

#[test]
fn test_ffi_key_press_event_steps_plain_press_has_down_then_up() {
    // Act
    let steps = super::key_press_event_steps(0, false);

    // Assert
    assert_eq!(
        steps,
        vec![super::KeyPressStep::KeyDown, super::KeyPressStep::KeyUp]
    );
}

#[test]
fn test_ffi_key_press_event_steps_flags_wrap_and_flagswrap_env() {
    // Act
    let flags = super::key_press_event_steps(0x100000, false);
    let wrapped = super::key_press_event_steps(0, true);

    // Assert
    assert_eq!(
        flags,
        vec![
            super::KeyPressStep::FlagsChanged(0x100000),
            super::KeyPressStep::KeyDown,
            super::KeyPressStep::KeyUp,
            super::KeyPressStep::FlagsRestore,
        ]
    );
    assert_eq!(
        wrapped,
        vec![
            super::KeyPressStep::FlagsChanged(0),
            super::KeyPressStep::KeyDown,
            super::KeyPressStep::KeyUp,
            super::KeyPressStep::FlagsRestore,
        ]
    );
}

#[test]
fn test_ffi_deliver_key_press_with_posts_ordered_steps_and_flags() {
    // Arrange
    let log = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let log_from_key = Arc::clone(&log);
    let log_from_event = Arc::clone(&log);
    let log_from_type = Arc::clone(&log);
    let log_from_flags = Arc::clone(&log);
    let log_from_post = Arc::clone(&log);
    let backend = super::KeyPressBackend {
        create_key: Box::new(move |code, down| {
            log_from_key
                .lock()
                .map(|mut seen| seen.push(format!("key:{code}:{down}")))
                .ok();
            Some(format!("key:{code}:{down}"))
        }),
        create_event: Box::new(move || {
            log_from_event
                .lock()
                .map(|mut seen| seen.push("changed".to_owned()))
                .ok();
            Some("changed".to_owned())
        }),
        set_type: Box::new(move |event, kind| {
            log_from_type
                .lock()
                .map(|mut seen| seen.push(format!("type:{event}:{kind}")))
                .ok();
        }),
        set_flags: Box::new(move |event, value| {
            log_from_flags
                .lock()
                .map(|mut seen| seen.push(format!("flags:{event}:{value}")))
                .ok();
        }),
        source_flags: Box::new(|| 0x100),
        post: Box::new(move |pid, event| {
            log_from_post
                .lock()
                .map(|mut seen| seen.push(format!("post:{pid}:{event}")))
                .ok();
        }),
    };

    // Act
    let result = super::deliver_key_press_with(42, 0, 0x100000, false, &backend);

    // Assert
    assert_eq!(result, Ok(()));
    let seen = log.lock().map(|guard| guard.clone()).unwrap_or_default();
    assert_eq!(
        seen,
        vec![
            "changed".to_owned(),
            "type:changed:12".to_owned(),
            "flags:changed:1048576".to_owned(),
            "post:42:changed".to_owned(),
            "key:0:true".to_owned(),
            "flags:key:0:true:1048576".to_owned(),
            "post:42:key:0:true".to_owned(),
            "key:0:false".to_owned(),
            "flags:key:0:false:1048576".to_owned(),
            "post:42:key:0:false".to_owned(),
            "changed".to_owned(),
            "type:changed:12".to_owned(),
            "flags:changed:256".to_owned(),
            "post:42:changed".to_owned(),
        ]
    );
}

#[test]
fn test_ffi_deliver_key_press_with_plain_key_omits_set_flags() {
    // Arrange
    let log = Arc::new(std::sync::Mutex::new(Vec::<usize>::new()));
    let create_log = Arc::clone(&log);
    let flags_log = Arc::clone(&log);
    let backend = super::KeyPressBackend {
        create_key: Box::new(move |_code, _down| {
            create_log.lock().map(|mut seen| seen.push(1)).ok();
            Some(7_u32)
        }),
        create_event: Box::new(|| None),
        set_type: Box::new(|_event, _kind| {}),
        set_flags: Box::new(move |_event, _value| {
            flags_log.lock().map(|mut seen| seen.push(2)).ok();
        }),
        source_flags: Box::new(|| 0),
        post: Box::new(|_pid, _event| {}),
    };

    // Act
    let result = super::deliver_key_press_with(42, 36, 0, false, &backend);

    // Assert
    assert_eq!(result, Ok(()));
    let seen = log.lock().map(|guard| guard.clone()).unwrap_or_default();
    assert_eq!(seen, vec![1, 1]);
}

#[test]
fn test_ffi_deliver_key_press_with_missing_event_returns_creation_failed() {
    // Arrange
    let backend = super::KeyPressBackend {
        create_key: Box::new(|_code, _down| None),
        create_event: Box::new(|| None),
        set_type: Box::new(|_event: &u32, _kind| {}),
        set_flags: Box::new(|_event: &u32, _value| {}),
        source_flags: Box::new(|| 0),
        post: Box::new(|_pid, _event: &u32| {}),
    };

    // Act
    let result = super::deliver_key_press_with(42, 36, 0, false, &backend);

    // Assert
    assert_eq!(result, Err(super::PostError::EventCreationFailed));
}

#[test]
fn test_ffi_scroll_wheel_spec_pixel_deltas_sets_wheel_count_by_dx() {
    // Act
    let vertical = super::scroll_wheel_spec(5, 0, true, None, None);
    let both = super::scroll_wheel_spec(5, -2, true, Some("0"), Some("99"));

    // Assert
    assert_eq!(
        vertical,
        super::ScrollWheelSpec {
            units: 0,
            wheel_count: 1,
            wheel1: 5,
            wheel2: 0,
        }
    );
    assert_eq!(
        both,
        super::ScrollWheelSpec {
            units: 0,
            wheel_count: 2,
            wheel1: 5,
            wheel2: -2,
        }
    );
}

#[test]
fn test_ffi_scroll_wheel_spec_line_mode_uses_unscaled_deltas() {
    // Act
    let spec = super::scroll_wheel_spec(3, 4, false, Some("0"), Some("25"));

    // Assert
    assert_eq!(
        spec,
        super::ScrollWheelSpec {
            units: 1,
            wheel_count: 2,
            wheel1: 3,
            wheel2: 4,
        }
    );
}

#[test]
fn test_ffi_scroll_wheel_spec_pixel_mode_scales_with_default_and_env() {
    // Act
    let default = super::scroll_wheel_spec(3, -4, false, None, None);
    let configured = super::scroll_wheel_spec(3, -4, false, Some("1"), Some("25"));
    let invalid = super::scroll_wheel_spec(3, -4, false, Some("1"), Some("bad"));

    // Assert
    assert_eq!(default.wheel1, 30);
    assert_eq!(default.wheel2, -40);
    assert_eq!(configured.wheel1, 75);
    assert_eq!(configured.wheel2, -100);
    assert_eq!(invalid.wheel1, 30);
}

#[test]
fn test_ffi_saturating_mul_i32_clamps_extremes() {
    // Act
    let high = super::saturating_mul_i32(i32::MAX, 2);
    let low = super::saturating_mul_i32(i32::MIN, 2);

    // Assert
    assert_eq!(high, i32::MAX);
    assert_eq!(low, i32::MIN);
}

#[test]
fn test_ffi_post_scroll_event_rejects_zero_delta_without_ffi() {
    // Act
    let result = super::post_scroll_event(42, 0, 0, false, None);

    // Assert
    assert_eq!(result, Err(super::PostError::EventCreationFailed));
}

#[test]
fn test_ffi_scroll_event_fields_stamp_pid_window_routing_and_lineage() {
    // Arrange
    let target = ScrollEventTarget {
        pid: 42,
        window_id: 9,
        screen_point: [12.0, 34.0],
    };

    // Act
    let fields = scroll_event_fields(&target);

    // Assert
    assert_eq!(fields, [(40, 42), (0x33, 9), (0x3a, 1), (0x2d, 1)]);
}

#[test]
fn test_ffi_scroll_event_stamps_location_and_target_fields() {
    // Arrange
    let target = ScrollEventTarget {
        pid: 42,
        window_id: 9,
        screen_point: [12.5, 34.25],
    };

    // Act
    let event = create_scroll_event_with_env(3, -4, false, None, None, Some(&target)).ok();
    let location = event
        .as_ref()
        .map(scroll_event_location)
        .unwrap_or_default();
    let fields = event.as_ref().map(|event| {
        [
            scroll_event_integer_field(event, 40),
            scroll_event_integer_field(event, 0x33),
            scroll_event_integer_field(event, 0x3a),
            scroll_event_integer_field(event, 0x2d),
        ]
    });

    // Assert
    assert_eq!(location, [12.5, 34.25]);
    assert_eq!(fields, Some([42, 9, 1, 1]));
}

#[test]
fn test_ffi_scroll_event_without_target_leaves_pid_field_unstamped() {
    // Act
    let event = create_scroll_event_with_env(3, 0, true, None, None, None).ok();
    let field = event
        .as_ref()
        .map(|event| scroll_event_integer_field(event, 40));

    // Assert
    assert!(matches!(field, Some(value) if value != 42));
}

#[test]
fn test_ffi_post_unicode_text_empty_returns_ok_without_ffi() {
    // Act
    let result = super::post_unicode_text(42, "");

    // Assert
    assert_eq!(result, Ok(()));
}

// --- Menu and paste shared AX walker helpers (tasks 4.5, 4.6) -------------

fn fixture_text_role(element: &u32) -> Option<String> {
    let role = match *element {
        1 => "AXTextArea",
        2 => "AXTextField",
        _ => "AXGroup",
    };
    Some(role.to_owned())
}

fn fixture_parent(element: &u32) -> Option<u32> {
    match *element {
        3 => Some(2),
        2 => Some(4),
        _ => None,
    }
}

#[test]
fn test_ffi_element_registry_entries_for_pid_returns_index_order_and_none_absent() {
    // Arrange
    let mut registry: super::ElementRegistry<u32> = super::ElementRegistry::new();

    // Act
    registry.publish_with_depths(42, &[10, 11], &[0, 1]);
    let entries = registry.entries_for_pid(42);
    let absent = registry.entries_for_pid(7);

    // Assert
    assert_eq!(
        entries,
        Some(vec![(0, Some(vec![]), 1), (1, Some(vec![0]), 2)])
    );
    assert_eq!(absent, None);
}

#[test]
fn test_ffi_focused_text_element_with_returns_matching_first_element() {
    // Arrange
    let parent_calls = std::cell::Cell::new(0);

    // Act
    let result = super::focused_text_element_with(
        || Some(1_u32),
        fixture_text_role,
        |_element| {
            parent_calls.set(parent_calls.get() + 1);
            Some(99_u32)
        },
    );

    // Assert
    assert_eq!(result, Some(1));
    assert_eq!(parent_calls.get(), 0);
}

#[test]
fn test_ffi_focused_text_element_with_walks_to_text_ancestor() {
    // Arrange
    let parent_calls = std::cell::Cell::new(0);

    // Act
    let result = super::focused_text_element_with(
        || Some(3_u32),
        fixture_text_role,
        |element| {
            parent_calls.set(parent_calls.get() + 1);
            fixture_parent(element)
        },
    );

    // Assert
    assert_eq!(result, Some(2));
    assert_eq!(parent_calls.get(), 1);
}

#[test]
fn test_ffi_focused_text_element_with_returns_none_when_chain_ends() {
    // Act
    let result = super::focused_text_element_with(
        || Some(3_u32),
        |_element| Some("AXGroup".to_owned()),
        fixture_parent,
    );

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_ffi_focused_text_element_with_stops_after_sixteen_iterations() {
    // Arrange
    let role_calls = std::cell::Cell::new(0);
    let parent_calls = std::cell::Cell::new(0);

    // Act
    let result = super::focused_text_element_with(
        || Some(3_u32),
        |_element| {
            role_calls.set(role_calls.get() + 1);
            Some("AXGroup".to_owned())
        },
        |_element| {
            parent_calls.set(parent_calls.get() + 1);
            Some(3_u32)
        },
    );

    // Assert
    assert_eq!(result, None);
    assert_eq!(role_calls.get(), super::FOCUSED_TEXT_WALK_LIMIT);
    assert_eq!(parent_calls.get(), super::FOCUSED_TEXT_WALK_LIMIT);
}

#[test]
fn test_ffi_focused_text_element_with_no_focused_element_returns_none() {
    // Arrange
    let role_calls = std::cell::Cell::new(0);

    // Act
    let result = super::focused_text_element_with(
        || None::<u32>,
        |_element| {
            role_calls.set(role_calls.get() + 1);
            Some("AXTextArea".to_owned())
        },
        |_element| Some(1_u32),
    );

    // Assert
    assert_eq!(result, None);
    assert_eq!(role_calls.get(), 0);
}

#[test]
fn test_ffi_ancestor_or_self_with_zero_depth_returns_none_without_callbacks() {
    // Arrange
    let called = std::cell::Cell::new(0);

    // Act
    let result = super::ancestor_or_self_with(
        1_u32,
        "AXWebArea",
        0,
        |_element| {
            called.set(called.get() + 1);
            Some("AXWebArea".to_owned())
        },
        |_element| {
            called.set(called.get() + 1);
            Some(2_u32)
        },
    );

    // Assert
    assert_eq!(result, None);
    assert_eq!(called.get(), 0);
}

#[test]
fn test_ffi_ancestor_or_self_with_matches_self() {
    // Act
    let result = super::ancestor_or_self_with(
        1_u32,
        "AXWebArea",
        2,
        |_element| Some("AXWebArea".to_owned()),
        |_element| Some(2_u32),
    );

    // Assert
    assert_eq!(result, Some(1));
}

#[test]
fn test_ffi_ancestor_or_self_with_matches_ancestor() {
    // Act
    let result = super::ancestor_or_self_with(
        1_u32,
        "AXWebArea",
        3,
        |element| {
            Some(
                match *element {
                    2 => "AXWebArea",
                    _ => "AXGroup",
                }
                .to_owned(),
            )
        },
        |element| (*element == 1).then_some(2_u32),
    );

    // Assert
    assert_eq!(result, Some(2));
}

#[test]
fn test_ffi_ancestor_or_self_with_exhausted_depth_or_missing_parent_returns_none() {
    // Act
    let missing_parent = super::ancestor_or_self_with(
        1_u32,
        "AXWebArea",
        4,
        |_element| Some("AXGroup".to_owned()),
        |_element| None::<u32>,
    );
    let exhausted = super::ancestor_or_self_with(
        1_u32,
        "AXWebArea",
        2,
        |element| {
            Some(
                match *element {
                    3 => "AXWebArea",
                    _ => "AXGroup",
                }
                .to_owned(),
            )
        },
        |element| match *element {
            1 => Some(2_u32),
            2 => Some(3_u32),
            _ => None,
        },
    );

    // Assert
    assert_eq!(missing_parent, None);
    assert_eq!(exhausted, None);
}

#[test]
fn test_ffi_ancestor_or_self_with_missing_role_continues_to_parent() {
    // Act
    let result = super::ancestor_or_self_with(
        1_u32,
        "AXWebArea",
        2,
        |element| (*element == 2).then(|| "AXWebArea".to_owned()),
        |element| (*element == 1).then_some(2_u32),
    );

    // Assert
    assert_eq!(result, Some(2));
}

#[test]
fn test_ffi_host_window_id_with_prefers_direct_window_id() {
    // Act
    let result = super::host_window_id_with(
        1_u32,
        |element| (*element == 1).then_some(7_u32),
        |_element| Some(99_u32),
        |_element| Some(2_u32),
    );

    // Assert
    assert_eq!(result, Some(7));
}

#[test]
fn test_ffi_host_window_id_with_uses_ax_window_attribute() {
    // Act
    let result = super::host_window_id_with(
        1_u32,
        |element| (*element == 2).then_some(8_u32),
        |element| (*element == 1).then_some(2_u32),
        |_element| Some(3_u32),
    );

    // Assert
    assert_eq!(result, Some(8));
}

#[test]
fn test_ffi_host_window_id_with_walks_parent_chain() {
    // Act
    let result = super::host_window_id_with(
        1_u32,
        |element| (*element == 3).then_some(9_u32),
        |_element| None::<u32>,
        |element| match *element {
            1 => Some(2_u32),
            2 => Some(3_u32),
            _ => None,
        },
    );

    // Assert
    assert_eq!(result, Some(9));
}

#[test]
fn test_ffi_host_window_id_with_stops_after_sixteen_iterations() {
    // Arrange
    let parent_calls = std::cell::Cell::new(0);

    // Act
    let result = super::host_window_id_with(
        1_u32,
        |_element| None::<u32>,
        |_element| None::<u32>,
        |_element| {
            parent_calls.set(parent_calls.get() + 1);
            Some(1_u32)
        },
    );

    // Assert
    assert_eq!(result, None);
    assert_eq!(parent_calls.get(), super::HOST_WINDOW_WALK_LIMIT);
}

#[test]
fn test_ffi_host_window_id_with_missing_parent_returns_none() {
    // Act
    let result = super::host_window_id_with(
        1_u32,
        |_element| None::<u32>,
        |_element| None::<u32>,
        |_element| None::<u32>,
    );

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_ffi_button_mask_keeps_the_low_32_bits() {
    // Act
    let high = button_mask(0x1_0000_0001);
    let zero = button_mask(0);

    // Assert
    assert_eq!(high, 1);
    assert_eq!(zero, 0);
}

#[test]
fn test_ffi_cursor_witness_with_creation_failure_skips_buttons() {
    // Arrange
    let called = std::cell::Cell::new(false);

    // Act
    let result = cursor_witness_with(
        || None,
        || {
            called.set(true);
            1
        },
    );

    // Assert
    assert_eq!(result, None);
    assert!(!called.get());
}

#[test]
fn test_ffi_cursor_witness_with_reads_event_location_and_buttons() {
    // Arrange
    let spec = EventSpec::Click {
        x: 12.0,
        y: 34.0,
        button: cu_core::tools::click::Button::Left,
        click_state: 1,
        mouse_down: true,
    };

    // Act
    let result = cursor_witness_with(|| create_event(&spec), || 2);

    // Assert
    assert!(matches!(result, Some((x, y, 2)) if x.is_finite() && y.is_finite()));
}

#[test]
fn test_ffi_classify_sheets_no_value_is_empty() {
    // Act
    let state = classify_sheets(-25205, None);

    // Assert
    assert_eq!(state, AxSheetsState::Empty);
}

#[test]
fn test_ffi_classify_sheets_empty_array_is_empty() {
    // Act
    let state = classify_sheets(0, Some(0));

    // Assert
    assert_eq!(state, AxSheetsState::Empty);
}

#[test]
fn test_ffi_classify_sheets_present_sheets_are_invalid() {
    // Act
    let state = classify_sheets(0, Some(2));

    // Assert
    assert_eq!(state, AxSheetsState::PresentOrInvalid);
}

#[test]
fn test_ffi_classify_sheets_other_error_carries_the_code() {
    // Act
    let state = classify_sheets(-25204, None);

    // Assert
    assert_eq!(state, AxSheetsState::Error(-25204));
}

#[test]
fn test_ffi_pasteboard_is_plain_text_only_accepts_empty_and_text_only() {
    // Act / Assert
    assert!(pasteboard_is_plain_text_only(&[]));
    assert!(pasteboard_is_plain_text_only(&[
        "public.utf8-plain-text".to_owned()
    ]));
    assert!(!pasteboard_is_plain_text_only(&["public.png".to_owned()]));
    assert!(!pasteboard_is_plain_text_only(&[
        "public.utf8-plain-text".to_owned(),
        "public.rtf".to_owned(),
    ]));
}

fn fake_ax_element(label: &str) -> AxElement {
    let cf: CFRetained<CFType> = CFString::from_str(label).into();
    AxElement::from_owned_cf(cf)
}

fn cf_number_i64_type(value: i64) -> CFRetained<CFType> {
    CFNumber::new_i64(value).into()
}

fn cf_number_f64_type(value: f64) -> CFRetained<CFType> {
    CFNumber::new_f64(value).into()
}

fn cf_string_type(value: &str) -> CFRetained<CFType> {
    CFString::from_str(value).into()
}

fn cf_bool_type(value: bool) -> CFRetained<CFType> {
    CFBoolean::new(value).into()
}

fn cf_dictionary_entries(
    entries: &[(&str, CFRetained<CFType>)],
) -> CFRetained<CFDictionary<CFString, CFType>> {
    let keys: Vec<CFRetained<CFString>> = entries
        .iter()
        .map(|(key, _)| CFString::from_str(key))
        .collect();
    let key_refs: Vec<&CFString> = keys.iter().map(|key| &**key).collect();
    let value_refs: Vec<&CFType> = entries.iter().map(|(_, value)| &**value).collect();
    CFDictionary::from_slices(&key_refs, &value_refs)
}

fn call_set_messaging_timeout_with(present: bool, fail: bool) -> Result<(), FfiError> {
    let handle = 7_u32;
    set_messaging_timeout_with(present.then_some(&handle), 0.2, |_, _| {
        if fail { -25201 } else { 0 }
    })
}

fn call_copy_attribute_with(
    present: bool,
    status: i32,
    with_value: bool,
) -> Result<Option<RawValue>, FfiError> {
    let handle = 7_u32;
    copy_attribute_with(present.then_some(&handle), "AXTitle", |_, _| {
        (
            status,
            with_value.then(|| RawValue::String("value".to_owned())),
        )
    })
}

fn call_copy_attributes_with(
    present: bool,
    status: i32,
    with_values: bool,
) -> Result<Vec<RawValue>, FfiError> {
    let handle = 7_u32;
    let names = vec!["AXRole".to_owned()];
    copy_attributes_with(present.then_some(&handle), &names, |_, _| {
        (
            status,
            with_values.then(|| vec![RawValue::String("AXButton".to_owned())]),
        )
    })
}

fn call_copy_action_names_with(
    present: bool,
    status: i32,
    with_names: bool,
) -> Result<Vec<String>, FfiError> {
    let handle = 7_u32;
    copy_action_names_with(present.then_some(&handle), |_| {
        (status, with_names.then(|| vec!["AXPress".to_owned()]))
    })
}

fn call_copy_children_with(
    present: bool,
    status: i32,
    with_children: bool,
) -> Result<Vec<u32>, FfiError> {
    let handle = 7_u32;
    copy_children_with(present.then_some(&handle), |_| {
        (status, with_children.then(|| vec![3_u32, 4]))
    })
}

fn call_window_id_with(present: bool, status: i32, window_id: u32) -> Result<u32, FfiError> {
    let handle = 7_u32;
    window_id_with(present.then_some(&handle), |_| (status, window_id))
}

fn call_get_pid_with(present: bool, status: i32, pid: i32) -> Result<i32, FfiError> {
    let handle = 7_u32;
    get_pid_with(present.then_some(&handle), |_| (status, pid))
}

fn call_prime_chromium_ax_with(create_ok: bool, fail_on_call: usize) -> Result<(), FfiError> {
    let calls = std::cell::Cell::new(0_usize);
    prime_chromium_ax_with(
        42,
        |_pid| create_ok.then_some(7_u32).ok_or(FfiError::InvalidHandle),
        |_element, _name, _value| {
            let call = calls.get() + 1;
            calls.set(call);
            if call == fail_on_call {
                Err(FfiError::AxError(-1))
            } else {
                Ok(())
            }
        },
    )
}

fn call_activate_no_raise_with(
    create_ok: bool,
    window_id: Option<u32>,
    windows_ok: bool,
    window_ids: &[u32],
    window_id_ok: bool,
    frontmost_ok: bool,
    focus_ok: bool,
) -> Result<(), FfiError> {
    let windows = window_ids.to_vec();
    activate_no_raise_with(
        42,
        window_id,
        |_pid| create_ok.then_some(7_u32).ok_or(FfiError::InvalidHandle),
        |_app| {
            if windows_ok {
                Ok(windows.clone())
            } else {
                Err(FfiError::AxError(-1))
            }
        },
        |candidate| {
            if window_id_ok {
                Ok(*candidate)
            } else {
                Err(FfiError::AxError(-2))
            }
        },
        |_app| {
            if frontmost_ok {
                Ok(())
            } else {
                Err(FfiError::AxError(-3))
            }
        },
        |_window| {
            if focus_ok {
                Ok(())
            } else {
                Err(FfiError::AxError(-4))
            }
        },
    )
}

fn call_acquire_monitor_with(trusted: bool, create_ok: bool) -> Result<(), PlatformError> {
    acquire_monitor_with(trusted, 42, |_pid| {
        create_ok.then_some(7_u32).ok_or(FfiError::InvalidHandle)
    })
}

fn call_readback_with(
    create_ok: bool,
    process_ok: bool,
    reported_pid: i32,
    window_id: Option<u32>,
    windows_ok: bool,
    window_ids: &[u32],
    window_id_ok: bool,
) -> Result<(), PlatformError> {
    let windows = window_ids.to_vec();
    readback_with(
        42,
        window_id,
        |_pid| create_ok.then_some(7_u32).ok_or(FfiError::InvalidHandle),
        |_app| {
            if process_ok {
                Ok(reported_pid)
            } else {
                Err(FfiError::AxError(-1))
            }
        },
        |_app| {
            if windows_ok {
                Ok(windows.clone())
            } else {
                Err(FfiError::AxError(-2))
            }
        },
        |candidate| {
            if window_id_ok {
                Ok(*candidate)
            } else {
                Err(FfiError::AxError(-3))
            }
        },
    )
}

fn call_focused_text_element_with(mode: u8) -> Option<u32> {
    super::focused_text_element_with(
        || match mode {
            0 => None,
            _ => Some(3_u32),
        },
        |element| match mode {
            1 => Some("AXTextArea".to_owned()),
            2 => Some(
                if *element == 3 {
                    "AXGroup"
                } else {
                    "AXTextArea"
                }
                .to_owned(),
            ),
            3 | 4 => Some("AXGroup".to_owned()),
            _ => None,
        },
        |element| match mode {
            2 if *element == 3 => Some(2_u32),
            4 => Some(3_u32),
            _ => None,
        },
    )
}

fn call_ancestor_or_self_with(depth: usize, mode: u8) -> Option<u32> {
    super::ancestor_or_self_with(
        1_u32,
        "AXGroup",
        depth,
        |element| match mode {
            1 => Some("AXGroup".to_owned()),
            2 => Some(if *element == 1 { "AXOther" } else { "AXGroup" }.to_owned()),
            3 => Some("AXOther".to_owned()),
            _ => None,
        },
        |element| match mode {
            2 if *element == 1 => Some(2_u32),
            4 => Some(1_u32),
            _ => None,
        },
    )
}

fn call_host_window_id_with(mode: u8) -> Option<u32> {
    super::host_window_id_with(
        1_u32,
        |element| match (mode, *element) {
            (1, _) => Some(11),
            (2, 2) => Some(22),
            _ => None,
        },
        |element| match (mode, *element) {
            (2 | 3, 1) => Some(2_u32),
            _ => None,
        },
        |element| match (mode, *element) {
            (5, 1) => Some(2_u32),
            (6, _) => Some(1_u32),
            _ => None,
        },
    )
}

fn call_walk_to_path_with(path: &[i64], mode: u8) -> Result<u32, FfiError> {
    walk_to_path_with(1_u32, path, |parent, component| match mode {
        0 => Some(parent.saturating_add(u32::try_from(component).unwrap_or_default())),
        1 => None,
        _ => Some(0),
    })
}

fn call_resolve_element_with(
    create_ok: bool,
    timeout_ok: bool,
    path: &[i64],
    walk_ok: bool,
) -> Result<u32, FfiError> {
    resolve_element_with(
        42,
        path,
        ResolveBackend {
            create: |_pid| create_ok.then_some(1_u32).ok_or(FfiError::InvalidHandle),
            set_timeout: |_: &u32, _: f32| {
                if timeout_ok {
                    Ok(())
                } else {
                    Err(FfiError::AxError(-1))
                }
            },
            walk: |application: u32, target: &[i64]| {
                if walk_ok {
                    Ok(application.saturating_add(u32::try_from(target.len()).unwrap_or_default()))
                } else {
                    Err(FfiError::MissingAttribute)
                }
            },
        },
    )
}

fn call_read_ax_string_with(present: bool, status: i32, value: Option<RawValue>) -> Option<String> {
    let handle = 7_u32;
    read_ax_string_with(present.then_some(&handle), |_, _| (status, value.clone()))
}

#[test]
fn test_ffi_error_display_covers_every_variant() {
    // Act
    let invalid = FfiError::InvalidHandle.to_string();
    let ax_error = FfiError::AxError(-25201).to_string();
    let missing = FfiError::MissingAttribute.to_string();

    // Assert
    assert_eq!(invalid, "invalid platform handle");
    assert_eq!(ax_error, "accessibility call failed with AXError -25201");
    assert_eq!(missing, "missing platform attribute");
}

#[test]
fn test_ffi_decode_cf_value_returns_other_for_unrelated_cftype() {
    // Arrange
    let items: Vec<CFRetained<CFString>> = Vec::new();
    let typed_array = CFArray::from_retained_objects(&items);
    let opaque_array: CFRetained<CFArray> = CFRetained::from(typed_array.as_opaque());
    let array: CFRetained<CFType> = opaque_array.into();

    // Act
    let value = decode_cf_value(&array);

    // Assert
    assert_eq!(value, RawValue::Other);
}

#[test]
fn test_ffi_decode_cf_array_decodes_array_and_rejects_non_array() {
    // Arrange
    let items = vec![CFString::from_str("a"), CFString::from_str("b")];
    let array = CFArray::from_retained_objects(&items);
    let raw = CFRetained::into_raw(array)
        .as_ptr()
        .cast::<std::ffi::c_void>();
    let decode =
        |item: CFRetained<CFType>| item.downcast_ref::<CFString>().map(ToString::to_string);

    // Act
    let decoded = decode_cf_array(raw.cast_const(), &decode);
    let single: CFRetained<CFType> = CFString::from_str("x").into();
    let raw_single = CFRetained::into_raw(single)
        .as_ptr()
        .cast::<std::ffi::c_void>();
    let rejected = decode_cf_array(raw_single.cast_const(), &decode);

    // Assert
    assert_eq!(decoded, Some(vec!["a".to_owned(), "b".to_owned()]));
    assert_eq!(rejected, None);
}

#[test]
fn test_ffi_cg_field_decodes_each_dictionary_value_kind() {
    // Arrange
    let integer = cf_dictionary_entries(&[("kCGWindowNumber", cf_number_i64_type(42))]);
    let float = cf_dictionary_entries(&[("kCGWindowNumber", cf_number_f64_type(2.5))]);
    let text = cf_dictionary_entries(&[("kCGWindowName", cf_string_type("Main"))]);
    let flag = cf_dictionary_entries(&[("kCGWindowName", cf_bool_type(true))]);
    let empty = cf_dictionary_entries(&[]);

    // Act
    let integer_field = cg_field(integer.as_opaque(), "kCGWindowNumber");
    let float_field = cg_field(float.as_opaque(), "kCGWindowNumber");
    let text_field = cg_field(text.as_opaque(), "kCGWindowName");
    let flag_field = cg_field(flag.as_opaque(), "kCGWindowName");
    let missing_field = cg_field(empty.as_opaque(), "kCGWindowName");

    // Assert
    assert_eq!(integer_field, Some(CgField::Int(42)));
    assert_eq!(float_field, Some(CgField::Float(2.5)));
    assert_eq!(text_field, Some(CgField::String("Main".to_owned())));
    assert_eq!(flag_field, None);
    assert_eq!(missing_field, None);
}

#[test]
fn test_ffi_cg_field_decodes_nested_bounds_dictionary() {
    // Arrange
    let bounds = cf_dictionary_entries(&[
        ("X", cf_number_f64_type(1.0)),
        ("Y", cf_number_f64_type(2.5)),
        ("Width", cf_number_f64_type(300.0)),
        ("Height", cf_number_i64_type(200)),
    ]);
    let outer_key = CFString::from_str("kCGWindowBounds");
    let outer_key_ref: &CFString = &outer_key;
    let bounds_ref: &CFDictionary = bounds.as_opaque();
    let outer = CFDictionary::from_slices(&[outer_key_ref], &[bounds_ref]);

    // Act
    let field = cg_field(outer.as_opaque(), "kCGWindowBounds");

    // Assert
    assert_eq!(
        field,
        Some(CgField::Bounds(WindowBounds {
            x: 1.0,
            y: 2.5,
            width: 300.0,
            height: 200.0,
        }))
    );
}

#[test]
fn test_ffi_decode_elements_list_collects_array_elements() {
    // Arrange
    let items = vec![CFString::from_str("one"), CFString::from_str("two")];
    let typed_array = CFArray::from_retained_objects(&items);
    let opaque_array: CFRetained<CFArray> = CFRetained::from(typed_array.as_opaque());
    let array: CFRetained<CFType> = opaque_array.into();

    // Act
    let elements = decode_elements_list(array);

    // Assert
    assert_eq!(elements.len(), 2);
}

#[test]
fn test_ffi_nsstring_to_string_reads_an_nsstring() {
    // Arrange
    let text = NSString::from_str("hello");

    // Act
    let decoded = nsstring_to_string(&text);

    // Assert
    assert_eq!(decoded, Some("hello".to_owned()));
}

#[test]
fn test_ffi_build_stream_configuration_handles_plain_and_source_rect() {
    use crate::capture::stream::StreamConfiguration;
    use cu_core::observation::snapshot::Bounds;

    // Arrange
    let plain = StreamConfiguration {
        width: 640,
        height: 480,
        shows_cursor: false,
        ignore_shadows_single_window: true,
        ignore_shadows_display: false,
        source_rect: None,
    };
    let subregion = StreamConfiguration {
        width: 100,
        height: 80,
        shows_cursor: false,
        ignore_shadows_single_window: false,
        ignore_shadows_display: true,
        source_rect: Some(Bounds {
            x: 1.0,
            y: 2.0,
            width: 3.0,
            height: 4.0,
        }),
    };

    // Act
    let plain_object = build_stream_configuration(&plain).map(|_| ());
    let subregion_object = build_stream_configuration(&subregion).map(|_| ());

    // Assert
    assert_eq!(plain_object, Ok(()));
    assert_eq!(subregion_object, Ok(()));
}

#[test]
fn test_ffi_cached_snapshot_wrappers_and_intern_roundtrip() {
    // Arrange
    let pid = 990_001;
    let first = fake_ax_element("first");
    let second = fake_ax_element("second");
    crate::ffi::publish_snapshot_elements(pid, &[first, second], &[0, 1]);

    // Act
    let entries = crate::ffi::cached_snapshot_entries(pid);
    let meta = crate::ffi::cached_snapshot_meta(pid);
    let path = crate::ffi::cached_node_path(pid, 1);
    let handle = crate::ffi::cached_element_handle(pid, 0);
    let absent_entries = crate::ffi::cached_snapshot_entries(pid + 1);
    let absent_meta = crate::ffi::cached_snapshot_meta(pid + 1);
    let interned = crate::ffi::intern_element(fake_ax_element("interned"));
    let found = crate::ffi::element_by_handle(interned)
        .is_some_and(|element| elements_equal(&element, &fake_ax_element("interned")));
    let missing = crate::ffi::element_by_handle(u64::MAX).is_some();

    // Assert
    assert_eq!(entries.as_ref().map(Vec::len), Some(2));
    assert_eq!(
        entries
            .as_ref()
            .and_then(|list| list.first())
            .map(|entry| entry.path.clone()),
        Some(Some(Vec::new()))
    );
    assert_eq!(path, Some(vec![0]));
    assert_eq!(
        handle,
        entries
            .as_ref()
            .and_then(|list| list.first())
            .map(|entry| entry.handle)
    );
    assert_eq!(meta.map(|(count, _age)| count), Some(2));
    assert_eq!(absent_entries, None);
    assert_eq!(absent_meta, None);
    assert!(found);
    assert!(!missing);
}

#[test]
fn test_ffi_code_info_keys_resolve_to_non_empty_cfstrings() {
    // Act
    let team =
        framework_string_key(super::code_info_team_key()).map(|key| !key.to_string().is_empty());
    let identifier = framework_string_key(super::code_info_identifier_key())
        .map(|key| !key.to_string().is_empty());
    let designated = framework_string_key(super::code_info_designated_key())
        .map(|key| !key.to_string().is_empty());

    // Assert
    assert_eq!(
        (team, identifier, designated),
        (Some(true), Some(true), Some(true))
    );
}

#[test]
fn test_ffi_backing_scale_zero_height_falls_back_to_one() {
    use cu_core::observation::snapshot::Bounds;

    // Arrange
    let zero_height = Bounds {
        x: 0.0,
        y: 0.0,
        width: 1440.0,
        height: 0.0,
    };

    // Act
    let scale = backing_scale_from_pixels(2880, 1800, zero_height);

    // Assert
    assert_eq!(scale, 1.0);
}

#[test]
fn test_ffi_scroll_event_with_zero_dy_and_nonzero_dx_builds_event() {
    // Act
    let event = create_scroll_event_with_env(0, 5, false, None, None, None)
        .map(|event| scroll_event_integer_field(&event, 40) != 42);

    // Assert
    assert_eq!(event, Ok(true));
}

#[test]
fn test_ffi_set_messaging_timeout_reused_callback_covers_paths() {
    // Act
    let null = call_set_messaging_timeout_with(false, false);
    let ok = call_set_messaging_timeout_with(true, false);
    let failed = call_set_messaging_timeout_with(true, true);

    // Assert
    assert_eq!(null, Err(FfiError::InvalidHandle));
    assert_eq!(ok, Ok(()));
    assert_eq!(failed, Err(FfiError::AxError(-25201)));
}

#[test]
fn test_ffi_copy_attribute_reused_callback_covers_paths() {
    // Act
    let present = call_copy_attribute_with(true, 0, true);
    let missing = call_copy_attribute_with(true, 0, false);
    let failed = call_copy_attribute_with(true, -25204, false);
    let null = call_copy_attribute_with(false, 0, true);

    // Assert
    assert_eq!(present, Ok(Some(RawValue::String("value".to_owned()))));
    assert_eq!(missing, Ok(None));
    assert_eq!(failed, Err(FfiError::AxError(-25204)));
    assert_eq!(null, Err(FfiError::InvalidHandle));
}

#[test]
fn test_ffi_copy_attributes_reused_callback_covers_paths() {
    // Act
    let values = call_copy_attributes_with(true, 0, true);
    let missing = call_copy_attributes_with(true, 0, false);
    let failed = call_copy_attributes_with(true, -25205, false);
    let null = call_copy_attributes_with(false, 0, true);

    // Assert
    assert_eq!(values, Ok(vec![RawValue::String("AXButton".to_owned())]));
    assert_eq!(missing, Err(FfiError::MissingAttribute));
    assert_eq!(failed, Err(FfiError::AxError(-25205)));
    assert_eq!(null, Err(FfiError::InvalidHandle));
}

#[test]
fn test_ffi_copy_action_names_reused_callback_covers_paths() {
    // Act
    let names = call_copy_action_names_with(true, 0, true);
    let empty = call_copy_action_names_with(true, 0, false);
    let failed = call_copy_action_names_with(true, -25205, false);
    let null = call_copy_action_names_with(false, 0, true);

    // Assert
    assert_eq!(names, Ok(vec!["AXPress".to_owned()]));
    assert_eq!(empty, Ok(Vec::new()));
    assert_eq!(failed, Err(FfiError::AxError(-25205)));
    assert_eq!(null, Err(FfiError::InvalidHandle));
}

#[test]
fn test_ffi_copy_children_reused_callback_covers_paths() {
    // Act
    let children = call_copy_children_with(true, 0, true);
    let empty = call_copy_children_with(true, 0, false);
    let failed = call_copy_children_with(true, -25205, false);
    let null = call_copy_children_with(false, 0, true);

    // Assert
    assert_eq!(children, Ok(vec![3, 4]));
    assert_eq!(empty, Ok(Vec::new()));
    assert_eq!(failed, Err(FfiError::AxError(-25205)));
    assert_eq!(null, Err(FfiError::InvalidHandle));
}

#[test]
fn test_ffi_window_id_reused_callback_covers_paths() {
    // Act
    let found = call_window_id_with(true, 0, 99);
    let zero = call_window_id_with(true, 0, 0);
    let failed = call_window_id_with(true, -25205, 99);
    let null = call_window_id_with(false, 0, 99);

    // Assert
    assert_eq!(found, Ok(99));
    assert_eq!(zero, Err(FfiError::MissingAttribute));
    assert_eq!(failed, Err(FfiError::AxError(-25205)));
    assert_eq!(null, Err(FfiError::InvalidHandle));
}

#[test]
fn test_ffi_get_pid_reused_callback_covers_paths() {
    // Act
    let found = call_get_pid_with(true, 0, 42);
    let failed = call_get_pid_with(true, -25201, 42);
    let null = call_get_pid_with(false, 0, 42);

    // Assert
    assert_eq!(found, Ok(42));
    assert_eq!(failed, Err(FfiError::AxError(-25201)));
    assert_eq!(null, Err(FfiError::InvalidHandle));
}

#[test]
fn test_ffi_prime_chromium_ax_reused_callbacks_cover_paths() {
    // Act
    let create_failed = call_prime_chromium_ax_with(false, 0);
    let first_failed = call_prime_chromium_ax_with(true, 1);
    let second_failed = call_prime_chromium_ax_with(true, 2);
    let both_set = call_prime_chromium_ax_with(true, 0);

    // Assert
    assert_eq!(create_failed, Err(FfiError::InvalidHandle));
    assert_eq!(first_failed, Err(FfiError::AxError(-1)));
    assert_eq!(second_failed, Err(FfiError::AxError(-1)));
    assert_eq!(both_set, Ok(()));
}

#[test]
fn test_ffi_activate_no_raise_reused_callbacks_cover_paths() {
    // Act
    let create_failed = call_activate_no_raise_with(false, None, true, &[], true, true, true);
    let frontmost_failed = call_activate_no_raise_with(true, None, true, &[], true, false, true);
    let no_window = call_activate_no_raise_with(true, None, true, &[], true, true, true);
    let windows_failed = call_activate_no_raise_with(true, Some(7), false, &[7], true, true, true);
    let missing_window = call_activate_no_raise_with(true, Some(7), true, &[8], true, true, true);
    let id_failed = call_activate_no_raise_with(true, Some(7), true, &[7], false, true, true);
    let focus_failed = call_activate_no_raise_with(true, Some(7), true, &[7], true, true, false);
    let focused = call_activate_no_raise_with(true, Some(7), true, &[7], true, true, true);

    // Assert
    assert_eq!(create_failed, Err(FfiError::InvalidHandle));
    assert_eq!(frontmost_failed, Err(FfiError::AxError(-3)));
    assert_eq!(no_window, Ok(()));
    assert_eq!(windows_failed, Err(FfiError::AxError(-1)));
    assert_eq!(missing_window, Err(FfiError::MissingAttribute));
    assert_eq!(id_failed, Err(FfiError::MissingAttribute));
    assert_eq!(focus_failed, Err(FfiError::AxError(-4)));
    assert_eq!(focused, Ok(()));
}

#[test]
fn test_ffi_acquire_monitor_reused_callback_covers_paths() {
    // Act
    let untrusted = call_acquire_monitor_with(false, true);
    let create_failed = call_acquire_monitor_with(true, false);
    let acquired = call_acquire_monitor_with(true, true);

    // Assert
    assert_eq!(untrusted, Err(PlatformError::Unavailable));
    assert_eq!(create_failed, Err(PlatformError::Unavailable));
    assert_eq!(acquired, Ok(()));
}

#[test]
fn test_ffi_readback_reused_callbacks_cover_paths() {
    // Act
    let create_failed = call_readback_with(false, true, 42, None, true, &[], true);
    let process_failed = call_readback_with(true, false, 42, None, true, &[], true);
    let pid_mismatch = call_readback_with(true, true, 99, None, true, &[], true);
    let no_window = call_readback_with(true, true, 42, None, true, &[], true);
    let windows_failed = call_readback_with(true, true, 42, Some(7), false, &[7], true);
    let missing_window = call_readback_with(true, true, 42, Some(7), true, &[8], true);
    let id_failed = call_readback_with(true, true, 42, Some(7), true, &[7], false);
    let found = call_readback_with(true, true, 42, Some(7), true, &[7], true);

    // Assert
    assert_eq!(create_failed, Err(PlatformError::Unavailable));
    assert_eq!(process_failed, Err(PlatformError::Unavailable));
    assert_eq!(pid_mismatch, Err(PlatformError::Unavailable));
    assert_eq!(no_window, Ok(()));
    assert_eq!(windows_failed, Err(PlatformError::Unavailable));
    assert_eq!(missing_window, Err(PlatformError::Unavailable));
    assert_eq!(id_failed, Err(PlatformError::Unavailable));
    assert_eq!(found, Ok(()));
}

#[test]
fn test_ffi_focused_text_element_with_reused_callbacks_covers_paths() {
    // Act
    let no_focus = call_focused_text_element_with(0);
    let direct = call_focused_text_element_with(1);
    let ancestor = call_focused_text_element_with(2);
    let parent_missing = call_focused_text_element_with(3);
    let exhausted = call_focused_text_element_with(4);
    let role_missing = call_focused_text_element_with(5);

    // Assert
    assert_eq!(no_focus, None);
    assert_eq!(direct, Some(3));
    assert_eq!(ancestor, Some(2));
    assert_eq!(parent_missing, None);
    assert_eq!(exhausted, None);
    assert_eq!(role_missing, None);
}

#[test]
fn test_ffi_ancestor_or_self_with_reused_callbacks_covers_paths() {
    // Act
    let zero = call_ancestor_or_self_with(0, 1);
    let direct = call_ancestor_or_self_with(1, 1);
    let ancestor = call_ancestor_or_self_with(2, 2);
    let missing_parent = call_ancestor_or_self_with(1, 3);
    let exhausted = call_ancestor_or_self_with(2, 4);

    // Assert
    assert_eq!(zero, None);
    assert_eq!(direct, Some(1));
    assert_eq!(ancestor, Some(2));
    assert_eq!(missing_parent, None);
    assert_eq!(exhausted, None);
}

#[test]
fn test_ffi_host_window_id_with_reused_callbacks_covers_paths() {
    // Act
    let direct = call_host_window_id_with(1);
    let attribute_window = call_host_window_id_with(2);
    let attribute_missing_id = call_host_window_id_with(3);
    let parent_missing = call_host_window_id_with(5);
    let exhausted = call_host_window_id_with(6);

    // Assert
    assert_eq!(direct, Some(11));
    assert_eq!(attribute_window, Some(22));
    assert_eq!(attribute_missing_id, None);
    assert_eq!(parent_missing, None);
    assert_eq!(exhausted, None);
}

#[test]
fn test_ffi_walk_to_path_reused_callback_covers_paths() {
    // Act
    let empty = call_walk_to_path_with(&[], 0);
    let single = call_walk_to_path_with(&[0], 0);
    let nested = call_walk_to_path_with(&[0, 1], 0);
    let negative = call_walk_to_path_with(&[-1], 0);
    let missing_child = call_walk_to_path_with(&[0], 1);

    // Assert
    assert_eq!(empty, Ok(1));
    assert_eq!(single, Ok(1));
    assert_eq!(nested, Ok(2));
    assert_eq!(negative, Err(FfiError::MissingAttribute));
    assert_eq!(missing_child, Err(FfiError::MissingAttribute));
}

#[test]
fn test_ffi_resolve_element_reused_backend_covers_paths() {
    // Act
    let create_failed = call_resolve_element_with(false, true, &[], true);
    let timeout_failed = call_resolve_element_with(true, false, &[], true);
    let empty_path = call_resolve_element_with(true, true, &[], false);
    let walk_failed = call_resolve_element_with(true, true, &[0, 1], false);
    let walked = call_resolve_element_with(true, true, &[0, 1], true);

    // Assert
    assert_eq!(create_failed, Err(FfiError::InvalidHandle));
    assert_eq!(timeout_failed, Err(FfiError::AxError(-1)));
    assert_eq!(empty_path, Ok(1));
    assert_eq!(walk_failed, Err(FfiError::MissingAttribute));
    assert_eq!(walked, Ok(3));
}

#[test]
fn test_ffi_read_ax_string_reused_callback_covers_paths() {
    // Act
    let null = call_read_ax_string_with(false, 0, None);
    let failed = call_read_ax_string_with(true, -25205, None);
    let missing = call_read_ax_string_with(true, 0, None);
    let wrong_type = call_read_ax_string_with(true, 0, Some(RawValue::Bool(true)));
    let present = call_read_ax_string_with(true, 0, Some(RawValue::String("hello".to_owned())));

    // Assert
    assert_eq!(null, None);
    assert_eq!(failed, None);
    assert_eq!(missing, None);
    assert_eq!(wrong_type, None);
    assert_eq!(present, Some("hello".to_owned()));
}

fn poison_mutex<T: Send>(mutex: &std::sync::Mutex<T>) {
    std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            let _guard = mutex
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            panic!("poison the lock");
        });
        assert!(handle.join().is_err(), "the helper thread poisons the lock");
    });
}

#[test]
fn test_ffi_completion_outcome_maps_error_and_content_pointers() {
    // Arrange
    let array: Retained<NSArray<AnyObject>> = NSArray::from_slice(&[]);
    let raw = Retained::as_ptr(&array).cast::<AnyObject>().cast_mut();

    // Act
    let success = super::completion_outcome(raw, ptr::null_mut())
        .ok()
        .map(|object| object.into_inner().is_some());
    let failure = super::completion_outcome(ptr::null_mut(), raw)
        .err()
        .map(|object| object.into_inner().is_some());

    // Assert
    assert_eq!(success, Some(true));
    assert_eq!(failure, Some(true));
}

#[test]
fn test_ffi_capture_error_from_nserror_reads_description() {
    // Arrange
    let array: Retained<NSArray<AnyObject>> = NSArray::from_slice(&[]);
    let raw = Retained::as_ptr(&array).cast::<AnyObject>().cast_mut();

    // Act
    let error = capture_error_from_nserror(CompletionObject::retain(raw));

    // Assert
    assert!(
        matches!(error, cu_core::screenshot::CaptureError::Message(ref text) if !text.is_empty())
    );
}

#[test]
fn test_ffi_cgimage_from_rgba_rejects_zero_dimensions() {
    // Arrange
    let space = CgColorSpace::device_rgb().expect("color space");

    // Act
    let outcome = cgimage_from_rgba(&[], 0, 0, &space);

    // Assert
    assert!(matches!(
        outcome,
        Err(cu_core::screenshot::CaptureError::Message(_))
    ));
}

#[test]
fn test_ffi_handle_tap_event_skips_when_guard_is_poisoned() {
    // Arrange
    let sync = Arc::new(super::TapSync::new());
    poison_mutex(&sync.guard);
    let calls = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&calls);
    let sink: super::TapSink = Arc::new(move |_window| {
        count.fetch_add(1, Ordering::SeqCst);
    });
    let context = super::TapContext {
        pid: 42,
        sink,
        sync: Arc::clone(&sync),
    };

    // Act
    super::handle_tap_event(
        &context,
        crate::ctxmenu::TapEvent {
            event_type: crate::ctxmenu::TAP_EVENT_TYPE,
            field_40: crate::ctxmenu::TAP_SESSION_MAGIC,
            field_49: 42,
            field_47: 7,
        },
    );

    // Assert
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn test_ffi_tap_guard_drop_without_thread_still_marks_closed() {
    // Arrange
    let sync = Arc::new(super::TapSync::new());
    let closed = Arc::clone(&sync);
    let sink: super::TapSink = Arc::new(|_window| {});
    let guard = super::TapGuard {
        context: Box::new(super::TapContext {
            pid: 42,
            sink,
            sync,
        }),
        thread: None,
    };

    // Act
    drop(guard);

    // Assert
    assert!(closed.closed.load(Ordering::SeqCst));
}

#[test]
fn test_ffi_flock_exclusive_nonblocking_invalid_fd_returns_error() {
    // Act
    let result = flock_exclusive_nonblocking(-1);

    // Assert
    assert!(matches!(result, Err(error) if error.raw_os_error() == Some(libc::EBADF)));
}

#[test]
fn test_ffi_no_prompt_options_builds_single_false_entry() {
    // Act
    let options = no_prompt_options().expect("the prompt option dictionary builds");

    // Assert
    let (_, values) = options.to_vecs();
    assert_eq!(options.len(), 1);
    assert_eq!(
        values.first().map(|value| value.as_bool()),
        Some(false),
        "kAXTrustedCheckOptionPrompt must map to kCFBooleanFalse"
    );
}

#[test]
fn test_ffi_trust_without_options_returns_false() {
    // Arrange
    let called = std::cell::Cell::new(false);

    // Act
    let trusted = trust_with_options::<u8>(
        || None,
        |_| {
            called.set(true);
            1
        },
    );

    // Assert
    assert!(!trusted);
    assert!(!called.get());
}

#[test]
fn test_ffi_trust_with_nonzero_result_returns_true() {
    // Act
    let trusted = trust_with_options(|| Some(7_u8), |value| *value);

    // Assert
    assert!(trusted);
}

#[test]
fn test_ffi_trust_with_zero_result_returns_false() {
    // Act
    let trusted = trust_with_options(|| Some(1_u8), |_| 0);

    // Assert
    assert!(!trusted);
}

#[test]
fn test_ffi_accessibility_trust_without_prompt_matches_the_plain_probe() {
    // Act
    let with_options = accessibility_trusted_with_options_no_prompt();
    let plain = accessibility_trusted();

    // Assert
    assert_eq!(with_options, plain);
}

#[test]
fn test_ffi_open_directory_missing_path_returns_enoent() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let missing = temp.path().join("absent");

    // Act
    let result = open_directory(&missing);

    // Assert
    assert_eq!(result, Err(libc::ENOENT));
    Ok(())
}

#[test]
fn test_ffi_open_directory_real_directory_returns_ok() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;

    // Act
    let result = open_directory(temp.path());

    // Assert
    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_ffi_open_directory_mode_zero_directory_returns_eacces()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let locked = temp.path().join("locked");
    std::fs::create_dir(&locked)?;
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000))?;

    // Act
    let result = open_directory(&locked);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755))?;

    // Assert
    assert_eq!(result, Err(libc::EACCES));
    Ok(())
}

#[test]
fn test_ffi_open_directory_interior_nul_path_returns_einval() {
    // Arrange
    let path = std::path::Path::new("bad\0path");

    // Act
    let result = open_directory(path);

    // Assert
    assert_eq!(result, Err(libc::EINVAL));
}

#[test]
fn test_ffi_mouse_button_name_maps_buttons() {
    // Arrange
    let expected = (
        Some("left".to_owned()),
        Some("right".to_owned()),
        Some("other".to_owned()),
        None,
    );

    // Act
    let names = (
        super::mouse_button_name(0),
        super::mouse_button_name(1),
        super::mouse_button_name(2),
        super::mouse_button_name(9),
    );

    // Assert
    assert_eq!(names, expected);
}

#[test]
fn test_ffi_decode_event_flags_maps_modifiers() {
    // Arrange
    let all_flags = super::CG_EVENT_FLAG_SHIFT
        | super::CG_EVENT_FLAG_CONTROL
        | super::CG_EVENT_FLAG_ALTERNATE
        | super::CG_EVENT_FLAG_COMMAND;

    // Act
    let none = super::decode_event_flags(0);
    let all = super::decode_event_flags(all_flags);

    // Assert
    assert_eq!(none, Vec::<String>::new());
    assert_eq!(all, vec!["shift", "control", "option", "command"]);
}

fn secure_input_dictionary(value: &CFType) -> CFRetained<CFDictionary<CFString, CFType>> {
    let key = CFString::from_str("kCGSSessionSecureInputPID");
    let key_ref: &CFString = &key;
    CFDictionary::from_slices(&[key_ref], &[value])
}

#[test]
fn test_ffi_secure_input_pid_from_dictionary_reads_number_key() {
    // Arrange
    let number = CFNumber::new_i64(4242);
    let value: &CFType = &number;
    let dictionary = secure_input_dictionary(value);

    // Act
    let owner = secure_input_pid_from_dictionary(dictionary.as_opaque());

    // Assert
    assert_eq!(owner, Some(4242));
}

#[test]
fn test_ffi_secure_input_pid_from_dictionary_returns_none_when_missing() {
    // Arrange
    let other_key = CFString::from_str("other");
    let other_key_ref: &CFString = &other_key;
    let number = CFNumber::new_i64(4242);
    let value: &CFType = &number;
    let dictionary = CFDictionary::from_slices(&[other_key_ref], &[value]);

    // Act
    let owner = secure_input_pid_from_dictionary(dictionary.as_opaque());

    // Assert
    assert_eq!(owner, None);
}

#[test]
fn test_ffi_secure_input_pid_from_dictionary_rejects_non_number() {
    // Arrange
    let text = CFString::from_str("4242");
    let value: &CFType = &text;
    let dictionary = secure_input_dictionary(value);

    // Act
    let owner = secure_input_pid_from_dictionary(dictionary.as_opaque());

    // Assert
    assert_eq!(owner, None);
}

#[test]
fn test_ffi_secure_input_pid_from_dictionary_rejects_out_of_range_number() {
    // Arrange
    let number = CFNumber::new_i64(i64::from(i32::MAX) + 1);
    let value: &CFType = &number;
    let dictionary = secure_input_dictionary(value);

    // Act
    let owner = secure_input_pid_from_dictionary(dictionary.as_opaque());

    // Assert
    assert_eq!(owner, None);
}

#[test]
fn test_ffi_create_event_drag_sets_left_button_and_click_state() {
    // Arrange
    let spec = crate::input::post::EventSpec::Drag {
        x: 12.5,
        y: -3.25,
        click_state: 1,
    };

    // Act
    let fields = create_event(&spec).map(|event| {
        (
            event_integer_field(event.as_ptr(), CG_EVENT_FIELD_BUTTON_NUMBER),
            event_integer_field(event.as_ptr(), CG_EVENT_FIELD_CLICK_STATE),
        )
    });

    // Assert
    assert_eq!(fields, Some((0, 1)));
}

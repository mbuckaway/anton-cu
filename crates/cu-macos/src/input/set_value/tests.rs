// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the macOS `set_value` host seams (RE4 RT41).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use cu_core::input::set_value::{
    ElementHandle, FocusClickRequest, SetValueHost, decode_type_text_args, encode_type_text_args,
};
use cu_core::platform::{AppClassification, AppLabel, PlatformError};
use cu_core::result::OkResult;
use cu_core::tools::type_text::Args as TypeTextArgs;

use super::{MacSetValueHost, SetValueSeams, classify_set_value_app, dispatch_type_text_payload};

const TARGET_PID: i32 = 42;
const ELEMENT: ElementHandle = ElementHandle(9);

fn type_text_args() -> TypeTextArgs {
    TypeTextArgs {
        activate: None,
        app: None,
        clear: None,
        index: Some(1),
        pid: Some(TARGET_PID),
        screenshot_id: None,
        snapshot_id: None,
        submit: Some(false),
        text: "hello".to_owned(),
        window_id: Some(7),
        x: None,
        y: None,
    }
}

fn focus_request() -> FocusClickRequest {
    FocusClickRequest {
        pid: TARGET_PID,
        input_pid: TARGET_PID,
        window_id: Some(7),
        element: ELEMENT,
        role: Some("AXTextField".to_owned()),
        is_electron_input: false,
    }
}

fn marked_result() -> OkResult {
    let mut result = cu_core::input::verify::unverifiable();
    result.message = Some("pending".to_owned());
    result
}

type Counters = Vec<Arc<AtomicUsize>>;

fn counted_seams() -> (SetValueSeams, Counters) {
    let counts: Vec<Arc<AtomicUsize>> = (0..18).map(|_| Arc::new(AtomicUsize::new(0))).collect();
    let mut next = counts.iter().map(Arc::clone);
    let cached = next.next().unwrap_or_default();
    let resolve = next.next().unwrap_or_default();
    let native = next.next().unwrap_or_default();
    let role = next.next().unwrap_or_default();
    let classify = next.next().unwrap_or_default();
    let pending = next.next().unwrap_or_default();
    let record = next.next().unwrap_or_default();
    let ax_set = next.next().unwrap_or_default();
    let ax_read = next.next().unwrap_or_default();
    let focus = next.next().unwrap_or_default();
    let visible = next.next().unwrap_or_default();
    let renderer = next.next().unwrap_or_default();
    let encode = next.next().unwrap_or_default();
    let dispatch = next.next().unwrap_or_default();
    let clear = next.next().unwrap_or_default();
    let type_fn = next.next().unwrap_or_default();
    let sleep = next.next().unwrap_or_default();
    let env = next.next().unwrap_or_default();
    let seams = SetValueSeams {
        cached_element: Arc::new(move |_pid, _index| {
            cached.fetch_add(1, Ordering::SeqCst);
            Some(ELEMENT)
        }),
        resolve_element: Arc::new(move |_pid, _index| {
            resolve.fetch_add(1, Ordering::SeqCst);
            Some(ELEMENT)
        }),
        is_native_sheet: Arc::new(move |_element| {
            native.fetch_add(1, Ordering::SeqCst);
            Some(true)
        }),
        element_role: Arc::new(move |_pid, _element| {
            role.fetch_add(1, Ordering::SeqCst);
            Some("AXTextField".to_owned())
        }),
        classify_app: Arc::new(move |_pid| {
            classify.fetch_add(1, Ordering::SeqCst);
            AppClassification::default()
        }),
        pending_guard: Arc::new(move |_pid, _window_id, _operation| {
            pending.fetch_add(1, Ordering::SeqCst);
            Some(marked_result())
        }),
        record_action: Arc::new(move |_pid, _index, _kind| {
            record.fetch_add(1, Ordering::SeqCst);
        }),
        ax_set_value: Arc::new(move |_pid, _element, _value| {
            ax_set.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
        ax_string_value: Arc::new(move |_pid, _element| {
            ax_read.fetch_add(1, Ordering::SeqCst);
            Some("hello".to_owned())
        }),
        focus_click: Arc::new(move |_request| {
            focus.fetch_add(1, Ordering::SeqCst);
        }),
        visible_fraction: Arc::new(move |_pid| {
            visible.fetch_add(1, Ordering::SeqCst);
            Some(1.0)
        }),
        renderer: Arc::new(move |_pid| {
            renderer.fetch_add(1, Ordering::SeqCst);
            false
        }),
        encode_type_text: Arc::new(move |args| {
            encode.fetch_add(1, Ordering::SeqCst);
            encode_type_text_args(args)
        }),
        dispatch_type_text: Arc::new(move |_pid, _payload| {
            dispatch.fetch_add(1, Ordering::SeqCst);
            marked_result()
        }),
        electron_clear: Arc::new(move |_pid, _element| {
            clear.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
        electron_type: Arc::new(move |_pid, _element, _value| {
            type_fn.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }),
        sleep: Arc::new(move |_duration| {
            sleep.fetch_add(1, Ordering::SeqCst);
        }),
        env: Arc::new(move |_key| {
            env.fetch_add(1, Ordering::SeqCst);
            Some("0".to_owned())
        }),
    };
    (seams, counts)
}

#[test]
fn test_set_value_mac_host_delegates_every_method_to_its_seams() {
    // Arrange
    let (seams, counts) = counted_seams();
    let host = MacSetValueHost::with_seams(seams);
    let args = type_text_args();

    // Act
    let cached = host.cached_element(TARGET_PID, 1);
    let resolved = host.resolve_element(TARGET_PID, 1);
    let native = host.is_independent_native_sheet_text_field(ELEMENT);
    let role = host.element_role(TARGET_PID, ELEMENT);
    let app = host.classify_app(TARGET_PID);
    let pending = host.pending_editor_write_guard(TARGET_PID, Some(7), 11);
    host.record_action(TARGET_PID, 1, 8);
    let set = host.ax_set_value(TARGET_PID, ELEMENT, "hello");
    let read = host.ax_string_value(TARGET_PID, ELEMENT);
    host.focus_click_for_set_value(&focus_request());
    let visible = host.resolve_window_visible_fraction(TARGET_PID);
    let renderer = host.renderer_editing_family(TARGET_PID);
    let encoded = host.encode_type_text_args(&args);
    let dispatched = host.dispatch_type_text(TARGET_PID, "payload");
    let cleared = host.electron_clear(TARGET_PID, ELEMENT);
    let typed = host.electron_type(TARGET_PID, ELEMENT, "hello");
    host.sleep(Duration::from_millis(100));
    let env = host.axwrite_first_env("ANTON_CU_SET_VALUE_AXWRITE_FIRST");

    // Assert
    assert_eq!(cached, Some(ELEMENT));
    assert_eq!(resolved, Some(ELEMENT));
    assert_eq!(native, Some(true));
    assert_eq!(role.as_deref(), Some("AXTextField"));
    assert_eq!(app, AppClassification::default());
    assert_eq!(pending, Some(marked_result()));
    assert_eq!(set, Ok(()));
    assert_eq!(read.as_deref(), Some("hello"));
    assert_eq!(visible, Some(1.0));
    assert!(!renderer);
    assert_eq!(
        encoded.as_deref().and_then(decode_type_text_args),
        Some(args)
    );
    assert_eq!(dispatched, marked_result());
    assert_eq!(cleared, Ok(()));
    assert_eq!(typed, Ok(()));
    assert_eq!(env.as_deref(), Some("0"));
    let seen: Vec<usize> = counts
        .iter()
        .map(|count| count.load(Ordering::SeqCst))
        .collect();
    assert_eq!(seen, vec![1; 18]);
}

#[test]
fn test_set_value_mac_classify_set_value_app_classifies_electron() {
    // Arrange
    let electron = AppLabel {
        bundle_id: Some("com.microsoft.vscode".to_owned()),
        name: None,
    };
    let native = AppLabel {
        bundle_id: Some("com.apple.Notes".to_owned()),
        name: Some("Notes".to_owned()),
    };

    // Act
    let electron_app = classify_set_value_app(Some(&electron));
    let native_app = classify_set_value_app(Some(&native));
    let missing_app = classify_set_value_app(None);

    // Assert
    assert!(electron_app.is_electron);
    assert!(!native_app.is_electron);
    assert!(!native_app.has_cef);
    assert_eq!(missing_app, AppClassification::default());
}

#[test]
fn test_set_value_mac_encode_type_text_args_serializes() {
    // Arrange
    let args = type_text_args();

    // Act
    let encoded = encode_type_text_args(&args);

    // Assert
    assert_eq!(
        encoded.as_deref().and_then(decode_type_text_args),
        Some(args)
    );
}

#[test]
fn test_set_value_mac_dispatch_type_text_rejects_invalid_payload() {
    // Arrange / Act
    let result = dispatch_type_text_payload(TARGET_PID, "not json");

    // Assert
    assert_eq!(result, cu_core::error::ToolFailure::BadArgs.into_result());
}

#[test]
fn test_set_value_mac_dispatch_type_text_refuses_valid_payload_typed() {
    // Arrange
    let encoded = encode_type_text_args(&type_text_args()).unwrap_or_default();

    // Act
    let result = dispatch_type_text_payload(TARGET_PID, &encoded);

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("platform service unavailable")
    );
}

#[test]
fn test_set_value_mac_system_seams_degrade_typed() {
    // Arrange
    let host = MacSetValueHost::system();
    let args = type_text_args();
    let encoded = encode_type_text_args(&args).unwrap_or_default();

    // Act
    let cached = host.cached_element(TARGET_PID, 1);
    let resolved = host.resolve_element(TARGET_PID, 1);
    let native = host.is_independent_native_sheet_text_field(ELEMENT);
    let role = host.element_role(TARGET_PID, ELEMENT);
    let app = host.classify_app(TARGET_PID);
    let pending = host.pending_editor_write_guard(TARGET_PID, Some(7), 11);
    host.record_action(TARGET_PID, 1, 8);
    let set = host.ax_set_value(TARGET_PID, ELEMENT, "hello");
    let read = host.ax_string_value(TARGET_PID, ELEMENT);
    host.focus_click_for_set_value(&focus_request());
    let visible = host.resolve_window_visible_fraction(TARGET_PID);
    let renderer = host.renderer_editing_family(TARGET_PID);
    let encoded_seam = host.encode_type_text_args(&args);
    let dispatched = host.dispatch_type_text(TARGET_PID, &encoded);
    let cleared = host.electron_clear(TARGET_PID, ELEMENT);
    let typed = host.electron_type(TARGET_PID, ELEMENT, "hello");
    host.sleep(Duration::ZERO);
    let env = host.axwrite_first_env("ANTON_CU_TEST_UNSET_SET_VALUE_ENV");

    // Assert
    assert_eq!(cached, None);
    assert_eq!(resolved, None);
    assert_eq!(native, None);
    assert_eq!(role, None);
    assert_eq!(app, AppClassification::default());
    assert_eq!(
        pending.and_then(|result| result.error),
        Some(PlatformError::Unavailable.to_string())
    );
    assert_eq!(set, Err(PlatformError::Unavailable));
    assert_eq!(read, None);
    assert_eq!(visible, None);
    assert!(!renderer);
    assert_eq!(encoded_seam, Some(encoded));
    assert_eq!(
        dispatched,
        cu_core::error::ToolFailure::preflight(PlatformError::Unavailable.to_string())
            .into_result()
    );
    assert_eq!(cleared, Err(PlatformError::Unavailable));
    assert_eq!(typed, Err(PlatformError::Unavailable));
    assert_eq!(env, None);
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the macOS `set_value` host seams (RE4 RT41).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::clock::MockClock;
use cu_core::input::Cancellation;
use cu_core::input::pending_writes::{Entry, LaunchDate, Operation, PendingEditorWrites, Scope};
use cu_core::input::set_value::{
    ElementHandle, FocusClickRequest, SetValueControl, SetValueHost, SetValueRequest,
    decode_type_text_args, encode_type_text_args, set_value,
};
use cu_core::platform::{AppClassification, AppLabel, PlatformError, WindowBounds};
use cu_core::result::OkResult;
use cu_core::tools::type_text::Args as TypeTextArgs;

use crate::ax::chromium::MockBundleInfoSource;
use crate::ffi::{RawAxWindow, RawCgWindowInfo};

use super::{
    MacSetValueHost, PendingGuardInputs, SetValueSeams, classify_set_value_app,
    dispatch_type_text_payload, dispatch_type_text_with, electron_clear_with, electron_type_with,
    pending_editor_write_guard, visible_fraction_from_window_lists,
};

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
    let debug = format!("{host:?}");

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
    assert!(debug.contains("MacSetValueHost"));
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
    let mut source = MockBundleInfoSource::new();
    source
        .expect_bundle_url()
        .with(mockall::predicate::eq(42))
        .times(1)
        .return_const(None);
    source
        .expect_bundle_url()
        .with(mockall::predicate::eq(43))
        .times(1)
        .return_const(None);
    source
        .expect_bundle_url()
        .with(mockall::predicate::eq(44))
        .times(1)
        .return_const(None);

    // Act
    let electron_app = classify_set_value_app(Some(&electron), 42, &source);
    let native_app = classify_set_value_app(Some(&native), 43, &source);
    let missing_app = classify_set_value_app(None, 44, &source);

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
fn test_set_value_dispatch_type_text_with_valid_payload_runs_decoded_request() {
    // Arrange
    let encoded = encode_type_text_args(&type_text_args()).unwrap_or_default();

    // Act
    let result = dispatch_type_text_with(TARGET_PID, &encoded, |request| {
        assert_eq!(request.pid, TARGET_PID);
        assert_eq!(request.text, "hello");
        assert_eq!(request.index, Some(1));
        assert_eq!(request.window_id, Some(7));
        assert!(!request.submit);
        assert!(!request.clear);
        assert!(!request.activate);
        marked_result()
    });

    // Assert
    assert_eq!(result, marked_result());
}

#[test]
fn test_set_value_dispatch_type_text_with_invalid_payload_returns_bad_args() {
    // Arrange
    let called = std::cell::Cell::new(false);

    // Act
    let result = dispatch_type_text_with(TARGET_PID, "not json", |_request| {
        called.set(true);
        marked_result()
    });

    // Assert
    assert_eq!(result, cu_core::error::ToolFailure::BadArgs.into_result());
    assert!(!called.get());
}

#[test]
fn test_set_value_pending_guard_allows_when_no_entry_matches() {
    // Arrange
    let mut pending = PendingEditorWrites::new();
    let operation = Operation::Other;

    // Act
    let result = pending_editor_write_guard(
        &mut pending,
        &PendingGuardInputs {
            pid: TARGET_PID,
            scope: None,
            operation: &operation,
            replacement_confirms: &|_entry| false,
        },
    );

    // Assert
    assert_eq!(result, None);
}

#[test]
fn test_set_value_pending_guard_blocks_when_pid_entry_exists_without_scope() {
    // Arrange
    let mut pending = PendingEditorWrites::new();
    let scope = Scope {
        pid: TARGET_PID,
        launch_date: LaunchDate::from_bits(7),
        window: Some("9".to_owned()),
    };
    let operation = Operation::Other;
    let id = pending.record_unverified(scope, operation.clone());
    let expected = format!(
        "pending editor write {id} blocks this write; observe the field with get_app_state before retrying"
    );

    // Act
    let result = pending_editor_write_guard(
        &mut pending,
        &PendingGuardInputs {
            pid: TARGET_PID,
            scope: None,
            operation: &operation,
            replacement_confirms: &|_entry| false,
        },
    );

    // Assert
    assert_eq!(result.and_then(|result| result.error), Some(expected));
}

fn pending_scope() -> Scope {
    Scope {
        pid: TARGET_PID,
        launch_date: LaunchDate::from_bits(7),
        window: Some("9".to_owned()),
    }
}

fn edit_operation() -> Operation {
    Operation::Edit {
        text: "hello".to_owned(),
        clear: false,
        format: "text".to_owned(),
    }
}

fn seeded_entry(pending: &mut PendingEditorWrites, scope: &Scope, operation: Operation) -> Entry {
    let id = pending.record_unverified(scope.clone(), operation.clone());
    Entry {
        id,
        operation,
        expected_content: None,
        allows_replacement_confirmation: false,
        reconciled: false,
        transformed: false,
        earlier_unverified: Vec::new(),
        continuation_matches: None,
        continuation_preparation_matches: None,
        edit_authorization: None,
        continuation_target_matches: None,
        confirms_original_effect: Box::new(|| false),
        confirms_transformed_effect: None,
    }
}

#[test]
fn test_set_value_pending_guard_blocks_confirmed_replay_as_acknowledged() {
    // Arrange
    let mut pending = PendingEditorWrites::new();
    let scope = pending_scope();
    let operation = edit_operation();
    let mut entry = seeded_entry(&mut pending, &scope, operation.clone());
    entry.reconciled = true;
    pending.insert(scope.clone(), entry);

    // Act
    let result = pending_editor_write_guard(
        &mut pending,
        &PendingGuardInputs {
            pid: TARGET_PID,
            scope: Some(&scope),
            operation: &operation,
            replacement_confirms: &|_entry| false,
        },
    );

    // Assert
    assert!(matches!(result, Some(result) if !result.ok && result.error.is_some()));
}

#[test]
fn test_set_value_pending_guard_blocks_transformed_replay() {
    // Arrange
    let mut pending = PendingEditorWrites::new();
    let scope = pending_scope();
    let operation = edit_operation();
    let mut entry = seeded_entry(&mut pending, &scope, operation.clone());
    entry.transformed = true;
    pending.insert(scope.clone(), entry);

    // Act
    let result = pending_editor_write_guard(
        &mut pending,
        &PendingGuardInputs {
            pid: TARGET_PID,
            scope: Some(&scope),
            operation: &operation,
            replacement_confirms: &|_entry| false,
        },
    );

    // Assert
    assert!(matches!(result, Some(result) if !result.ok && result.error.is_some()));
}

#[test]
fn test_set_value_pending_guard_blocks_unverified_continuation_replay() {
    // Arrange
    let mut pending = PendingEditorWrites::new();
    let scope = pending_scope();
    let operation = edit_operation();
    let mut entry = seeded_entry(&mut pending, &scope, operation.clone());
    entry.continuation_matches = Some(Box::new(|| true));
    pending.insert(scope.clone(), entry);

    // Act
    let result = pending_editor_write_guard(
        &mut pending,
        &PendingGuardInputs {
            pid: TARGET_PID,
            scope: Some(&scope),
            operation: &operation,
            replacement_confirms: &|_entry| false,
        },
    );

    // Assert
    assert!(matches!(result, Some(result) if !result.ok && result.error.is_some()));
}

#[test]
fn test_set_value_pending_guard_blocks_default_unreconciled_entry() {
    // Arrange
    let mut pending = PendingEditorWrites::new();
    let scope = pending_scope();
    let operation = edit_operation();
    let entry = seeded_entry(&mut pending, &scope, operation.clone());
    pending.insert(scope.clone(), entry);

    // Act
    let result = pending_editor_write_guard(
        &mut pending,
        &PendingGuardInputs {
            pid: TARGET_PID,
            scope: Some(&scope),
            operation: &operation,
            replacement_confirms: &|_entry| false,
        },
    );

    // Assert
    assert!(matches!(result, Some(result) if !result.ok && result.error.is_some()));
}

#[test]
fn test_set_value_visible_fraction_from_window_lists_returns_visible_fraction() {
    // Arrange
    let ax_windows = [RawAxWindow {
        window_id: Some(7),
        subrole: None,
        title: None,
        position: Some([0.0, 0.0]),
        size: Some([100.0, 100.0]),
    }];
    let cg_windows = [RawCgWindowInfo {
        window_number: Some(7),
        owner_pid: Some(i64::from(TARGET_PID)),
        layer: Some(0),
        bounds: Some(WindowBounds {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        }),
        title: None,
    }];

    // Act
    let fraction = visible_fraction_from_window_lists(TARGET_PID, &ax_windows, &cg_windows);

    // Assert
    assert_eq!(fraction, Some(1.0));
}

#[test]
fn test_set_value_visible_fraction_from_window_lists_missing_window_is_none() {
    // Arrange / Act
    let fraction = visible_fraction_from_window_lists(TARGET_PID, &[], &[]);

    // Assert
    assert_eq!(fraction, None);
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
    let dispatched = host.dispatch_type_text(TARGET_PID, "not json");
    let cleared = host.electron_clear(0, ELEMENT);
    let typed = host.electron_type(0, ELEMENT, "hello");
    host.sleep(Duration::ZERO);
    let env = host.axwrite_first_env("ANTON_CU_TEST_UNSET_SET_VALUE_ENV");

    // Assert
    assert_eq!(cached, None);
    assert_eq!(resolved, None);
    assert_eq!(native, Some(false));
    assert_eq!(role, None);
    assert_eq!(app, AppClassification::default());
    assert_eq!(pending, None);
    assert_eq!(set, Err(PlatformError::Unavailable));
    assert_eq!(read, None);
    assert_eq!(visible, None);
    assert!(!renderer);
    assert_eq!(encoded_seam, Some(encoded));
    assert_eq!(
        dispatched,
        cu_core::error::ToolFailure::BadArgs.into_result()
    );
    assert_eq!(cleared, Err(PlatformError::Denied));
    assert_eq!(typed, Err(PlatformError::Denied));
    assert_eq!(env, None);
}

#[test]
fn test_set_value_mac_system_seams_measured_false_with_real_cached_snapshot() {
    // Arrange
    let pid = i32::try_from(std::process::id()).unwrap_or(1);
    let app = crate::ffi::create_application(pid).expect("application element");
    crate::ffi::publish_snapshot_elements(pid, &[app], &[0]);
    let host = MacSetValueHost::system();

    // Act
    let cached = host.cached_element(pid, 0);
    let native = cached.map(|element| host.is_independent_native_sheet_text_field(element));

    // Assert
    assert_eq!(native, Some(Some(false)));
}

#[test]
fn test_set_value_dispatch_type_text_with_reused_runner_handles_both_payloads() {
    // Arrange
    let encoded = encode_type_text_args(&type_text_args()).unwrap_or_default();
    let calls = std::cell::Cell::new(0_usize);
    let runner = |_request: &cu_core::input::type_text::TypeTextRequest| {
        calls.set(calls.get() + 1);
        marked_result()
    };
    let bad = cu_core::error::ToolFailure::BadArgs.into_result();

    // Act
    let invalid = dispatch_type_text_with(TARGET_PID, "not json", runner);
    let invalid_again = dispatch_type_text_with(TARGET_PID, "also not json", runner);
    let valid = dispatch_type_text_with(TARGET_PID, &encoded, runner);
    let valid_again = dispatch_type_text_with(TARGET_PID, &encoded, runner);

    // Assert
    assert_eq!((invalid, invalid_again), (bad.clone(), bad));
    assert_eq!((valid, valid_again), (marked_result(), marked_result()));
    assert_eq!(calls.get(), 2);
}

type EventLog = Arc<Mutex<Vec<String>>>;

fn push_event(log: &EventLog, event: String) {
    let _ = log.lock().map(|mut guard| guard.push(event));
}

fn event_snapshot(log: &EventLog) -> Vec<String> {
    log.lock().map(|guard| guard.clone()).unwrap_or_default()
}

fn electron_seams(
    clear_result: Option<PlatformError>,
    env_value: Option<&str>,
    readback: Option<&str>,
) -> (SetValueSeams, EventLog) {
    let log: EventLog = Arc::new(Mutex::new(Vec::new()));
    let cached = Arc::clone(&log);
    let native = Arc::clone(&log);
    let pending = Arc::clone(&log);
    let record = Arc::clone(&log);
    let classify = Arc::clone(&log);
    let resolve = Arc::clone(&log);
    let role = Arc::clone(&log);
    let env = Arc::clone(&log);
    let clear = Arc::clone(&log);
    let type_fn = Arc::clone(&log);
    let focus = Arc::clone(&log);
    let ax_set = Arc::clone(&log);
    let read = Arc::clone(&log);
    let sleep = Arc::clone(&log);
    let env_value = env_value.map(str::to_owned);
    let readback = readback.map(str::to_owned);
    let seams = SetValueSeams {
        cached_element: Arc::new(move |_pid, _index| {
            push_event(&cached, "cached".to_owned());
            None
        }),
        resolve_element: Arc::new(move |_pid, _index| {
            push_event(&resolve, "resolve".to_owned());
            Some(ELEMENT)
        }),
        is_native_sheet: Arc::new(move |_element| {
            push_event(&native, "sheet".to_owned());
            Some(false)
        }),
        element_role: Arc::new(move |_pid, _element| {
            push_event(&role, "role".to_owned());
            Some("AXTextArea".to_owned())
        }),
        classify_app: Arc::new(move |_pid| {
            push_event(&classify, "classify".to_owned());
            AppClassification {
                is_electron: true,
                has_cef: false,
                has_chromium_input_surface: true,
            }
        }),
        pending_guard: Arc::new(move |_pid, _window_id, _operation| {
            push_event(&pending, "pending".to_owned());
            None
        }),
        record_action: Arc::new(move |_pid, _index, _kind| {
            push_event(&record, "record".to_owned());
        }),
        ax_set_value: Arc::new(move |_pid, _element, _value| {
            push_event(&ax_set, "ax_set".to_owned());
            Ok(())
        }),
        ax_string_value: Arc::new(move |_pid, _element| {
            push_event(&read, "read".to_owned());
            readback.clone()
        }),
        focus_click: Arc::new(move |_request| {
            push_event(&focus, "focus".to_owned());
        }),
        visible_fraction: Arc::new(|_pid| None),
        renderer: Arc::new(|_pid| false),
        encode_type_text: Arc::new(encode_type_text_args),
        dispatch_type_text: Arc::new(|_pid, _payload| marked_result()),
        electron_clear: Arc::new(move |_pid, _element| {
            push_event(&clear, "clear".to_owned());
            clear_result.map_or(Ok(()), Err)
        }),
        electron_type: Arc::new(move |_pid, _element, value| {
            push_event(&type_fn, format!("type:{value}"));
            Ok(())
        }),
        sleep: Arc::new(move |_duration| {
            push_event(&sleep, "sleep".to_owned());
        }),
        env: Arc::new(move |_key| {
            push_event(&env, "env".to_owned());
            env_value.clone()
        }),
    };
    (seams, log)
}

fn electron_request() -> SetValueRequest {
    SetValueRequest {
        pid: TARGET_PID,
        index: 1,
        value: "hello".to_owned(),
        window_id: Some(7),
    }
}

fn run_electron_set_value(seams: SetValueSeams, clock_calls: usize) -> OkResult {
    let host = MacSetValueHost::with_seams(seams);
    let request = electron_request();
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(clock_calls)
        .return_const(Duration::ZERO);
    let control = SetValueControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    set_value(&request, &host, &control)
}

#[test]
fn test_set_value_electron_clear_with_posts_cmd_a_then_delete() {
    // Arrange
    let log: EventLog = Arc::new(Mutex::new(Vec::new()));
    let log_ref = Arc::clone(&log);
    let post_key = move |pid: i32, code: u16, flags: u64| {
        push_event(&log_ref, format!("{pid}:{code}:{flags}"));
        Ok(())
    };

    // Act
    let result = electron_clear_with(TARGET_PID, post_key);

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        event_snapshot(&log),
        vec!["42:0:1048576".to_owned(), "42:51:0".to_owned(),]
    );
}

#[test]
fn test_set_value_electron_clear_with_propagates_first_post_error() {
    // Arrange
    let calls = AtomicUsize::new(0);
    let post_key = |_pid: i32, _code: u16, _flags: u64| match calls.fetch_add(1, Ordering::SeqCst) {
        0 => Err(PlatformError::Denied),
        _ => Ok(()),
    };

    // Act
    let result = electron_clear_with(TARGET_PID, post_key);

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn test_set_value_electron_clear_with_propagates_second_post_error() {
    // Arrange
    let calls = AtomicUsize::new(0);
    let post_key = |_pid: i32, _code: u16, _flags: u64| match calls.fetch_add(1, Ordering::SeqCst) {
        0 => Ok(()),
        _ => Err(PlatformError::Unavailable),
    };

    // Act
    let result = electron_clear_with(TARGET_PID, post_key);

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn test_set_value_electron_clear_with_rejects_non_positive_pid() {
    // Arrange
    let calls = AtomicUsize::new(0);
    let post_key = |_pid: i32, _code: u16, _flags: u64| {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(())
    };

    // Act
    let zero = electron_clear_with(0, post_key);
    let negative = electron_clear_with(-1, post_key);

    // Assert
    assert_eq!(zero, Err(PlatformError::Denied));
    assert_eq!(negative, Err(PlatformError::Denied));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn test_set_value_electron_type_with_posts_exact_unicode_text() {
    // Arrange
    let log: EventLog = Arc::new(Mutex::new(Vec::new()));
    let text_log = Arc::clone(&log);
    let post_text = move |pid: i32, text: &str| {
        push_event(&text_log, format!("text:{pid}:{text}"));
        Ok(())
    };

    // Act
    let result = electron_type_with(TARGET_PID, "x\n😀", post_text);

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(event_snapshot(&log), vec!["text:42:x\n😀".to_owned()]);
}

#[test]
fn test_set_value_electron_type_with_propagates_post_text_error() {
    // Arrange
    let post_text = |_pid: i32, _text: &str| Err(PlatformError::TimedOut);

    // Act
    let result = electron_type_with(TARGET_PID, "hello", post_text);

    // Assert
    assert_eq!(result, Err(PlatformError::TimedOut));
}

#[test]
fn test_set_value_electron_type_with_rejects_non_positive_pid() {
    // Arrange
    let calls = AtomicUsize::new(0);
    let post_text = |_pid: i32, _text: &str| {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(())
    };

    // Act
    let result = electron_type_with(0, "hello", post_text);

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn test_set_value_mac_system_electron_seams_use_pid_and_ffi_boundary() {
    // Arrange
    let log: EventLog = Arc::new(Mutex::new(Vec::new()));
    let key_log = Arc::clone(&log);
    let text_log = Arc::clone(&log);
    let post_key = move |pid: i32, code: u16, flags: u64| {
        push_event(&key_log, format!("key:{pid}:{code}:{flags}"));
        Ok(())
    };
    let post_text = move |pid: i32, text: &str| {
        push_event(&text_log, format!("text:{pid}:{text}"));
        Ok(())
    };
    let seams = super::system_seams_with(Arc::new(post_key), Arc::new(post_text));
    let host = MacSetValueHost::with_seams(seams);

    // Act
    let cleared = host.electron_clear(TARGET_PID, ELEMENT);
    let typed = host.electron_type(TARGET_PID, ELEMENT, "x");

    // Assert
    assert_eq!(cleared, Ok(()));
    assert_eq!(typed, Ok(()));
    assert_eq!(
        event_snapshot(&log),
        vec![
            "key:42:0:1048576".to_owned(),
            "key:42:51:0".to_owned(),
            "text:42:x".to_owned(),
        ]
    );
}

#[test]
fn test_set_value_mac_system_electron_seams_propagate_ffi_errors() {
    // Arrange
    let post_key = |_pid: i32, _code: u16, _flags: u64| Err(PlatformError::Denied);
    let post_text = |_pid: i32, _text: &str| Err(PlatformError::TimedOut);
    let seams = super::system_seams_with(Arc::new(post_key), Arc::new(post_text));
    let host = MacSetValueHost::with_seams(seams);

    // Act
    let cleared = host.electron_clear(TARGET_PID, ELEMENT);
    let typed = host.electron_type(TARGET_PID, ELEMENT, "x");

    // Assert
    assert_eq!(cleared, Err(PlatformError::Denied));
    assert_eq!(typed, Err(PlatformError::TimedOut));
}

#[test]
fn test_set_value_mac_electron_clear_then_type_through_core_seam() {
    // Arrange
    let (seams, log) = electron_seams(None, None, Some("hello"));

    // Act
    let result = run_electron_set_value(seams, 1);

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
    assert_eq!(
        result.used_backend.as_deref(),
        Some("background_menu_paste")
    );
    assert_eq!(result.foreground_changed, Some(false));
    assert_eq!(
        event_snapshot(&log),
        vec![
            "cached".to_owned(),
            "pending".to_owned(),
            "record".to_owned(),
            "classify".to_owned(),
            "resolve".to_owned(),
            "role".to_owned(),
            "env".to_owned(),
            "clear".to_owned(),
            "type:hello".to_owned(),
            "read".to_owned(),
        ]
    );
}

#[test]
fn test_set_value_mac_electron_clear_failure_propagates_without_readback() {
    // Arrange
    let (seams, log) = electron_seams(Some(PlatformError::Denied), None, Some("hello"));

    // Act
    let result = run_electron_set_value(seams, 0);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("permission denied"));
    assert_eq!(result.verified, None);
    assert_eq!(
        event_snapshot(&log),
        vec![
            "cached".to_owned(),
            "pending".to_owned(),
            "record".to_owned(),
            "classify".to_owned(),
            "resolve".to_owned(),
            "role".to_owned(),
            "env".to_owned(),
            "clear".to_owned(),
        ]
    );
}

#[test]
fn test_set_value_mac_electron_legacy_env_zero_runs_focus_then_ax_set() {
    // Arrange
    let (seams, log) = electron_seams(None, Some("0"), Some("hello"));

    // Act
    let result = run_electron_set_value(seams, 1);

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
    assert_eq!(result.used_backend.as_deref(), Some("ax_value"));
    assert_eq!(result.foreground_changed, Some(false));
    assert_eq!(
        event_snapshot(&log),
        vec![
            "cached".to_owned(),
            "pending".to_owned(),
            "record".to_owned(),
            "classify".to_owned(),
            "resolve".to_owned(),
            "role".to_owned(),
            "env".to_owned(),
            "focus".to_owned(),
            "ax_set".to_owned(),
            "read".to_owned(),
        ]
    );
}

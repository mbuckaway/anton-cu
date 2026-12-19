// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `set_value` paths, Electron order and readback loop
//! (RE4 RT41).

use std::time::Duration;

use mockall::Sequence;
use mockall::predicate::eq;

use crate::clock::MockClock;
use crate::input::Cancellation;
use crate::input::set_value::electron::{
    self, ElectronStep, LEGACY_ORDER, STAGED_ORDER, should_route_through_electron_text_path,
};
use crate::input::set_value::{
    AXWRITE_FIRST_ENV, AXWRITE_FIRST_PROVENANCE_ENV, CEF_REDISPATCH_ROLES, ERROR_CANCELLED,
    ERROR_CEF_ENCODE, ERROR_DEADLINE_EXCEEDED, ERROR_ELECTRON_NO_SETTER, ERROR_ELECTRON_OCCLUDED,
    ERROR_NATIVE_SHEET_UNVERIFIED, ERROR_RENDERER_ENCODE, ERROR_RESOLVE_FAILED, ElementHandle,
    FocusClickRequest, MAX_READBACK_POLLS, MISMATCH_PREFIX, NATIVE_SHEET_BACKEND,
    PENDING_EDITOR_WRITE_OPERATION, READBACK_DEADLINE, READBACK_POLL_INTERVAL, RECORD_ACTION_KIND,
    SetValueControl, SetValueRequest, USED_BACKEND_AX_VALUE, USED_BACKEND_BACKGROUND_MENU_PASTE,
    VISIBLE_FRACTION_THRESHOLD, decode_type_text_args, encode_type_text_args, input_pid_for,
    is_cef_text_role, mismatch_message, set_value, type_text_args, values_match,
};
use crate::platform::{AppClassification, PlatformError};
use crate::tools::set_value::Args;
use crate::tools::type_text::Args as TypeTextArgs;

const TARGET_PID: i32 = 4242;
const INDEX: i64 = 5;
const WINDOW_ID: u32 = 9;
const ELEMENT: ElementHandle = ElementHandle(77);

mod host_spy {
    use std::time::Duration;

    use crate::input::set_value::{ElementHandle, FocusClickRequest, SetValueHost};
    use crate::platform::{AppClassification, PlatformError};
    use crate::result::OkResult;
    use crate::tools::type_text::Args as TypeTextArgs;

    mockall::mock! {
        pub Host {}
        impl SetValueHost for Host {
            fn cached_element(&self, pid: i32, index: i64) -> Option<ElementHandle>;
            fn resolve_element(&self, pid: i32, index: i64) -> Option<ElementHandle>;
            fn is_independent_native_sheet_text_field(&self, element: ElementHandle) -> Option<bool>;
            fn element_role(&self, pid: i32, element: ElementHandle) -> Option<String>;
            fn classify_app(&self, pid: i32) -> AppClassification;
            fn pending_editor_write_guard(
                &self,
                pid: i32,
                window_id: Option<u32>,
                operation: u8,
            ) -> Option<OkResult>;
            fn record_action(&self, pid: i32, index: i64, kind: u8);
            fn ax_set_value(
                &self,
                pid: i32,
                element: ElementHandle,
                value: &str,
            ) -> Result<(), PlatformError>;
            fn ax_string_value(&self, pid: i32, element: ElementHandle) -> Option<String>;
            fn focus_click_for_set_value(&self, request: &FocusClickRequest);
            fn resolve_window_visible_fraction(&self, pid: i32) -> Option<f64>;
            fn renderer_editing_family(&self, pid: i32) -> bool;
            fn encode_type_text_args(&self, args: &TypeTextArgs) -> Option<String>;
            fn dispatch_type_text(&self, pid: i32, payload: &str) -> OkResult;
            fn electron_clear(
                &self,
                pid: i32,
                element: ElementHandle,
            ) -> Result<(), PlatformError>;
            fn electron_type(
                &self,
                pid: i32,
                element: ElementHandle,
                value: &str,
            ) -> Result<(), PlatformError>;
            fn sleep(&self, duration: Duration);
            fn axwrite_first_env(&self, key: &str) -> Option<String>;
        }
    }
}

use crate::result::OkResult;
use host_spy::MockHost;

fn request(value: &str) -> SetValueRequest {
    SetValueRequest {
        pid: TARGET_PID,
        index: INDEX,
        value: value.to_owned(),
        window_id: Some(WINDOW_ID),
    }
}

fn control<'a>(
    cancel: &'a Cancellation,
    clock: &'a dyn crate::clock::Clock,
) -> SetValueControl<'a> {
    SetValueControl {
        cancel,
        clock,
        deadline: None,
    }
}

fn clock_once() -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(1).returning(|| Duration::ZERO);
    clock
}

fn no_clock() -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    clock
}

fn clock_sequence(values: Vec<Duration>) -> impl FnMut() -> Duration {
    let mut values = values.into_iter();
    move || values.next().unwrap_or(Duration::MAX)
}

fn marked_result(marker: &str) -> OkResult {
    let mut result = crate::input::verify::unverifiable();
    result.message = Some(marker.to_owned());
    result
}

fn focus_request(is_electron_input: bool) -> FocusClickRequest {
    FocusClickRequest {
        pid: TARGET_PID,
        input_pid: 9,
        window_id: Some(WINDOW_ID),
        element: ELEMENT,
        role: Some("AXTextField".to_owned()),
        is_electron_input,
    }
}

fn default_app() -> AppClassification {
    AppClassification::default()
}

fn electron_app() -> AppClassification {
    AppClassification {
        is_electron: true,
        has_cef: false,
        has_chromium_input_surface: true,
    }
}

fn cef_app() -> AppClassification {
    AppClassification {
        is_electron: false,
        has_cef: true,
        has_chromium_input_surface: true,
    }
}

fn expect_non_native_cached(host: &mut MockHost) {
    host.expect_cached_element()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(None);
    host.expect_is_independent_native_sheet_text_field()
        .times(0);
}

fn expect_preamble(host: &mut MockHost) {
    expect_non_native_cached(host);
    host.expect_pending_editor_write_guard()
        .with(
            eq(TARGET_PID),
            eq(Some(WINDOW_ID)),
            eq(PENDING_EDITOR_WRITE_OPERATION),
        )
        .times(1)
        .return_const(None);
    host.expect_record_action()
        .with(eq(TARGET_PID), eq(INDEX), eq(RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
}

fn expect_resolved_field(host: &mut MockHost, app: AppClassification, role: Option<&str>) {
    expect_preamble(host);
    host.expect_classify_app()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(app);
    host.expect_resolve_element()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_element_role()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .return_const(role.map(str::to_owned));
}

#[test]
fn test_set_value_request_from_args_maps_fields() {
    // Arrange
    let args = Args {
        app: Some("Example".to_owned()),
        autosubmit: Some(true),
        index: INDEX,
        pid: Some(TARGET_PID),
        screenshot_id: Some("shot".to_owned()),
        snapshot_id: Some("snap".to_owned()),
        value: "hello".to_owned(),
        window_id: Some(WINDOW_ID),
    };

    // Act
    let mapped = SetValueRequest::from_args(TARGET_PID, &args);

    // Assert
    assert_eq!(mapped, request("hello"));
}

#[test]
fn test_set_value_input_pid_for_falls_back_to_pid_below_one() {
    // Arrange / Act
    let none = input_pid_for(TARGET_PID, None);
    let zero = input_pid_for(TARGET_PID, Some(0));
    let one = input_pid_for(TARGET_PID, Some(1));
    let overflow = input_pid_for(TARGET_PID, Some(u32::MAX));

    // Assert
    assert_eq!(none, TARGET_PID);
    assert_eq!(zero, TARGET_PID);
    assert_eq!(one, 1);
    assert_eq!(overflow, TARGET_PID);
}

#[test]
fn test_set_value_input_pid_for_accepts_positive_window() {
    // Arrange / Act
    let pid = input_pid_for(TARGET_PID, Some(WINDOW_ID));

    // Assert
    assert_eq!(pid, 9);
}

#[test]
fn test_set_value_values_match_accepts_exact_and_normalized() {
    // Arrange / Act
    let exact = values_match("hello", "hello");
    let crlf = values_match("a\r\nb", "a\nb");
    let nbsp = values_match("a\u{00A0}b", "a b");
    let mismatch = values_match("other", "hello");

    // Assert
    assert!(exact);
    assert!(crlf);
    assert!(nbsp);
    assert!(!mismatch);
}

#[test]
fn test_set_value_mismatch_message_quotes_normalized_observed() {
    // Arrange / Act
    let message = mismatch_message(Some("other\u{00A0}value"));

    // Assert
    assert_eq!(MISMATCH_PREFIX.len(), 51);
    assert_eq!(
        message,
        "AXValue write did not verify exact value; observed \"other value\""
    );
}

#[test]
fn test_set_value_mismatch_message_uses_nil_for_missing_observed() {
    // Arrange / Act
    let message = mismatch_message(None);

    // Assert
    assert_eq!(
        message,
        "AXValue write did not verify exact value; observed \"nil\""
    );
}

#[test]
fn test_set_value_is_cef_text_role_accepts_two_roles() {
    // Arrange / Act
    let text_area = is_cef_text_role("AXTextArea");
    let text_field = is_cef_text_role("AXTextField");
    let button = is_cef_text_role("AXButton");

    // Assert
    assert_eq!(CEF_REDISPATCH_ROLES, ["AXTextArea", "AXTextField"]);
    assert!(text_area);
    assert!(text_field);
    assert!(!button);
}

#[test]
fn test_set_value_type_text_args_maps_request_for_text_role() {
    // Arrange
    let expected = TypeTextArgs {
        activate: None,
        app: None,
        clear: None,
        index: Some(INDEX),
        pid: Some(TARGET_PID),
        screenshot_id: None,
        snapshot_id: None,
        submit: Some(false),
        text: "hello".to_owned(),
        window_id: Some(WINDOW_ID),
        x: None,
        y: None,
    };

    // Act
    let mapped = type_text_args(&request("hello"), Some("AXTextField"));

    // Assert
    assert_eq!(mapped, expected);
}

#[test]
fn test_set_value_type_text_args_sets_submit_for_search_field() {
    // Arrange / Act
    let mapped = type_text_args(&request("hello"), Some("AXSearchField"));

    // Assert
    assert_eq!(mapped.submit, Some(true));
}

#[test]
fn test_set_value_encode_type_text_args_round_trips() {
    // Arrange
    let args = type_text_args(&request("hello"), Some("AXTextField"));

    // Act
    let encoded = encode_type_text_args(&args);
    let decoded = encoded.as_deref().and_then(decode_type_text_args);

    // Assert
    assert_eq!(decoded, Some(args));
}

#[test]
fn test_set_value_decode_type_text_args_rejects_invalid_payload() {
    // Arrange / Act
    let decoded = decode_type_text_args("not json");

    // Assert
    assert_eq!(decoded, None);
}

#[test]
fn test_set_value_constants_match_recovered_values() {
    // Assert
    assert_eq!(READBACK_DEADLINE, Duration::from_secs(2));
    assert_eq!(READBACK_POLL_INTERVAL, Duration::from_millis(100));
    assert_eq!(MAX_READBACK_POLLS, 20);
    assert_eq!(VISIBLE_FRACTION_THRESHOLD, 0.002);
    assert_eq!(PENDING_EDITOR_WRITE_OPERATION, 11);
    assert_eq!(RECORD_ACTION_KIND, 8);
    assert_eq!(NATIVE_SHEET_BACKEND, "native_sheet_ax_value");
    assert_eq!(USED_BACKEND_AX_VALUE, "ax_value");
    assert_eq!(USED_BACKEND_BACKGROUND_MENU_PASTE, "background_menu_paste");
    assert_eq!(
        electron::USED_BACKEND_BACKGROUND_MENU_PASTE,
        USED_BACKEND_BACKGROUND_MENU_PASTE
    );
    assert_eq!(AXWRITE_FIRST_ENV, "ANTON_CU_SET_VALUE_AXWRITE_FIRST");
    assert_eq!(
        AXWRITE_FIRST_PROVENANCE_ENV,
        "KIMI_CU_SET_VALUE_AXWRITE_FIRST"
    );
    assert_eq!(ERROR_NATIVE_SHEET_UNVERIFIED.len(), 75);
    assert_eq!(ERROR_CEF_ENCODE.len(), 41);
    assert_eq!(ERROR_RENDERER_ENCODE.len(), 44);
    assert_eq!(ERROR_ELECTRON_NO_SETTER.len(), 114);
    assert_eq!(ERROR_ELECTRON_OCCLUDED.len(), 110);
    assert_eq!(ERROR_RESOLVE_FAILED.len(), 104);
}

#[test]
fn test_set_value_electron_order_returns_staged_and_legacy_steps() {
    // Arrange / Act
    let staged = electron::order(false);
    let legacy = electron::order(true);

    // Assert
    assert_eq!(STAGED_ORDER, [ElectronStep::Clear, ElectronStep::Type]);
    assert_eq!(
        LEGACY_ORDER,
        [ElectronStep::FocusClick, ElectronStep::AxValueWrite]
    );
    assert_eq!(staged, &STAGED_ORDER);
    assert_eq!(legacy, &LEGACY_ORDER);
}

#[test]
fn test_set_value_electron_legacy_axwrite_first_only_on_zero() {
    // Arrange / Act
    let unset = electron::legacy_axwrite_first(None);
    let zero = electron::legacy_axwrite_first(Some("0"));
    let one = electron::legacy_axwrite_first(Some("1"));
    let empty = electron::legacy_axwrite_first(Some(""));

    // Assert
    assert!(!unset);
    assert!(zero);
    assert!(!one);
    assert!(!empty);
}

#[test]
fn test_set_value_should_route_electron_text_path_by_app_and_role() {
    // Arrange / Act
    let text_area =
        should_route_through_electron_text_path(true, false, Some("AXTextArea"), true, 1);
    let text_field =
        should_route_through_electron_text_path(true, false, Some("AXTextField"), true, 1);
    let missing_role = should_route_through_electron_text_path(true, false, None, true, 1);
    let native = should_route_through_electron_text_path(false, false, Some("AXTextArea"), true, 1);
    let button = should_route_through_electron_text_path(true, false, Some("AXButton"), true, 1);

    // Assert
    assert!(text_area);
    assert!(text_field);
    assert!(missing_role);
    assert!(!native);
    assert!(!button);
}

#[test]
fn test_set_value_cancelled_before_work_returns_cancelled() {
    // Arrange
    let cancel = Cancellation::new();
    cancel.cancel();
    let clock = no_clock();
    let host = MockHost::new();

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
    assert_eq!(result.message, None);
}

#[test]
fn test_set_value_deadline_before_work_returns_deadline_exceeded() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_secs(10));
    let host = MockHost::new();
    let control = SetValueControl {
        cancel: &cancel,
        clock: &clock,
        deadline: Some(Duration::from_secs(10)),
    };

    // Act
    let result = set_value(&request("hello"), &host, &control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_DEADLINE_EXCEEDED));
}

#[test]
fn test_set_value_native_sheet_success_returns_backend() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockHost::new();
    host.expect_cached_element()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_is_independent_native_sheet_text_field()
        .with(eq(ELEMENT))
        .times(1)
        .return_const(Some(true));
    host.expect_pending_editor_write_guard().times(0);
    host.expect_ax_set_value()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("hello"))
        .times(1)
        .returning(|_, _, _| Ok(()));
    host.expect_ax_string_value()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .return_const(Some("hello".to_owned()));

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
    assert_eq!(result.used_backend.as_deref(), Some(NATIVE_SHEET_BACKEND));
    assert_eq!(result.window_id, Some(i64::from(WINDOW_ID)));
}

#[test]
fn test_set_value_native_sheet_mismatch_returns_unverified_message() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockHost::new();
    host.expect_cached_element()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_is_independent_native_sheet_text_field()
        .with(eq(ELEMENT))
        .times(1)
        .return_const(Some(true));
    host.expect_ax_set_value()
        .times(1)
        .returning(|_, _, _| Ok(()));
    host.expect_ax_string_value()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .return_const(Some("other".to_owned()));

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_NATIVE_SHEET_UNVERIFIED));
    assert_eq!(result.effect.as_deref(), Some("unverifiable"));
}

#[test]
fn test_set_value_native_sheet_missing_observed_returns_unverified_message() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockHost::new();
    host.expect_cached_element()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_is_independent_native_sheet_text_field()
        .with(eq(ELEMENT))
        .times(1)
        .return_const(Some(true));
    host.expect_ax_set_value()
        .times(1)
        .returning(|_, _, _| Ok(()));
    host.expect_ax_string_value()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .return_const(None);

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_NATIVE_SHEET_UNVERIFIED));
    assert_eq!(result.effect.as_deref(), Some("unverifiable"));
}

#[test]
fn test_set_value_native_sheet_write_error_returns_platform_failure() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockHost::new();
    host.expect_cached_element()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_is_independent_native_sheet_text_field()
        .with(eq(ELEMENT))
        .times(1)
        .return_const(Some(true));
    host.expect_ax_set_value()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("hello"))
        .times(1)
        .returning(|_, _, _| Err(PlatformError::Unavailable));

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("platform service unavailable")
    );
}

#[test]
fn test_set_value_native_sheet_unmeasured_refuses_typed() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockHost::new();
    host.expect_cached_element()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_is_independent_native_sheet_text_field()
        .with(eq(ELEMENT))
        .times(1)
        .return_const(None);
    host.expect_pending_editor_write_guard().times(0);

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("platform service unavailable")
    );
}

#[test]
fn test_set_value_pending_editor_write_guard_returns_verbatim() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let marker = marked_result("pending");
    let mut host = MockHost::new();
    host.expect_cached_element()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(None);
    host.expect_is_independent_native_sheet_text_field()
        .times(0);
    host.expect_pending_editor_write_guard()
        .with(eq(TARGET_PID), eq(Some(WINDOW_ID)), eq(11))
        .times(1)
        .return_const(Some(marker.clone()));
    host.expect_record_action().times(0);

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, marker);
}

#[test]
fn test_set_value_non_electron_focus_click_then_ax_value_verifies() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = clock_once();
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, default_app(), Some("AXTextField"));
    host.expect_renderer_editing_family()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(false);
    host.expect_focus_click_for_set_value()
        .with(eq(focus_request(false)))
        .times(1)
        .return_const(());
    host.expect_ax_set_value()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("hello"))
        .times(1)
        .returning(|_, _, _| Ok(()));
    host.expect_ax_string_value()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .return_const(Some("hello".to_owned()));

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
    assert_eq!(result.used_backend.as_deref(), Some(USED_BACKEND_AX_VALUE));
    assert_eq!(result.window_id, Some(i64::from(WINDOW_ID)));
}

#[test]
fn test_set_value_renderer_non_text_area_uses_ax_value() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = clock_once();
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, default_app(), Some("AXTextField"));
    host.expect_renderer_editing_family()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(true);
    host.expect_focus_click_for_set_value()
        .with(eq(focus_request(false)))
        .times(1)
        .return_const(());
    host.expect_ax_set_value()
        .times(1)
        .returning(|_, _, _| Ok(()));
    host.expect_ax_string_value()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .return_const(Some("hello".to_owned()));

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(result.ok);
    assert_eq!(result.used_backend.as_deref(), Some(USED_BACKEND_AX_VALUE));
}

#[test]
fn test_set_value_non_electron_mismatch_reports_exact_text() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(MAX_READBACK_POLLS + 1)
        .returning(clock_sequence(
            (0..=MAX_READBACK_POLLS)
                .map(|step| Duration::from_millis(step as u64 * 100))
                .collect(),
        ));
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, default_app(), Some("AXTextField"));
    host.expect_renderer_editing_family()
        .times(1)
        .return_const(false);
    host.expect_focus_click_for_set_value()
        .times(1)
        .return_const(());
    host.expect_ax_set_value()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("hello"))
        .times(1)
        .returning(|_, _, _| Ok(()));
    host.expect_ax_string_value()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(MAX_READBACK_POLLS)
        .return_const(Some("other\u{00A0}value".to_owned()));
    host.expect_sleep()
        .with(eq(READBACK_POLL_INTERVAL))
        .times(MAX_READBACK_POLLS - 1)
        .returning(|_| ());

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("AXValue write did not verify exact value; observed \"other value\"")
    );
    assert_eq!(result.effect.as_deref(), Some("unverifiable"));
    assert_eq!(result.used_backend, None);
}

#[test]
fn test_set_value_readback_polls_until_value_matches() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(3).returning(clock_sequence(vec![
        Duration::ZERO,
        Duration::from_millis(100),
        Duration::from_millis(200),
    ]));
    let mut reads = [
        Some("".to_owned()),
        Some("hel".to_owned()),
        Some("hello".to_owned()),
    ]
    .into_iter();
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, default_app(), Some("AXTextField"));
    host.expect_renderer_editing_family()
        .times(1)
        .return_const(false);
    host.expect_focus_click_for_set_value()
        .times(1)
        .return_const(());
    host.expect_ax_set_value()
        .times(1)
        .returning(|_, _, _| Ok(()));
    host.expect_ax_string_value()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(3)
        .returning(move |_, _| reads.next().unwrap_or_default());
    host.expect_sleep()
        .with(eq(READBACK_POLL_INTERVAL))
        .times(2)
        .returning(|_| ());

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
    assert_eq!(result.used_backend.as_deref(), Some(USED_BACKEND_AX_VALUE));
}

#[test]
fn test_set_value_readback_missing_value_reports_nil() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(2)
        .returning(clock_sequence(vec![Duration::ZERO, READBACK_DEADLINE]));
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, default_app(), Some("AXTextField"));
    host.expect_renderer_editing_family()
        .times(1)
        .return_const(false);
    host.expect_focus_click_for_set_value()
        .times(1)
        .return_const(());
    host.expect_ax_set_value()
        .times(1)
        .returning(|_, _, _| Ok(()));
    host.expect_ax_string_value()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .return_const(None);
    host.expect_sleep().times(0);

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(
        result.error.as_deref(),
        Some("AXValue write did not verify exact value; observed \"nil\"")
    );
}

#[test]
fn test_set_value_readback_cancellation_during_write_returns_cancelled() {
    // Arrange
    let cancel = Cancellation::new();
    let flag = cancel.clone();
    let clock = clock_once();
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, default_app(), Some("AXTextField"));
    host.expect_renderer_editing_family()
        .times(1)
        .return_const(false);
    host.expect_focus_click_for_set_value()
        .times(1)
        .return_const(());
    host.expect_ax_set_value()
        .times(1)
        .returning(move |_, _, _| {
            flag.cancel();
            Ok(())
        });
    host.expect_ax_string_value().times(0);

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_set_value_non_electron_ax_write_error_returns_platform_failure() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, default_app(), Some("AXTextField"));
    host.expect_renderer_editing_family()
        .times(1)
        .return_const(false);
    host.expect_focus_click_for_set_value()
        .times(1)
        .return_const(());
    host.expect_ax_set_value()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("hello"))
        .times(1)
        .returning(|_, _, _| Err(PlatformError::TimedOut));

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("platform call timed out"));
}

#[test]
fn test_set_value_non_electron_missing_element_returns_resolve_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockHost::new();
    expect_preamble(&mut host);
    host.expect_classify_app()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(default_app());
    host.expect_resolve_element()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(None);

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_RESOLVE_FAILED));
}

#[test]
fn test_set_value_cef_redispatches_roles_as_type_text() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let expected_args = TypeTextArgs {
        activate: None,
        app: None,
        clear: None,
        index: Some(INDEX),
        pid: Some(TARGET_PID),
        screenshot_id: None,
        snapshot_id: None,
        submit: Some(false),
        text: "hello".to_owned(),
        window_id: Some(WINDOW_ID),
        x: None,
        y: None,
    };
    let marker = marked_result("type_text");
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, cef_app(), Some("AXTextArea"));
    host.expect_encode_type_text_args()
        .with(eq(expected_args))
        .times(1)
        .return_const(Some("payload".to_owned()));
    host.expect_dispatch_type_text()
        .with(eq(TARGET_PID), eq("payload"))
        .times(1)
        .return_const(marker.clone());
    host.expect_ax_set_value().times(0);

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, marker);
}

#[test]
fn test_set_value_cef_encode_failure_returns_exact_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, cef_app(), Some("AXTextField"));
    host.expect_encode_type_text_args()
        .times(1)
        .return_const(None);
    host.expect_dispatch_type_text().times(0);

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CEF_ENCODE));
}

#[test]
fn test_set_value_renderer_text_area_redispatches_with_renderer_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let marker = marked_result("renderer_type_text");
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, default_app(), Some("AXTextArea"));
    host.expect_renderer_editing_family()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(true);
    host.expect_encode_type_text_args()
        .times(1)
        .return_const(Some("renderer-payload".to_owned()));
    host.expect_dispatch_type_text()
        .with(eq(TARGET_PID), eq("renderer-payload"))
        .times(1)
        .return_const(marker.clone());

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result, marker);
}

#[test]
fn test_set_value_renderer_encode_failure_returns_exact_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, default_app(), Some("AXTextArea"));
    host.expect_renderer_editing_family()
        .times(1)
        .return_const(true);
    host.expect_encode_type_text_args()
        .times(1)
        .return_const(None);

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_RENDERER_ENCODE));
}

#[test]
fn test_set_value_electron_staged_order_clears_then_types() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = clock_once();
    let mut sequence = Sequence::new();
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, electron_app(), Some("AXTextArea"));
    host.expect_axwrite_first_env()
        .with(eq(AXWRITE_FIRST_ENV))
        .times(1)
        .return_const(None);
    host.expect_electron_clear()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| Ok(()));
    host.expect_electron_type()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("hello"))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _, _| Ok(()));
    host.expect_ax_string_value()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some("hello".to_owned()));

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_BACKGROUND_MENU_PASTE)
    );
    assert_eq!(result.foreground_changed, Some(false));
    assert_eq!(result.window_id, Some(i64::from(WINDOW_ID)));
}

#[test]
fn test_set_value_electron_legacy_env_zero_runs_focus_click_then_ax_value() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = clock_once();
    let mut sequence = Sequence::new();
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, electron_app(), Some("AXTextArea"));
    host.expect_axwrite_first_env()
        .with(eq(AXWRITE_FIRST_ENV))
        .times(1)
        .return_const(Some("0".to_owned()));
    let mut expected_focus = focus_request(true);
    expected_focus.role = Some("AXTextArea".to_owned());
    host.expect_focus_click_for_set_value()
        .with(eq(expected_focus))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_ax_set_value()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("hello"))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _, _| Ok(()));
    host.expect_ax_string_value()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some("hello".to_owned()));

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(result.ok);
    assert_eq!(result.used_backend.as_deref(), Some(USED_BACKEND_AX_VALUE));
    assert_eq!(result.foreground_changed, Some(false));
}

#[test]
fn test_set_value_electron_staged_mismatch_keeps_unverifiable_fields() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(2)
        .returning(clock_sequence(vec![Duration::ZERO, READBACK_DEADLINE]));
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, electron_app(), Some("AXTextArea"));
    host.expect_axwrite_first_env()
        .with(eq(AXWRITE_FIRST_ENV))
        .times(1)
        .return_const(None);
    host.expect_electron_clear()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .returning(|_, _| Ok(()));
    host.expect_electron_type()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("hello"))
        .times(1)
        .returning(|_, _, _| Ok(()));
    host.expect_ax_string_value()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .return_const(Some("other".to_owned()));
    host.expect_sleep().times(0);

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("AXValue write did not verify exact value; observed \"other\"")
    );
    assert_eq!(result.effect.as_deref(), Some("unverifiable"));
    assert_eq!(result.used_backend, None);
    assert_eq!(result.foreground_changed, None);
}

#[test]
fn test_set_value_electron_stage_error_returns_platform_failure() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, electron_app(), Some("AXTextArea"));
    host.expect_axwrite_first_env()
        .with(eq(AXWRITE_FIRST_ENV))
        .times(1)
        .return_const(None);
    host.expect_electron_clear()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .returning(|_, _| Err(PlatformError::Unavailable));
    host.expect_electron_type().times(0);

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("platform service unavailable")
    );
}

#[test]
fn test_set_value_electron_legacy_ax_write_error_returns_platform_failure() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, electron_app(), Some("AXTextArea"));
    host.expect_axwrite_first_env()
        .with(eq(AXWRITE_FIRST_ENV))
        .times(1)
        .return_const(Some("0".to_owned()));
    host.expect_focus_click_for_set_value()
        .times(1)
        .return_const(());
    host.expect_ax_set_value()
        .times(1)
        .returning(|_, _, _| Err(PlatformError::Denied));

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("permission denied"));
}

#[test]
fn test_set_value_electron_loop_cancels_between_stages() {
    // Arrange
    let cancel = Cancellation::new();
    let flag = cancel.clone();
    let clock = no_clock();
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, electron_app(), Some("AXTextArea"));
    host.expect_axwrite_first_env()
        .with(eq(AXWRITE_FIRST_ENV))
        .times(1)
        .return_const(None);
    host.expect_electron_clear()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .returning(move |_, _| {
            flag.cancel();
            Ok(())
        });
    host.expect_electron_type().times(0);

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_set_value_electron_missing_element_occluded_returns_occluded_message() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockHost::new();
    expect_preamble(&mut host);
    host.expect_classify_app()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(electron_app());
    host.expect_resolve_element()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(None);
    host.expect_resolve_window_visible_fraction()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(VISIBLE_FRACTION_THRESHOLD / 2.0));

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_ELECTRON_OCCLUDED));
    assert_eq!(result.verification_required.as_deref(), Some("screenshot"));
}

#[test]
fn test_set_value_electron_missing_element_at_threshold_returns_no_setter_message() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockHost::new();
    expect_preamble(&mut host);
    host.expect_classify_app()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(electron_app());
    host.expect_resolve_element()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(None);
    host.expect_resolve_window_visible_fraction()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(VISIBLE_FRACTION_THRESHOLD));

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result.error.as_deref(), Some(ERROR_ELECTRON_NO_SETTER));
}

#[test]
fn test_set_value_electron_missing_element_no_window_returns_no_setter_message() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockHost::new();
    expect_preamble(&mut host);
    host.expect_classify_app()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(electron_app());
    host.expect_resolve_element()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(None);
    host.expect_resolve_window_visible_fraction()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(None);

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert_eq!(result.error.as_deref(), Some(ERROR_ELECTRON_NO_SETTER));
}

#[test]
fn test_set_value_uses_kimi_provenance_key_never_as_the_environment_read() {
    // Arrange
    let cancel = Cancellation::new();
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, electron_app(), Some("AXTextArea"));
    host.expect_axwrite_first_env()
        .with(eq(AXWRITE_FIRST_ENV))
        .times(1)
        .return_const(Some("0".to_owned()));
    host.expect_focus_click_for_set_value()
        .times(1)
        .return_const(());
    host.expect_ax_set_value()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("hello"))
        .times(1)
        .returning(|_, _, _| Ok(()));
    let mut clock_read = MockClock::new();
    clock_read
        .expect_now()
        .times(1)
        .returning(|| Duration::ZERO);
    host.expect_ax_string_value()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .return_const(Some("hello".to_owned()));

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock_read));

    // Assert
    assert!(result.ok);
    assert_ne!(AXWRITE_FIRST_ENV, AXWRITE_FIRST_PROVENANCE_ENV);
    assert_ne!(AXWRITE_FIRST_ENV, "KIMI_CU_SET_VALUE_AXWRITE_FIRST");
}

#[test]
fn test_set_value_cached_non_native_element_uses_ax_value() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = clock_once();
    let mut host = MockHost::new();
    host.expect_cached_element()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(Some(ELEMENT));
    host.expect_is_independent_native_sheet_text_field()
        .with(eq(ELEMENT))
        .times(1)
        .return_const(Some(false));
    host.expect_pending_editor_write_guard()
        .with(
            eq(TARGET_PID),
            eq(Some(WINDOW_ID)),
            eq(PENDING_EDITOR_WRITE_OPERATION),
        )
        .times(1)
        .return_const(None);
    host.expect_record_action()
        .with(eq(TARGET_PID), eq(INDEX), eq(RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    host.expect_classify_app()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(default_app());
    host.expect_resolve_element().times(0);
    host.expect_element_role()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .return_const(Some("AXTextField".to_owned()));
    host.expect_renderer_editing_family()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(false);
    host.expect_focus_click_for_set_value()
        .with(eq(focus_request(false)))
        .times(1)
        .return_const(());
    host.expect_ax_set_value()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("hello"))
        .times(1)
        .returning(|_, _, _| Ok(()));
    host.expect_ax_string_value()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .return_const(Some("hello".to_owned()));

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
    assert_eq!(result.used_backend.as_deref(), Some(USED_BACKEND_AX_VALUE));
}

#[test]
fn test_set_value_cancel_during_record_action_returns_cancelled() {
    // Arrange
    let cancel = Cancellation::new();
    let flag = cancel.clone();
    let clock = no_clock();
    let mut host = MockHost::new();
    expect_non_native_cached(&mut host);
    host.expect_pending_editor_write_guard()
        .with(
            eq(TARGET_PID),
            eq(Some(WINDOW_ID)),
            eq(PENDING_EDITOR_WRITE_OPERATION),
        )
        .times(1)
        .return_const(None);
    host.expect_record_action()
        .with(eq(TARGET_PID), eq(INDEX), eq(RECORD_ACTION_KIND))
        .times(1)
        .returning(move |_, _, _| flag.cancel());

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_set_value_cancel_during_focus_click_returns_cancelled() {
    // Arrange
    let cancel = Cancellation::new();
    let flag = cancel.clone();
    let clock = no_clock();
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, default_app(), Some("AXTextField"));
    host.expect_renderer_editing_family()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(false);
    host.expect_focus_click_for_set_value()
        .with(eq(focus_request(false)))
        .times(1)
        .returning(move |_| flag.cancel());
    host.expect_ax_set_value().times(0);

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_set_value_cef_app_with_non_text_role_uses_ax_value() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = clock_once();
    let mut host = MockHost::new();
    expect_resolved_field(&mut host, cef_app(), Some("AXButton"));
    host.expect_renderer_editing_family()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(false);
    let mut expected_focus = focus_request(false);
    expected_focus.role = Some("AXButton".to_owned());
    host.expect_focus_click_for_set_value()
        .with(eq(expected_focus))
        .times(1)
        .return_const(());
    host.expect_ax_set_value()
        .with(eq(TARGET_PID), eq(ELEMENT), eq("hello"))
        .times(1)
        .returning(|_, _, _| Ok(()));
    host.expect_ax_string_value()
        .with(eq(TARGET_PID), eq(ELEMENT))
        .times(1)
        .return_const(Some("hello".to_owned()));

    // Act
    let result = set_value(&request("hello"), &host, &control(&cancel, &clock));

    // Assert
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
    assert_eq!(result.used_backend.as_deref(), Some(USED_BACKEND_AX_VALUE));
}

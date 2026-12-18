// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `select_text` semantics (RE4 RT42).

use std::time::Duration;

use mockall::predicate::eq;

use crate::clock::MockClock;
use crate::input::Cancellation;
use crate::input::select_text::{
    CachedNodeLookup, ERROR_CANCELLED, ERROR_DEADLINE_EXCEEDED, ERROR_NO_CACHED_SNAPSHOT,
    ERROR_SELECT_TEXT_ARGS, ElementHandle, MockSelectTextHost, RECORD_ACTION_KIND,
    SelectTextControl, SelectTextRequest, SelectTextSelection, select_text,
};
use crate::platform::PlatformError;
use crate::tools::select_text::{Args, Selection};

const TARGET_PID: i32 = 4242;
const INDEX: i64 = 5;
const WINDOW_ID: u32 = 9;
const ELEMENT: ElementHandle = ElementHandle(77);

fn request(text: Option<&str>, start: Option<i64>, length: Option<i64>) -> SelectTextRequest {
    SelectTextRequest {
        pid: TARGET_PID,
        index: INDEX,
        text: text.map(str::to_owned),
        start,
        length,
        prefix: Some("pre".to_owned()),
        suffix: Some("post".to_owned()),
        selection: Selection::Text,
        window_id: Some(WINDOW_ID),
        snapshot_id: Some("snap-1".to_owned()),
    }
}

fn control<'a>(
    cancel: &'a Cancellation,
    clock: &'a dyn crate::clock::Clock,
) -> SelectTextControl<'a> {
    SelectTextControl {
        cancel,
        clock,
        deadline: None,
    }
}

fn no_clock() -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    clock
}

fn present_host(element: Option<ElementHandle>) -> MockSelectTextHost {
    let mut host = MockSelectTextHost::new();
    host.expect_cached_node()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(CachedNodeLookup::Present);
    host.expect_cached_element()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(element);
    host
}

fn no_selection(host: &mut MockSelectTextHost) {
    host.expect_ax_select_text().times(0);
    host.expect_ax_set_selected_text_range().times(0);
}

#[test]
fn test_select_text_constants_match_recovered_values() {
    // Arrange / Act
    let args = ERROR_SELECT_TEXT_ARGS;

    // Assert
    assert_eq!(args, "select_text needs {text} or {start,length}");
    assert_eq!(args.len(), 42);
    assert_eq!(RECORD_ACTION_KIND, 10);
    assert_eq!(
        ERROR_NO_CACHED_SNAPSHOT,
        "no cached snapshot \u{2014} call get_app_state first"
    );
    assert_eq!(ERROR_CANCELLED, "cancelled");
    assert_eq!(ERROR_DEADLINE_EXCEEDED, "deadline_exceeded");
}

#[test]
fn test_select_text_request_from_args_maps_every_field() {
    // Arrange
    let args = Args {
        app: None,
        index: INDEX,
        length: Some(2),
        pid: None,
        prefix: Some("pre".to_owned()),
        screenshot_id: None,
        selection: Selection::CursorAfter,
        snapshot_id: Some("snap-9".to_owned()),
        start: Some(1),
        suffix: Some("post".to_owned()),
        text: Some("hello".to_owned()),
        window_id: Some(WINDOW_ID),
    };

    // Act
    let mapped = SelectTextRequest::from_args(TARGET_PID, &args);

    // Assert
    assert_eq!(
        mapped,
        SelectTextRequest {
            pid: TARGET_PID,
            index: INDEX,
            text: Some("hello".to_owned()),
            start: Some(1),
            length: Some(2),
            prefix: Some("pre".to_owned()),
            suffix: Some("post".to_owned()),
            selection: Selection::CursorAfter,
            window_id: Some(WINDOW_ID),
            snapshot_id: Some("snap-9".to_owned()),
        }
    );
}

#[test]
fn test_select_text_text_wins_over_range_and_discards_selected_string() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = present_host(Some(ELEMENT));
    host.expect_resolve_element().times(0);
    host.expect_record_action()
        .with(eq(TARGET_PID), eq(INDEX), eq(RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    host.expect_ax_select_text()
        .with(
            eq(TARGET_PID),
            eq(ELEMENT),
            eq(SelectTextSelection {
                text: "hello".to_owned(),
                prefix: Some("pre".to_owned()),
                suffix: Some("post".to_owned()),
                selection: Selection::Text,
            }),
        )
        .times(1)
        .return_const(Ok("selected hello".to_owned()));
    host.expect_ax_set_selected_text_range().times(0);

    // Act
    let result = select_text(
        &request(Some("hello"), Some(1), Some(2)),
        &host,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(result.ok);
    assert_eq!(result.selected_text, None);
    assert_eq!(result.error, None);
    assert_eq!(
        serde_json::to_string(&result).unwrap_or_default(),
        "{\"ok\":true}"
    );
}

#[test]
fn test_select_text_range_resolves_missing_element_and_sets_range() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = present_host(None);
    host.expect_resolve_element()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(Ok(ELEMENT));
    host.expect_record_action()
        .with(eq(TARGET_PID), eq(INDEX), eq(RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    host.expect_ax_select_text().times(0);
    host.expect_ax_set_selected_text_range()
        .with(eq(TARGET_PID), eq(ELEMENT), eq(2), eq(3))
        .times(1)
        .return_const(Ok(()));

    // Act
    let result = select_text(
        &request(None, Some(2), Some(3)),
        &host,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(result.ok);
    assert_eq!(result.selected_text, None);
    assert_eq!(
        serde_json::to_string(&result).unwrap_or_default(),
        "{\"ok\":true}"
    );
}

#[test]
fn test_select_text_missing_both_text_and_range_returns_exact_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = present_host(Some(ELEMENT));
    host.expect_record_action().times(1).return_const(());
    no_selection(&mut host);

    // Act
    let result = select_text(&request(None, None, None), &host, &control(&cancel, &clock));

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_SELECT_TEXT_ARGS));
    assert_eq!(result.selected_text, None);
}

#[test]
fn test_select_text_missing_length_returns_exact_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = present_host(Some(ELEMENT));
    host.expect_record_action().times(1).return_const(());
    no_selection(&mut host);

    // Act
    let result = select_text(
        &request(None, Some(1), None),
        &host,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_SELECT_TEXT_ARGS));
}

#[test]
fn test_select_text_missing_start_returns_exact_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = present_host(Some(ELEMENT));
    host.expect_record_action().times(1).return_const(());
    no_selection(&mut host);

    // Act
    let result = select_text(
        &request(None, None, Some(2)),
        &host,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_SELECT_TEXT_ARGS));
}

#[test]
fn test_select_text_missing_snapshot_returns_fallback_error() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockSelectTextHost::new();
    host.expect_cached_node()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(CachedNodeLookup::MissingSnapshot);
    host.expect_cached_element().times(0);
    host.expect_record_action().times(0);

    // Act
    let result = select_text(
        &request(Some("hello"), None, None),
        &host,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_NO_CACHED_SNAPSHOT));
}

#[test]
fn test_select_text_stale_index_returns_its_message() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = MockSelectTextHost::new();
    host.expect_cached_node()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(CachedNodeLookup::IndexError(
            "index 5 is not in the cached snapshot (3 nodes, age 1.0s)".to_owned(),
        ));
    host.expect_cached_element().times(0);

    // Act
    let result = select_text(
        &request(Some("hello"), None, None),
        &host,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("index 5 is not in the cached snapshot (3 nodes, age 1.0s)")
    );
}

#[test]
fn test_select_text_resolve_failure_returns_its_message() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = present_host(None);
    host.expect_resolve_element()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(Err("snapshot element unresolved".to_owned()));
    host.expect_record_action().times(0);

    // Act
    let result = select_text(
        &request(Some("hello"), None, None),
        &host,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("snapshot element unresolved"));
}

#[test]
fn test_select_text_text_error_returns_platform_failure() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = present_host(Some(ELEMENT));
    host.expect_record_action().times(1).return_const(());
    host.expect_ax_select_text()
        .times(1)
        .return_const(Err(PlatformError::Unavailable));
    host.expect_ax_set_selected_text_range().times(0);

    // Act
    let result = select_text(
        &request(Some("hello"), None, None),
        &host,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(
        result.error.as_deref(),
        Some("platform service unavailable")
    );
}

#[test]
fn test_select_text_range_error_returns_platform_failure() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let mut host = present_host(Some(ELEMENT));
    host.expect_record_action().times(1).return_const(());
    host.expect_ax_select_text().times(0);
    host.expect_ax_set_selected_text_range()
        .times(1)
        .return_const(Err(PlatformError::Denied));

    // Act
    let result = select_text(
        &request(None, Some(1), Some(2)),
        &host,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some("permission denied"));
}

#[test]
fn test_select_text_cancelled_before_work_returns_cancelled() {
    // Arrange
    let cancel = Cancellation::new();
    cancel.cancel();
    let clock = no_clock();
    let host = MockSelectTextHost::new();

    // Act
    let result = select_text(
        &request(Some("hello"), None, None),
        &host,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_select_text_deadline_before_work_returns_deadline_exceeded() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(1)
        .returning(|| Duration::from_millis(5));
    let deadline_control = SelectTextControl {
        cancel: &cancel,
        clock: &clock,
        deadline: Some(Duration::from_millis(5)),
    };
    let host = MockSelectTextHost::new();

    // Act
    let result = select_text(
        &request(Some("hello"), None, None),
        &host,
        &deadline_control,
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_DEADLINE_EXCEEDED));
}

#[test]
fn test_select_text_cancelled_before_selection_writes_nothing() {
    // Arrange
    let cancel = Cancellation::new();
    let clock = no_clock();
    let flag = cancel.clone();
    let mut host = MockSelectTextHost::new();
    host.expect_cached_node()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .return_const(CachedNodeLookup::Present);
    host.expect_cached_element()
        .with(eq(TARGET_PID), eq(INDEX))
        .times(1)
        .returning(move |_, _| {
            flag.cancel();
            Some(ELEMENT)
        });
    host.expect_record_action().times(1).return_const(());
    no_selection(&mut host);

    // Act
    let result = select_text(
        &request(Some("hello"), None, None),
        &host,
        &control(&cancel, &clock),
    );

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_CANCELLED));
}

#[test]
fn test_select_text_deadline_before_selection_writes_nothing() {
    // Arrange
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    let values = [Duration::ZERO, Duration::from_millis(10)];
    let mut iter = values.into_iter();
    clock
        .expect_now()
        .times(2)
        .returning(move || iter.next().unwrap_or(Duration::MAX));
    let deadline_control = SelectTextControl {
        cancel: &cancel,
        clock: &clock,
        deadline: Some(Duration::from_millis(5)),
    };
    let mut host = present_host(Some(ELEMENT));
    host.expect_record_action().times(1).return_const(());
    no_selection(&mut host);

    // Act
    let result = select_text(&request(None, Some(1), Some(2)), &host, &deadline_control);

    // Assert
    assert!(!result.ok);
    assert_eq!(result.error.as_deref(), Some(ERROR_DEADLINE_EXCEEDED));
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! `in01`: pid-scoped input delivery; `in18`: `debug_tap` availability.

use std::time::Duration;

use cu_core::input::Cancellation;
use cu_core::input::press_key::{
    KEY_SPACE, KeyDispatch, KeySpec, OpenPanelBaseline, PressKeyControl, PressKeyRequest,
    SelectAllOutcome, TextTarget, press_key, tokenize_keys,
};
use cu_core::input::type_text::{
    AxRedelivery, AxRedeliveryRequest, EFFECT_CONTENT_MISMATCH, EFFECT_FOREGROUND_TARGETED,
    FieldSnapshot, MESSAGE_AX_REDELIVERY_FAILED, MESSAGE_DELIVERED_VERIFIED,
    MESSAGE_POSTCONDITION_UNVERIFIED, REDELIVERY_DELAY, STATUS_DID_NOT_VERIFY,
    SUFFIX_SUBMIT_SKIPPED_REOBSERVE, SubmitOutcome, TextRange, TypeTextControl, TypeTextRequest,
    TypeTextTarget, USED_BACKEND_AX_INSERT, USED_BACKEND_SCREENSHOT, UsedBackend, VerifyStage,
    WriteInput, WriteOutcome, type_text, verify_observed,
};
use cu_core::input::verify::unverifiable;
use cu_core::platform::{EventBoundary, InputEvent, PlatformError, post_event_to_pid};
use cu_core::tools::{all_schemas, debug_tap, registry, schema_for};
use mockall::Sequence;
use mockall::predicate::eq;

/// The target pid for the pid-scoped post test.
const TARGET_PID: i32 = 4242;

mod post_spy {
    use super::{EventBoundary, InputEvent, PlatformError};

    mockall::mock! {
        pub Boundary {}
        impl EventBoundary for Boundary {
            fn post_to_pid(&self, pid: i32, event: &InputEvent) -> Result<(), PlatformError>;
            fn post_global(&self, event: &InputEvent) -> Result<(), PlatformError>;
        }
    }
}

use post_spy::MockBoundary;

#[test]
fn in01_post_to_pid_only() {
    // Arrange
    let event = InputEvent::Key { code: 0 };
    let mut boundary = MockBoundary::new();
    boundary
        .expect_post_to_pid()
        .with(eq(TARGET_PID), eq(event))
        .times(1)
        .returning(|_, _| Ok(()));
    boundary
        .expect_post_global()
        .with(eq(event))
        .times(0)
        .returning(|_| Err(PlatformError::Denied));

    // Act
    let result = post_event_to_pid(&boundary, TARGET_PID, &event);

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn in18_debug_tap_availability() {
    // Arrange
    let schema = schema_for("debug_tap");
    let catalog = all_schemas();
    let active = registry::active_methods();
    let with_feature = registry::methods(true);

    // Act / Assert
    let enabled = cfg!(feature = "debug-tap");
    assert_eq!(debug_tap::available(), enabled);
    if enabled {
        assert!(active.contains(&"debug_tap"));
        assert_eq!(active.len(), 21);
    } else {
        assert!(!active.contains(&"debug_tap"));
        assert_eq!(active.len(), 20);
    }
    assert!(with_feature.contains(&"debug_tap"));
    assert_eq!(with_feature.len(), 21);
    assert_eq!(schema, Some(debug_tap::schema()));
    assert_eq!(catalog.len(), 21);
    assert_eq!(registry::TAG_ORDER.len(), 21);
    assert_eq!(
        registry::resolve("debug_tap"),
        Ok(registry::ToolTag::DebugTap)
    );
}

mod type_text_spy {
    use std::time::Duration;

    use cu_core::input::type_text::{
        AxRedelivery, AxRedeliveryRequest, FieldSnapshot, SubmitOutcome, TypeTextHost,
        TypeTextTarget, WriteInput, WriteOutcome,
    };
    use cu_core::platform::PlatformError;

    mockall::mock! {
        pub Host {}
        impl TypeTextHost for Host {
            fn frontmost_pid(&self) -> Option<i32>;
            fn read_field(&self, pid: i32, target: &TypeTextTarget) -> FieldSnapshot;
            fn write_text(
                &self,
                pid: i32,
                input: &WriteInput,
            ) -> Result<WriteOutcome, PlatformError>;
            fn ax_redeliver(
                &self,
                pid: i32,
                input: &AxRedeliveryRequest,
            ) -> AxRedelivery;
            fn renderer_editing_family(&self, pid: i32) -> bool;
            fn submit(&self, pid: i32) -> SubmitOutcome;
            fn sleep(&self, duration: Duration);
        }
    }

    mockall::mock! {
        pub Clock {}
        impl cu_core::clock::Clock for Clock {
            fn now(&self) -> Duration;
        }
    }
}

use type_text_spy::{MockClock, MockHost};

const IN05_PID: i32 = 4242;
const IN05_INDEX: i64 = 5;
const IN05_WINDOW_ID: u32 = 9;

fn in05_target() -> TypeTextTarget {
    TypeTextTarget {
        index: IN05_INDEX,
        window_id: Some(IN05_WINDOW_ID),
    }
}

fn in05_indexed_request(text: &str, submit: bool) -> TypeTextRequest {
    TypeTextRequest {
        pid: IN05_PID,
        text: text.to_owned(),
        index: Some(IN05_INDEX),
        window_id: Some(IN05_WINDOW_ID),
        submit,
        clear: false,
        activate: false,
        x: None,
        y: None,
    }
}

fn in05_coordinate_request(text: &str) -> TypeTextRequest {
    TypeTextRequest {
        pid: IN05_PID,
        text: text.to_owned(),
        index: None,
        window_id: None,
        submit: true,
        clear: false,
        activate: false,
        x: Some(12.0),
        y: Some(34.0),
    }
}

fn in05_field(value: &str, role: &str) -> FieldSnapshot {
    FieldSnapshot {
        value: Some(value.to_owned()),
        selection: Some(TextRange {
            location: 1,
            length: 0,
        }),
        role: Some(role.to_owned()),
        placeholder: None,
    }
}

fn in05_reads(values: Vec<FieldSnapshot>) -> impl FnMut(i32, &TypeTextTarget) -> FieldSnapshot {
    let mut values = values.into_iter();
    move |_, _| values.next().unwrap_or_default()
}

fn in05_fronts(values: Vec<Option<i32>>) -> impl FnMut() -> Option<i32> {
    let mut values = values.into_iter();
    move || values.next().flatten()
}

fn in05_write_input(request: &TypeTextRequest, pre_read: &FieldSnapshot) -> WriteInput {
    WriteInput {
        request: request.clone(),
        pre_read: pre_read.clone(),
        content_already_present: false,
    }
}

fn in05_clock() -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(0);
    clock
}

#[test]
fn in05_type_verify_ladder() {
    // Arrange: the three verify stages in order.
    let raw = verify_observed("hello", "hello", None);
    let normalized = verify_observed("a\r\nb", "a\nb", None);
    let placeholder = verify_observed("Search hello", "hello", Some("Search "));

    // Assert: raw wins, then normalized, then placeholder-prefix-stripped.
    assert_eq!(raw, Some(VerifyStage::Raw));
    assert_eq!(normalized, Some(VerifyStage::Normalized));
    assert_eq!(placeholder, Some(VerifyStage::PlaceholderPrefixStripped));

    // Arrange: a non-AXTextArea renderer failure gets one AX redelivery, 1.2 s
    // sleep and re-read back to success.
    let cancel = Cancellation::new();
    let clock = in05_clock();
    let request = in05_indexed_request("hello", true);
    let target = in05_target();
    let pre_read = in05_field("", "AXTextField");
    let after_write = in05_field("", "AXTextField");
    let after_sleep = in05_field("hello", "AXTextField");
    let mut host = MockHost::new();
    host.expect_frontmost_pid()
        .times(2)
        .returning(in05_fronts(vec![Some(1), Some(1)]));
    host.expect_read_field()
        .with(eq(IN05_PID), eq(target))
        .times(3)
        .returning(in05_reads(vec![pre_read.clone(), after_write, after_sleep]));
    host.expect_write_text()
        .with(eq(IN05_PID), eq(in05_write_input(&request, &pre_read)))
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    host.expect_renderer_editing_family()
        .with(eq(IN05_PID))
        .times(1)
        .return_const(true);
    host.expect_ax_redeliver()
        .with(
            eq(IN05_PID),
            eq(AxRedeliveryRequest {
                index: IN05_INDEX,
                window_id: Some(IN05_WINDOW_ID),
                expected: "hello".to_owned(),
            }),
        )
        .times(1)
        .returning(|_, _| AxRedelivery::Written);
    host.expect_sleep()
        .with(eq(REDELIVERY_DELAY))
        .times(1)
        .returning(|_| ());
    host.expect_submit()
        .with(eq(IN05_PID))
        .times(1)
        .returning(|_| SubmitOutcome::Delivered);
    let context = TypeTextControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let result = type_text(&request, &host, &context);

    // Assert
    assert_eq!(REDELIVERY_DELAY, Duration::from_millis(1200));
    assert!(result.ok);
    assert_eq!(result.verified, Some(true));
    assert_eq!(result.verification_required.as_deref(), Some("screenshot"));
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_SCREENSHOT)
    );
    assert_eq!(result.effect.as_deref(), Some(EFFECT_FOREGROUND_TARGETED));
    assert_eq!(result.message.as_deref(), Some(MESSAGE_DELIVERED_VERIFIED));

    // Arrange: a failed recovery never clears the field or raises the app and
    // never submits; the initial write is the only write.
    let cancel_fail = Cancellation::new();
    let clock_fail = in05_clock();
    let mut failed_request = in05_indexed_request("hello", true);
    failed_request.clear = true;
    failed_request.activate = true;
    let failed_pre = in05_field("", "AXTextField");
    let mut failed_host = MockHost::new();
    failed_host
        .expect_frontmost_pid()
        .times(1)
        .returning(in05_fronts(vec![Some(1)]));
    failed_host
        .expect_read_field()
        .with(eq(IN05_PID), eq(target))
        .times(2)
        .returning(in05_reads(vec![
            failed_pre.clone(),
            in05_field("", "AXTextField"),
        ]));
    failed_host
        .expect_write_text()
        .with(
            eq(IN05_PID),
            eq(in05_write_input(&failed_request, &failed_pre)),
        )
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    failed_host
        .expect_renderer_editing_family()
        .with(eq(IN05_PID))
        .times(1)
        .return_const(true);
    failed_host
        .expect_ax_redeliver()
        .with(
            eq(IN05_PID),
            eq(AxRedeliveryRequest {
                index: IN05_INDEX,
                window_id: Some(IN05_WINDOW_ID),
                expected: "hello".to_owned(),
            }),
        )
        .times(1)
        .returning(|_, _| AxRedelivery::DidNotVerify);
    failed_host.expect_sleep().times(0);
    failed_host.expect_submit().times(0);
    let failed_context = TypeTextControl {
        cancel: &cancel_fail,
        clock: &clock_fail,
        deadline: None,
    };

    // Act
    let failed = type_text(&failed_request, &failed_host, &failed_context);

    // Assert
    assert!(!failed.ok);
    assert_eq!(failed.error.as_deref(), Some(MESSAGE_AX_REDELIVERY_FAILED));
    assert_eq!(failed.effect.as_deref(), Some(EFFECT_CONTENT_MISMATCH));
    assert_eq!(
        failed
            .editor_write_diagnosis
            .as_ref()
            .and_then(|diagnosis| diagnosis["status"].as_str()),
        Some(STATUS_DID_NOT_VERIFY)
    );

    // Arrange: coordinate input cannot verify adoption and skips auto-submit.
    let cancel_coord = Cancellation::new();
    let clock_coord = in05_clock();
    let coord_request = in05_coordinate_request("hello");
    let coord_pre = FieldSnapshot::default();
    let mut coord_host = MockHost::new();
    coord_host
        .expect_frontmost_pid()
        .times(2)
        .returning(in05_fronts(vec![Some(1), Some(1)]));
    coord_host.expect_read_field().times(0);
    coord_host
        .expect_write_text()
        .with(
            eq(IN05_PID),
            eq(in05_write_input(&coord_request, &coord_pre)),
        )
        .times(1)
        .returning(|_, _| {
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        });
    coord_host.expect_submit().times(0);
    let coord_context = TypeTextControl {
        cancel: &cancel_coord,
        clock: &clock_coord,
        deadline: None,
    };

    // Act
    let coord = type_text(&coord_request, &coord_host, &coord_context);

    // Assert
    assert!(coord.ok);
    assert_eq!(coord.verified, Some(false));
    assert_eq!(coord.effect.as_deref(), Some("unverifiable"));
    assert_eq!(coord.used_backend.as_deref(), Some(USED_BACKEND_AX_INSERT));
    assert_eq!(coord.verification_required.as_deref(), Some("screenshot"));
    assert_eq!(
        coord.message.as_deref(),
        Some(
            format!("{MESSAGE_POSTCONDITION_UNVERIFIED}{SUFFIX_SUBMIT_SKIPPED_REOBSERVE}").as_str()
        )
    );

    // Arrange: a cancelled request posts nothing.
    let cancelled_flag = Cancellation::new();
    cancelled_flag.cancel();
    let clock_cancelled = in05_clock();
    let mut cancelled_host = MockHost::new();
    cancelled_host.expect_frontmost_pid().times(0);
    cancelled_host.expect_read_field().times(0);
    cancelled_host.expect_write_text().times(0);
    cancelled_host.expect_ax_redeliver().times(0);
    cancelled_host.expect_submit().times(0);
    let cancelled_context = TypeTextControl {
        cancel: &cancelled_flag,
        clock: &clock_cancelled,
        deadline: None,
    };

    // Act
    let cancelled = type_text(&request, &cancelled_host, &cancelled_context);

    // Assert
    assert!(!cancelled.ok);
    assert_eq!(cancelled.error.as_deref(), Some("cancelled"));
}

mod press_key_spy {
    use cu_core::input::press_key::{
        KeyDispatch, OpenPanelBaseline, PressKeyHost, SelectAllOutcome, TextTarget,
    };
    use cu_core::platform::PlatformError;
    use cu_core::result::OkResult;

    mockall::mock! {
        pub Host {}
        impl PressKeyHost for Host {
            fn capture_open_panel_baseline(&self, pid: i32) -> OpenPanelBaseline;
            fn menu_command(&self, pid: i32, shortcut: &str) -> Option<OkResult>;
            fn focused_text_target(&self, pid: i32) -> Option<TextTarget>;
            fn verified_select_all(&self, pid: i32, target: &TextTarget) -> SelectAllOutcome;
            fn deliver_key(&self, pid: i32, dispatch: &KeyDispatch) -> Result<(), PlatformError>;
            fn raise_app(&self, pid: i32) -> Result<(), PlatformError>;
        }
    }
}

use press_key_spy::MockHost as MockPressKeyHost;

const IN06_BASELINE: OpenPanelBaseline = OpenPanelBaseline(9);
const IN06_TARGET: TextTarget = TextTarget(7);

fn in06_request(keys: &str, activate: bool) -> PressKeyRequest {
    PressKeyRequest {
        pid: TARGET_PID,
        keys: keys.to_owned(),
        activate,
        window_id: None,
        screenshot_id: None,
    }
}

#[test]
fn in06_key_tokenisation_and_routing() {
    // Arrange: Unicode whitespace tokenisation and the space spelling.
    let tokens = tokenize_keys("  cmd+c\u{00A0}cmd+v\t\nspace  ");

    // Assert
    assert_eq!(tokens, vec!["cmd+c", "cmd+v", "space"]);
    assert_eq!(KEY_SPACE, "space");
    assert_eq!(KeySpec::parse("space").key, KEY_SPACE);

    // Arrange: one token routes to the single path, captures the open-panel
    // baseline first and stays in the background.
    let cancel = Cancellation::new();
    let clock = in05_clock();
    let expected_single = KeyDispatch {
        token: "space".to_owned(),
        spec: KeySpec::parse("space"),
        background: true,
        panel_baseline: Some(IN06_BASELINE),
        dispatch_at: None,
    };
    let mut host = MockPressKeyHost::new();
    host.expect_raise_app().times(0);
    host.expect_capture_open_panel_baseline()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(IN06_BASELINE);
    host.expect_focused_text_target().times(0);
    host.expect_menu_command()
        .with(eq(TARGET_PID), eq("space"))
        .times(1)
        .returning(|_, _| None);
    host.expect_deliver_key()
        .with(eq(TARGET_PID), eq(expected_single))
        .times(1)
        .returning(|_, _| Ok(()));
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };

    // Act
    let single = press_key(&in06_request("space", false), &host, &control);

    // Assert
    assert_eq!(single, unverifiable());

    // Arrange: activate:true is the only raise path.
    let cancel_raise = Cancellation::new();
    let clock_raise = in05_clock();
    let expected_raised = KeyDispatch {
        token: "space".to_owned(),
        spec: KeySpec::parse("space"),
        background: false,
        panel_baseline: Some(IN06_BASELINE),
        dispatch_at: None,
    };
    let mut raise_host = MockPressKeyHost::new();
    raise_host
        .expect_capture_open_panel_baseline()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(IN06_BASELINE);
    raise_host
        .expect_raise_app()
        .with(eq(TARGET_PID))
        .times(1)
        .returning(|_| Ok(()));
    raise_host
        .expect_menu_command()
        .with(eq(TARGET_PID), eq("space"))
        .times(1)
        .returning(|_, _| None);
    raise_host
        .expect_deliver_key()
        .with(eq(TARGET_PID), eq(expected_raised))
        .times(1)
        .returning(|_, _| Ok(()));
    let raise_control = PressKeyControl {
        cancel: &cancel_raise,
        clock: &clock_raise,
        deadline: None,
    };

    // Act
    let raised = press_key(&in06_request("space", true), &raise_host, &raise_control);

    // Assert
    assert_eq!(raised, unverifiable());

    // Arrange: two or more tokens route to the ordered batch with dispatch
    // timestamps; a menu shortcut is pressed as a menu item and ctrl+a uses
    // the verified Select All on a focused text target.
    let cancel_batch = Cancellation::new();
    let mut clock_batch = MockClock::new();
    let mut times = [
        Duration::from_millis(10),
        Duration::from_millis(20),
        Duration::from_millis(30),
    ]
    .into_iter();
    clock_batch
        .expect_now()
        .times(3)
        .returning(move || times.next().unwrap_or(Duration::MAX));
    let mut menu = unverifiable();
    menu.message = Some("menu".to_owned());
    let expected_batch = KeyDispatch {
        token: "b".to_owned(),
        spec: KeySpec::parse("b"),
        background: true,
        panel_baseline: None,
        dispatch_at: Some(Duration::from_millis(10)),
    };
    let mut sequence = mockall::Sequence::new();
    let mut batch_host = MockPressKeyHost::new();
    batch_host.expect_capture_open_panel_baseline().times(0);
    batch_host
        .expect_menu_command()
        .with(eq(TARGET_PID), eq("b"))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| None);
    batch_host
        .expect_deliver_key()
        .with(eq(TARGET_PID), eq(expected_batch))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| Ok(()));
    batch_host
        .expect_menu_command()
        .with(eq(TARGET_PID), eq("cmd+c"))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(menu));
    batch_host
        .expect_focused_text_target()
        .with(eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(IN06_TARGET));
    batch_host
        .expect_verified_select_all()
        .with(eq(TARGET_PID), eq(IN06_TARGET))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(SelectAllOutcome::Verified);
    batch_host
        .expect_menu_command()
        .with(eq(TARGET_PID), eq("ctrl+a"))
        .times(0);
    let batch_control = PressKeyControl {
        cancel: &cancel_batch,
        clock: &clock_batch,
        deadline: None,
    };

    // Act
    let batch = press_key(
        &in06_request("b cmd+c ctrl+a", false),
        &batch_host,
        &batch_control,
    );

    // Assert
    assert!(batch.ok);
    assert_eq!(batch.verified, Some(true));

    // Arrange: cancellation mid-batch stops with nothing further posted.
    let cancel_after = Cancellation::new();
    let flag = cancel_after.clone();
    let mut clock_after = MockClock::new();
    clock_after
        .expect_now()
        .times(1)
        .returning(|| Duration::from_millis(50));
    let expected_first = KeyDispatch {
        token: "a".to_owned(),
        spec: KeySpec::parse("a"),
        background: true,
        panel_baseline: None,
        dispatch_at: Some(Duration::from_millis(50)),
    };
    let mut cancel_host = MockPressKeyHost::new();
    cancel_host
        .expect_menu_command()
        .with(eq(TARGET_PID), eq("a"))
        .times(1)
        .returning(|_, _| None);
    cancel_host
        .expect_deliver_key()
        .with(eq(TARGET_PID), eq(expected_first))
        .times(1)
        .returning(move |_, _| {
            flag.cancel();
            Ok(())
        });
    cancel_host
        .expect_menu_command()
        .with(eq(TARGET_PID), eq("b"))
        .times(0);
    let cancel_control = PressKeyControl {
        cancel: &cancel_after,
        clock: &clock_after,
        deadline: None,
    };

    // Act
    let cancelled = press_key(&in06_request("a b", false), &cancel_host, &cancel_control);

    // Assert
    assert!(!cancelled.ok);
    assert_eq!(cancelled.error.as_deref(), Some("cancelled"));
}

mod scroll_spy {
    use std::time::Duration;

    use cu_core::input::scroll::{
        ElementHandle, FocusLease, ParkHandle, Point, ScrollHost, WindowInfo,
    };
    use cu_core::platform::PlatformError;
    use cu_core::result::OkResult;

    mockall::mock! {
        pub Host {}
        impl ScrollHost for Host {
            fn resolve_window(&self, pid: i32) -> Option<WindowInfo>;
            fn window_visible_fraction(&self, window_id: u32) -> Option<f64>;
            fn park_window(
                &self,
                pid: i32,
                window_id: u32,
                window: &WindowInfo,
            ) -> Option<ParkHandle>;
            fn debug_log(&self, message: &str);
            fn cached_element(&self, pid: i32, index: i64) -> Option<ElementHandle>;
            fn resolve_screenshot_coordinate(
                &self,
                pid: i32,
                x: f64,
                y: f64,
                window_id: Option<u32>,
            ) -> Option<Point>;
            fn text_element_at_point(&self, pid: i32, point: Point) -> Option<ElementHandle>;
            fn focus_element(&self, element: ElementHandle);
            fn acquire_window_focus_without_raise(
                &self,
                pid: i32,
                window_id: u32,
            ) -> Option<FocusLease>;
            fn sleep(&self, duration: Duration);
            fn release_focus_lease(&self, lease: FocusLease);
            fn unpark_window(&self, park: ParkHandle, input_pid: i32);
            fn scroll_worker(&self, pid: i32, body: &str) -> Result<OkResult, PlatformError>;
        }
    }
}

use scroll_spy::MockHost as MockScrollHost;

const IN08_WINDOW_ID: u32 = 9;
const IN08_INDEX: i64 = 5;
const IN08_PARK: cu_core::input::scroll::ParkHandle = cu_core::input::scroll::ParkHandle(1);
const IN08_LEASE: cu_core::input::scroll::FocusLease = cu_core::input::scroll::FocusLease(2);
const IN08_ELEMENT: cu_core::input::scroll::ElementHandle =
    cu_core::input::scroll::ElementHandle(3);
const IN08_BODY: &str = "{\"pid\":4242,\"index\":5}";

fn in08_window() -> cu_core::input::scroll::WindowInfo {
    cu_core::input::scroll::WindowInfo {
        window_id: IN08_WINDOW_ID,
        pid: TARGET_PID,
    }
}

fn in08_request(
    index: Option<i64>,
    x: Option<f64>,
    y: Option<f64>,
) -> cu_core::input::scroll::ScrollRequest {
    cu_core::input::scroll::ScrollRequest {
        pid: TARGET_PID,
        index,
        x,
        y,
        window_id: Some(IN08_WINDOW_ID),
        body: IN08_BODY.to_owned(),
    }
}

fn in08_control<'a>(
    cancel: &'a Cancellation,
    clock: &'a dyn cu_core::clock::Clock,
) -> cu_core::input::scroll::ScrollControl<'a> {
    cu_core::input::scroll::ScrollControl {
        cancel,
        clock,
        deadline: None,
    }
}

#[test]
fn in08_scroll_park_and_thresholds() {
    use cu_core::input::scroll::{
        ERROR_NEEDS_TARGET, ERROR_NO_MOVEMENT, ERROR_NO_WINDOW_ROUTED_TARGET, Point, ScrollRequest,
        VISIBLE_FRACTION_THRESHOLD,
    };
    use mockall::Sequence;

    // Arrange: pinned constants and byte-exact worker errors.
    assert_eq!(VISIBLE_FRACTION_THRESHOLD, 0.002);
    assert_eq!(
        cu_core::input::scroll::PARK_SETTLE_DELAY,
        Duration::from_millis(800)
    );
    assert_eq!(ERROR_NEEDS_TARGET, "scroll needs {index} or {x,y}");
    assert_eq!(ERROR_NO_MOVEMENT, "no scroll movement / already at end");
    assert_eq!(
        ERROR_NO_WINDOW_ROUTED_TARGET,
        "no window-routed native scroll target"
    );

    // Arrange: the park path focuses the cached indexed element, acquires a
    // no-raise lease, sleeps 0.8 s, scrolls with the original body, releases
    // the lease and unparks.
    let cancel = Cancellation::new();
    let clock = in05_clock();
    let expected = unverifiable();
    let mut sequence = Sequence::new();
    let mut host = MockScrollHost::new();
    host.expect_resolve_window()
        .with(eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(in08_window()));
    host.expect_window_visible_fraction()
        .with(eq(IN08_WINDOW_ID))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(0.001));
    host.expect_park_window()
        .with(eq(TARGET_PID), eq(IN08_WINDOW_ID), eq(in08_window()))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(IN08_PARK));
    host.expect_debug_log()
        .with(eq("scroll park dbg: parked win=9"))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_cached_element()
        .with(eq(TARGET_PID), eq(IN08_INDEX))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(IN08_ELEMENT));
    host.expect_focus_element()
        .with(eq(IN08_ELEMENT))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_acquire_window_focus_without_raise()
        .with(eq(TARGET_PID), eq(IN08_WINDOW_ID))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Some(IN08_LEASE));
    host.expect_sleep()
        .with(eq(Duration::from_millis(800)))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_scroll_worker()
        .with(eq(TARGET_PID), eq(IN08_BODY))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(Ok(expected.clone()));
    host.expect_release_focus_lease()
        .with(eq(IN08_LEASE))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());
    host.expect_unpark_window()
        .with(eq(IN08_PARK), eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut sequence)
        .return_const(());

    // Act
    let parked = cu_core::input::scroll::scroll(
        &in08_request(Some(IN08_INDEX), None, None),
        &host,
        &in08_control(&cancel, &clock),
    );

    // Assert
    assert_eq!(parked, expected);

    // Arrange: without a cached element the screenshot point resolves and is
    // hit-tested for a text element to focus.
    let cancel_point = Cancellation::new();
    let clock_point = in05_clock();
    let point = Point { x: 12.0, y: 34.0 };
    let mut point_host = MockScrollHost::new();
    point_host
        .expect_resolve_window()
        .times(1)
        .return_const(Some(in08_window()));
    point_host
        .expect_window_visible_fraction()
        .times(1)
        .return_const(Some(0.001));
    point_host
        .expect_park_window()
        .times(1)
        .return_const(Some(IN08_PARK));
    point_host.expect_debug_log().times(1).return_const(());
    point_host.expect_cached_element().times(0);
    point_host
        .expect_resolve_screenshot_coordinate()
        .with(eq(TARGET_PID), eq(12.0), eq(34.0), eq(Some(IN08_WINDOW_ID)))
        .times(1)
        .return_const(Some(point));
    point_host
        .expect_text_element_at_point()
        .with(eq(TARGET_PID), eq(point))
        .times(1)
        .return_const(Some(IN08_ELEMENT));
    point_host
        .expect_focus_element()
        .with(eq(IN08_ELEMENT))
        .times(1)
        .return_const(());
    point_host
        .expect_acquire_window_focus_without_raise()
        .times(1)
        .return_const(Some(IN08_LEASE));
    point_host
        .expect_sleep()
        .with(eq(Duration::from_millis(800)))
        .times(1)
        .return_const(());
    point_host
        .expect_scroll_worker()
        .times(1)
        .return_const(Ok(unverifiable()));
    point_host
        .expect_release_focus_lease()
        .times(1)
        .return_const(());
    point_host.expect_unpark_window().times(1).return_const(());

    // Act
    let point_result = cu_core::input::scroll::scroll(
        &in08_request(None, Some(12.0), Some(34.0)),
        &point_host,
        &in08_control(&cancel_point, &clock_point),
    );

    // Assert
    assert_eq!(point_result, unverifiable());

    // Arrange: unpark runs on the worker error path after the lease release.
    let cancel_error = Cancellation::new();
    let clock_error = in05_clock();
    let mut error_sequence = Sequence::new();
    let mut error_host = MockScrollHost::new();
    error_host
        .expect_resolve_window()
        .times(1)
        .in_sequence(&mut error_sequence)
        .return_const(Some(in08_window()));
    error_host
        .expect_window_visible_fraction()
        .times(1)
        .in_sequence(&mut error_sequence)
        .return_const(Some(0.001));
    error_host
        .expect_park_window()
        .times(1)
        .in_sequence(&mut error_sequence)
        .return_const(Some(IN08_PARK));
    error_host
        .expect_debug_log()
        .times(1)
        .in_sequence(&mut error_sequence)
        .return_const(());
    error_host
        .expect_cached_element()
        .times(1)
        .in_sequence(&mut error_sequence)
        .return_const(Some(IN08_ELEMENT));
    error_host
        .expect_focus_element()
        .times(1)
        .in_sequence(&mut error_sequence)
        .return_const(());
    error_host
        .expect_acquire_window_focus_without_raise()
        .times(1)
        .in_sequence(&mut error_sequence)
        .return_const(Some(IN08_LEASE));
    error_host
        .expect_sleep()
        .times(1)
        .in_sequence(&mut error_sequence)
        .return_const(());
    error_host
        .expect_scroll_worker()
        .times(1)
        .in_sequence(&mut error_sequence)
        .return_const(Err(PlatformError::Unavailable));
    error_host
        .expect_release_focus_lease()
        .with(eq(IN08_LEASE))
        .times(1)
        .in_sequence(&mut error_sequence)
        .return_const(());
    error_host
        .expect_unpark_window()
        .with(eq(IN08_PARK), eq(TARGET_PID))
        .times(1)
        .in_sequence(&mut error_sequence)
        .return_const(());

    // Act
    let failed = cu_core::input::scroll::scroll(
        &in08_request(Some(IN08_INDEX), None, None),
        &error_host,
        &in08_control(&cancel_error, &clock_error),
    );

    // Assert
    assert!(!failed.ok);
    assert_eq!(
        failed.error.as_deref(),
        Some("platform service unavailable")
    );

    // Arrange: the threshold is strict; 0.002 is not occluded, and a failed
    // park on an occluded window logs occluded=true before the plain scroll.
    let cancel_visible = Cancellation::new();
    let clock_visible = in05_clock();
    let mut visible_host = MockScrollHost::new();
    visible_host
        .expect_resolve_window()
        .times(1)
        .return_const(Some(in08_window()));
    visible_host
        .expect_window_visible_fraction()
        .times(1)
        .return_const(Some(VISIBLE_FRACTION_THRESHOLD));
    visible_host.expect_park_window().times(0);
    visible_host
        .expect_debug_log()
        .with(eq("scroll park dbg: no park win=9 occluded=false"))
        .times(1)
        .return_const(());
    visible_host
        .expect_scroll_worker()
        .times(1)
        .return_const(Ok(unverifiable()));

    // Act
    let visible_result = cu_core::input::scroll::scroll(
        &in08_request(Some(IN08_INDEX), None, None),
        &visible_host,
        &in08_control(&cancel_visible, &clock_visible),
    );

    // Assert
    assert_eq!(visible_result, unverifiable());

    // Arrange: an occluded window whose park returns no handle logs true.
    let cancel_occluded = Cancellation::new();
    let clock_occluded = in05_clock();
    let mut occluded_host = MockScrollHost::new();
    occluded_host
        .expect_resolve_window()
        .times(1)
        .return_const(Some(in08_window()));
    occluded_host
        .expect_window_visible_fraction()
        .times(1)
        .return_const(Some(0.001));
    occluded_host
        .expect_park_window()
        .times(1)
        .return_const(None);
    occluded_host
        .expect_debug_log()
        .with(eq("scroll park dbg: no park win=9 occluded=true"))
        .times(1)
        .return_const(());
    occluded_host
        .expect_scroll_worker()
        .times(1)
        .return_const(Ok(unverifiable()));

    // Act
    let occluded_result = cu_core::input::scroll::scroll(
        &in08_request(Some(IN08_INDEX), None, None),
        &occluded_host,
        &in08_control(&cancel_occluded, &clock_occluded),
    );

    // Assert
    assert_eq!(occluded_result, unverifiable());

    // Arrange: the pinned missing-target worker error is returned verbatim.
    let cancel_missing = Cancellation::new();
    let clock_missing = in05_clock();
    let mut missing_host = MockScrollHost::new();
    missing_host
        .expect_resolve_window()
        .times(1)
        .return_const(None);
    missing_host
        .expect_scroll_worker()
        .with(eq(TARGET_PID), eq("{\"pid\":4242}"))
        .times(1)
        .return_const(Ok(cu_core::input::scroll::worker_error(ERROR_NEEDS_TARGET)));

    // Act
    let missing = cu_core::input::scroll::scroll(
        &ScrollRequest {
            pid: TARGET_PID,
            index: None,
            x: None,
            y: None,
            window_id: None,
            body: "{\"pid\":4242}".to_owned(),
        },
        &missing_host,
        &in08_control(&cancel_missing, &clock_missing),
    );

    // Assert
    assert!(!missing.ok);
    assert_eq!(missing.error.as_deref(), Some(ERROR_NEEDS_TARGET));
}

mod set_value_spy {
    use std::time::Duration;

    use cu_core::input::set_value::{ElementHandle, FocusClickRequest, SetValueHost};
    use cu_core::platform::{AppClassification, PlatformError};
    use cu_core::result::OkResult;
    use cu_core::tools::type_text::Args as TypeTextArgs;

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

use cu_core::input::set_value::{
    AXWRITE_FIRST_ENV, CEF_REDISPATCH_ROLES, ERROR_CANCELLED, ElementHandle, FocusClickRequest,
    MAX_READBACK_POLLS, MISMATCH_PREFIX, NATIVE_SHEET_BACKEND, PENDING_EDITOR_WRITE_OPERATION,
    READBACK_DEADLINE, READBACK_POLL_INTERVAL, RECORD_ACTION_KIND, SetValueControl,
    SetValueRequest, USED_BACKEND_AX_VALUE, VISIBLE_FRACTION_THRESHOLD, set_value,
};
use cu_core::result::OkResult;
use cu_core::tools::type_text::Args as TypeTextArgs;
use set_value_spy::MockHost as MockSetValueHost;

const IN09_PID: i32 = 4242;
const IN09_INDEX: i64 = 5;
const IN09_WINDOW_ID: u32 = 9;
const IN09_ELEMENT: ElementHandle = ElementHandle(77);

fn in09_request() -> SetValueRequest {
    SetValueRequest {
        pid: IN09_PID,
        index: IN09_INDEX,
        value: "hello".to_owned(),
        window_id: Some(IN09_WINDOW_ID),
    }
}

fn in09_control<'a>(
    cancel: &'a Cancellation,
    clock: &'a dyn cu_core::clock::Clock,
) -> SetValueControl<'a> {
    SetValueControl {
        cancel,
        clock,
        deadline: None,
    }
}

fn in09_marked(marker: &str) -> OkResult {
    let mut result = unverifiable();
    result.message = Some(marker.to_owned());
    result
}

fn in09_clock(values: Vec<Duration>) -> impl FnMut() -> Duration {
    let mut values = values.into_iter();
    move || values.next().unwrap_or(Duration::MAX)
}

#[test]
fn in09_set_value_readback() {
    use cu_core::platform::AppClassification;

    // Arrange: pinned readback constants, roles and mismatch prefix.
    assert_eq!(READBACK_DEADLINE, Duration::from_secs(2));
    assert_eq!(READBACK_POLL_INTERVAL, Duration::from_millis(100));
    assert_eq!(MAX_READBACK_POLLS, 20);
    assert_eq!(VISIBLE_FRACTION_THRESHOLD, 0.002);
    assert_eq!(PENDING_EDITOR_WRITE_OPERATION, 11);
    assert_eq!(RECORD_ACTION_KIND, 8);
    assert_eq!(NATIVE_SHEET_BACKEND, "native_sheet_ax_value");
    assert_eq!(USED_BACKEND_AX_VALUE, "ax_value");
    assert_eq!(CEF_REDISPATCH_ROLES, ["AXTextArea", "AXTextField"]);
    assert_eq!(
        MISMATCH_PREFIX,
        "AXValue write did not verify exact value; observed "
    );

    // Arrange: the native-sheet fast path writes AXValue and reads it back.
    let cancel_native = Cancellation::new();
    let clock_native = in05_clock();
    let mut native_host = MockSetValueHost::new();
    native_host
        .expect_cached_element()
        .with(eq(IN09_PID), eq(IN09_INDEX))
        .times(1)
        .return_const(Some(IN09_ELEMENT));
    native_host
        .expect_is_independent_native_sheet_text_field()
        .with(eq(IN09_ELEMENT))
        .times(1)
        .return_const(Some(true));
    native_host
        .expect_ax_set_value()
        .with(eq(IN09_PID), eq(IN09_ELEMENT), eq("hello"))
        .times(1)
        .returning(|_, _, _| Ok(()));
    native_host
        .expect_ax_string_value()
        .with(eq(IN09_PID), eq(IN09_ELEMENT))
        .times(1)
        .return_const(Some("hello".to_owned()));

    // Act
    let native = set_value(
        &in09_request(),
        &native_host,
        &in09_control(&cancel_native, &clock_native),
    );

    // Assert
    assert!(native.ok);
    assert_eq!(native.verified, Some(true));
    assert_eq!(native.used_backend.as_deref(), Some(NATIVE_SHEET_BACKEND));

    // Arrange: the non-Electron path clicks focus, writes AXValue once and
    // polls readback every 0.1 s up to 2.0 s; a mismatch reports the exact
    // text and is never retried.
    let cancel_poll = Cancellation::new();
    let mut clock_poll = MockClock::new();
    clock_poll
        .expect_now()
        .times(MAX_READBACK_POLLS + 1)
        .returning(in09_clock(
            (0..=MAX_READBACK_POLLS)
                .map(|step| Duration::from_millis(step as u64 * 100))
                .collect(),
        ));
    let mut poll_host = MockSetValueHost::new();
    poll_host
        .expect_cached_element()
        .with(eq(IN09_PID), eq(IN09_INDEX))
        .times(1)
        .return_const(None);
    poll_host
        .expect_is_independent_native_sheet_text_field()
        .times(0);
    poll_host
        .expect_pending_editor_write_guard()
        .with(
            eq(IN09_PID),
            eq(Some(IN09_WINDOW_ID)),
            eq(PENDING_EDITOR_WRITE_OPERATION),
        )
        .times(1)
        .return_const(None);
    poll_host
        .expect_record_action()
        .with(eq(IN09_PID), eq(IN09_INDEX), eq(RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    poll_host
        .expect_classify_app()
        .with(eq(IN09_PID))
        .times(1)
        .return_const(AppClassification::default());
    poll_host
        .expect_resolve_element()
        .with(eq(IN09_PID), eq(IN09_INDEX))
        .times(1)
        .return_const(Some(IN09_ELEMENT));
    poll_host
        .expect_element_role()
        .with(eq(IN09_PID), eq(IN09_ELEMENT))
        .times(1)
        .return_const(Some("AXTextField".to_owned()));
    poll_host
        .expect_renderer_editing_family()
        .with(eq(IN09_PID))
        .times(1)
        .return_const(false);
    poll_host
        .expect_focus_click_for_set_value()
        .with(eq(FocusClickRequest {
            pid: IN09_PID,
            input_pid: 9,
            window_id: Some(IN09_WINDOW_ID),
            element: IN09_ELEMENT,
            role: Some("AXTextField".to_owned()),
            is_electron_input: false,
        }))
        .times(1)
        .return_const(());
    poll_host
        .expect_ax_set_value()
        .with(eq(IN09_PID), eq(IN09_ELEMENT), eq("hello"))
        .times(1)
        .returning(|_, _, _| Ok(()));
    poll_host
        .expect_ax_string_value()
        .with(eq(IN09_PID), eq(IN09_ELEMENT))
        .times(MAX_READBACK_POLLS)
        .return_const(Some("other\u{00A0}value".to_owned()));
    poll_host
        .expect_sleep()
        .with(eq(READBACK_POLL_INTERVAL))
        .times(MAX_READBACK_POLLS - 1)
        .returning(|_| ());

    // Act
    let mismatch = set_value(
        &in09_request(),
        &poll_host,
        &in09_control(&cancel_poll, &clock_poll),
    );

    // Assert
    assert!(!mismatch.ok);
    assert_eq!(
        mismatch.error.as_deref(),
        Some("AXValue write did not verify exact value; observed \"other value\"")
    );
    assert_eq!(mismatch.effect.as_deref(), Some("unverifiable"));

    // Arrange: CEF text roles re-dispatch as encoded TypeTextArgs.
    let cancel_cef = Cancellation::new();
    let clock_cef = in05_clock();
    let expected_args = TypeTextArgs {
        activate: None,
        app: None,
        clear: None,
        index: Some(IN09_INDEX),
        pid: Some(IN09_PID),
        screenshot_id: None,
        snapshot_id: None,
        submit: Some(false),
        text: "hello".to_owned(),
        window_id: Some(IN09_WINDOW_ID),
        x: None,
        y: None,
    };
    let marker = in09_marked("type_text");
    let mut cef_host = MockSetValueHost::new();
    cef_host
        .expect_cached_element()
        .with(eq(IN09_PID), eq(IN09_INDEX))
        .times(1)
        .return_const(None);
    cef_host
        .expect_is_independent_native_sheet_text_field()
        .times(0);
    cef_host
        .expect_pending_editor_write_guard()
        .with(
            eq(IN09_PID),
            eq(Some(IN09_WINDOW_ID)),
            eq(PENDING_EDITOR_WRITE_OPERATION),
        )
        .times(1)
        .return_const(None);
    cef_host
        .expect_record_action()
        .with(eq(IN09_PID), eq(IN09_INDEX), eq(RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    cef_host
        .expect_classify_app()
        .with(eq(IN09_PID))
        .times(1)
        .return_const(AppClassification {
            is_electron: false,
            has_cef: true,
            has_chromium_input_surface: true,
        });
    cef_host
        .expect_resolve_element()
        .with(eq(IN09_PID), eq(IN09_INDEX))
        .times(1)
        .return_const(Some(IN09_ELEMENT));
    cef_host
        .expect_element_role()
        .with(eq(IN09_PID), eq(IN09_ELEMENT))
        .times(1)
        .return_const(Some("AXTextArea".to_owned()));
    cef_host
        .expect_encode_type_text_args()
        .with(eq(expected_args))
        .times(1)
        .return_const(Some("payload".to_owned()));
    cef_host
        .expect_dispatch_type_text()
        .with(eq(IN09_PID), eq("payload"))
        .times(1)
        .return_const(marker.clone());

    // Act
    let cef = set_value(
        &in09_request(),
        &cef_host,
        &in09_control(&cancel_cef, &clock_cef),
    );

    // Assert
    assert_eq!(cef, marker);

    // Arrange: a cancelled request writes nothing and reports cancelled.
    let cancel = Cancellation::new();
    cancel.cancel();
    let clock_cancel = in05_clock();
    let cancel_host = MockSetValueHost::new();

    // Act
    let cancelled = set_value(
        &in09_request(),
        &cancel_host,
        &in09_control(&cancel, &clock_cancel),
    );

    // Assert
    assert!(!cancelled.ok);
    assert_eq!(cancelled.error.as_deref(), Some(ERROR_CANCELLED));
    assert_eq!(AXWRITE_FIRST_ENV, "ANTON_CU_SET_VALUE_AXWRITE_FIRST");
}

mod select_text_spy {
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

use cu_core::input::select_text::{
    CachedNodeLookup, ERROR_NO_CACHED_SNAPSHOT, ERROR_SELECT_TEXT_ARGS,
    ElementHandle as SelectElement, RECORD_ACTION_KIND as SELECT_RECORD_ACTION_KIND,
    SelectTextControl, SelectTextRequest, SelectTextSelection, select_text,
};
use cu_core::tools::select_text::Selection;
use select_text_spy::MockHost as MockSelectTextHost;

fn in11_request() -> SelectTextRequest {
    SelectTextRequest {
        pid: TARGET_PID,
        index: 5,
        text: Some("hello".to_owned()),
        start: Some(1),
        length: Some(2),
        prefix: Some("pre".to_owned()),
        suffix: Some("post".to_owned()),
        selection: Selection::Text,
        window_id: Some(9),
        snapshot_id: Some("snap-1".to_owned()),
    }
}

fn in11_control<'a>(
    cancel: &'a Cancellation,
    clock: &'a dyn cu_core::clock::Clock,
) -> SelectTextControl<'a> {
    SelectTextControl {
        cancel,
        clock,
        deadline: None,
    }
}

#[test]
fn in11_select_text_semantics() {
    // Arrange: exact argument error and action marker kind.
    assert_eq!(
        ERROR_SELECT_TEXT_ARGS,
        "select_text needs {text} or {start,length}"
    );
    assert_eq!(ERROR_SELECT_TEXT_ARGS.len(), 42);
    assert_eq!(SELECT_RECORD_ACTION_KIND, 10);
    assert_eq!(
        ERROR_NO_CACHED_SNAPSHOT,
        "no cached snapshot \u{2014} call get_app_state first"
    );

    // Arrange: text wins over a supplied range; the selected string is
    // discarded and snapshot_id is never read.
    let cancel_text = Cancellation::new();
    let clock_text = in05_clock();
    let request = in11_request();
    let expected_selection = SelectTextSelection {
        text: "hello".to_owned(),
        prefix: Some("pre".to_owned()),
        suffix: Some("post".to_owned()),
        selection: Selection::Text,
    };
    let mut text_host = MockSelectTextHost::new();
    text_host
        .expect_cached_node()
        .with(eq(TARGET_PID), eq(5))
        .times(1)
        .return_const(CachedNodeLookup::Present);
    text_host
        .expect_cached_element()
        .with(eq(TARGET_PID), eq(5))
        .times(1)
        .return_const(Some(SelectElement(77)));
    text_host.expect_resolve_element().times(0);
    text_host
        .expect_record_action()
        .with(eq(TARGET_PID), eq(5), eq(SELECT_RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    text_host
        .expect_ax_select_text()
        .with(
            eq(TARGET_PID),
            eq(SelectElement(77)),
            eq(expected_selection),
        )
        .times(1)
        .return_const(Ok("selected hello".to_owned()));
    text_host.expect_ax_set_selected_text_range().times(0);

    // Act
    let selected = select_text(
        &request,
        &text_host,
        &in11_control(&cancel_text, &clock_text),
    );

    // Assert: only {ok:true}; selected_text stays absent.
    assert!(selected.ok);
    assert_eq!(selected.selected_text, None);
    assert_eq!(
        serde_json::to_string(&selected).unwrap_or_default(),
        "{\"ok\":true}"
    );

    // Arrange: range mode sets AXSelectedTextRange after resolving the
    // cached-missing element.
    let cancel_range = Cancellation::new();
    let clock_range = in05_clock();
    let mut range_request = in11_request();
    range_request.text = None;
    let mut range_host = MockSelectTextHost::new();
    range_host
        .expect_cached_node()
        .with(eq(TARGET_PID), eq(5))
        .times(1)
        .return_const(CachedNodeLookup::Present);
    range_host
        .expect_cached_element()
        .with(eq(TARGET_PID), eq(5))
        .times(1)
        .return_const(None);
    range_host
        .expect_resolve_element()
        .with(eq(TARGET_PID), eq(5))
        .times(1)
        .return_const(Ok(SelectElement(88)));
    range_host
        .expect_record_action()
        .with(eq(TARGET_PID), eq(5), eq(SELECT_RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    range_host.expect_ax_select_text().times(0);
    range_host
        .expect_ax_set_selected_text_range()
        .with(eq(TARGET_PID), eq(SelectElement(88)), eq(1), eq(2))
        .times(1)
        .return_const(Ok(()));

    // Act
    let ranged = select_text(
        &range_request,
        &range_host,
        &in11_control(&cancel_range, &clock_range),
    );

    // Assert
    assert_eq!(
        serde_json::to_string(&ranged).unwrap_or_default(),
        "{\"ok\":true}"
    );

    // Arrange: missing both text and a complete range is the exact error.
    let cancel_missing = Cancellation::new();
    let clock_missing = in05_clock();
    let mut missing_request = in11_request();
    missing_request.text = None;
    missing_request.length = None;
    let mut missing_host = MockSelectTextHost::new();
    missing_host
        .expect_cached_node()
        .with(eq(TARGET_PID), eq(5))
        .times(1)
        .return_const(CachedNodeLookup::Present);
    missing_host
        .expect_cached_element()
        .with(eq(TARGET_PID), eq(5))
        .times(1)
        .return_const(Some(SelectElement(77)));
    missing_host
        .expect_record_action()
        .with(eq(TARGET_PID), eq(5), eq(SELECT_RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    missing_host.expect_ax_select_text().times(0);
    missing_host.expect_ax_set_selected_text_range().times(0);

    // Act
    let missing = select_text(
        &missing_request,
        &missing_host,
        &in11_control(&cancel_missing, &clock_missing),
    );

    // Assert
    assert!(!missing.ok);
    assert_eq!(missing.error.as_deref(), Some(ERROR_SELECT_TEXT_ARGS));

    // Arrange: cached index is required; missing snapshot and out-of-range
    // index both refuse before element lookup.
    let cancel_cache = Cancellation::new();
    let clock_cache = in05_clock();
    let mut cache_host = MockSelectTextHost::new();
    cache_host
        .expect_cached_node()
        .with(eq(TARGET_PID), eq(5))
        .times(1)
        .return_const(CachedNodeLookup::MissingSnapshot);
    cache_host.expect_cached_element().times(0);
    cache_host.expect_record_action().times(0);

    // Act
    let cache_missing = select_text(
        &request,
        &cache_host,
        &in11_control(&cancel_cache, &clock_cache),
    );

    // Assert
    assert!(!cache_missing.ok);
    assert_eq!(
        cache_missing.error.as_deref(),
        Some(ERROR_NO_CACHED_SNAPSHOT)
    );
}

mod secondary_action_spy {
    use std::time::Duration;

    use cu_core::error::ToolFailure;
    use cu_core::input::context_menu::{ContextMenuOwner, ContextMenuRecovery};
    use cu_core::input::secondary_action::{ElementHandle, SecondaryActionHost, TargetLookup};
    use cu_core::platform::PlatformError;
    use cu_core::result::OkResult;

    mockall::mock! {
        pub Host {}
        impl SecondaryActionHost for Host {
            fn lookup_target(&self, pid: i32, index: i64) -> TargetLookup;
            fn record_action(&self, pid: i32, index: i64, kind: u8);
            fn release_context_menu(&self, pid: i32);
            fn native_sheet_blocked(
                &self,
                pid: i32,
                index: i64,
                element: ElementHandle,
            ) -> Option<bool>;
            fn host_window_id(&self, pid: i32, element: ElementHandle) -> Option<u32>;
            fn burst_invalidate(&self, pid: i32);
            fn perform_action(
                &self,
                pid: i32,
                element: ElementHandle,
                action: &str,
            ) -> Result<(), PlatformError>;
            fn perform_semantic_menu_action(
                &self,
                pid: i32,
                index: i64,
                action: &str,
                window_id: Option<u32>,
            ) -> OkResult;
            fn observe_open_menu(&self, pid: i32) -> Option<bool>;
            fn sleep(&self, duration: Duration);
        }
    }

    mockall::mock! {
        pub Recovery {}
        impl ContextMenuRecovery for Recovery {
            fn arm(
                &self,
                pid: i32,
                window_id: u32,
                owner: ContextMenuOwner,
            ) -> Result<(), ToolFailure>;
            fn start(&self) -> Result<(), ToolFailure>;
            fn maintain(&self, now: Duration) -> Result<(), ToolFailure>;
            fn stop(&self) -> Result<(), ToolFailure>;
        }
    }
}

use cu_core::input::context_menu::MAINTAIN_INTERVAL;
use cu_core::input::context_menu::{
    ContextMenuOwner, ERROR_CODE_NATIVE_SHEET_GUARD, ERROR_OTHER_WINDOW,
    MESSAGE_NATIVE_SHEET_BLOCKED,
};
use cu_core::input::secondary_action::{
    CachedTarget, DEFAULT_ACTION, ElementHandle as SecondaryElement, MAINTENANCE_TICKS_PER_POLL,
    MENU_VERIFY_ATTEMPTS, MENU_VERIFY_BUDGET, MENU_VERIFY_INTERVAL, MESSAGE_MENU_NOT_OBSERVED,
    RECORD_ACTION_KIND as SECONDARY_RECORD_ACTION_KIND, SecondaryActionControl,
    SecondaryActionRequest, TargetLookup, ax_action_display_name, match_action,
    perform_secondary_action,
};

fn in12_wait_clock(calls: usize) -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(calls).return_const(Duration::ZERO);
    clock
}
use secondary_action_spy::{MockHost as MockSecondaryHost, MockRecovery};

fn in12_request(action: Option<&str>) -> SecondaryActionRequest {
    SecondaryActionRequest {
        pid: TARGET_PID,
        index: 5,
        action: action.map(str::to_owned),
        window_id: Some(9),
        screenshot_id: None,
        snapshot_id: None,
        owner: ContextMenuOwner::default(),
    }
}

fn in12_control<'a>(
    cancel: &'a Cancellation,
    clock: &'a dyn cu_core::clock::Clock,
) -> SecondaryActionControl<'a> {
    SecondaryActionControl {
        cancel,
        clock,
        deadline: None,
    }
}

fn in12_target(menu_bar: bool, context_root: bool) -> CachedTarget {
    CachedTarget {
        element: SecondaryElement(77),
        actions: vec!["AXPress".to_owned(), "AXShowMenu".to_owned()],
        menu_bar_target: menu_bar,
        context_menu_root: context_root,
    }
}

#[test]
fn in12_secondary_action_menu() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: pinned fixture `input/secondary-action-menu.json`.
    let fixture = in_fixture("secondary-action-menu")?;
    let observed = &fixture["observed"];
    let binary_strings = observed["binary_strings_verified"]
        .as_array()
        .ok_or("binary strings")?;
    let string_entry = |name: &str| -> Result<&serde_json::Value, Box<dyn std::error::Error>> {
        binary_strings
            .iter()
            .find(|entry| entry["name"].as_str() == Some(name))
            .ok_or_else(|| format!("binary string {name}").into())
    };

    // Assert: fixture literals, byte lengths and unrecovered markers.
    assert_eq!(fixture["kind"], "static");
    assert_eq!(
        observed["native_sheet_guard"]["inspect_body"],
        serde_json::Value::Null
    );
    assert_eq!(
        observed["menu_verification"]["observe_open_menu_body"],
        serde_json::Value::Null
    );
    assert_eq!(observed["action_matching"]["default_action"], "AXShowMenu");
    assert_eq!(
        observed["action_matching"]["default_action_byte_length"],
        10
    );
    assert_eq!(DEFAULT_ACTION, "AXShowMenu");
    assert_eq!(DEFAULT_ACTION.len(), 10);
    assert_eq!(observed["action_matching"]["first_hit_wins"], true);
    assert_eq!(
        observed["action_matching"]["no_match"],
        "leaves the default AXShowMenu"
    );
    assert_eq!(
        observed["action_matching"]["caller_supplied_action_replaces_default"],
        true
    );
    assert_eq!(observed["native_sheet_guard"]["blocked_bit"], 24);
    assert_eq!(
        observed["native_sheet_guard"]["error_code"],
        ERROR_CODE_NATIVE_SHEET_GUARD
    );
    assert_eq!(ERROR_CODE_NATIVE_SHEET_GUARD.len(), 18);
    assert_eq!(
        observed["native_sheet_guard"]["message"],
        MESSAGE_NATIVE_SHEET_BLOCKED
    );
    assert_eq!(MESSAGE_NATIVE_SHEET_BLOCKED.len(), 122);
    assert_eq!(
        observed["same_window_ownership"]["message"],
        ERROR_OTHER_WINDOW
    );
    assert_eq!(ERROR_OTHER_WINDOW.len(), 70);
    assert_eq!(observed["arm_recovery"]["delivery_raw"], 1);
    assert_eq!(
        observed["arm_recovery"]["after_guards"],
        serde_json::json!([
            "ToolRouter.burstInvalidate(pid:)",
            "ToolRouter.startContextMenuRecovery(pid:window:delivery:) with delivery = 1"
        ])
    );
    assert_eq!(observed["menu_verification"]["observe_calls"], 5);
    assert_eq!(observed["menu_verification"]["sleep_calls"], 4);
    let sleep_seconds = observed["menu_verification"]["sleep_seconds"]
        .as_f64()
        .ok_or("sleep seconds")?;
    assert!((sleep_seconds - 0.08).abs() < f64::EPSILON);
    assert_eq!(
        observed["menu_verification"]["sleep_constant_bits"],
        "0x3fb47ae147ae147b"
    );
    assert_eq!(
        observed["menu_verification"]["raw_observation_rules"]["0"],
        "open menu positively observed -> wait returns true"
    );
    assert_eq!(
        observed["menu_verification"]["raw_observation_rules"]["3"],
        "normalized to 2 on first poll; later raw 3 does not overwrite prior classification; never counts as observed"
    );
    assert_eq!(
        observed["unverifiable_outcome"]["message"],
        MESSAGE_MENU_NOT_OBSERVED
    );
    assert_eq!(MESSAGE_MENU_NOT_OBSERVED.len(), 77);
    assert_eq!(
        observed["unverifiable_outcome"]["status_tag"].as_str(),
        unverifiable().effect.as_deref()
    );
    assert_eq!(
        observed["unverifiable_outcome"]["status_tag_byte_length"],
        12
    );
    let menu_not_observed = string_entry("menu_not_observed")?;
    assert_eq!(menu_not_observed["text"], MESSAGE_MENU_NOT_OBSERVED);
    assert_eq!(menu_not_observed["byte_length"], 77);
    let native_code = string_entry("native_sheet_guard")?;
    assert_eq!(native_code["text"], ERROR_CODE_NATIVE_SHEET_GUARD);
    assert_eq!(native_code["byte_length"], 18);
    let native_message = string_entry("native_sheet_message")?;
    assert_eq!(native_message["text"], MESSAGE_NATIVE_SHEET_BLOCKED);
    assert_eq!(native_message["byte_length"], 122);
    let another_window = string_entry("another_window")?;
    assert_eq!(another_window["text"], ERROR_OTHER_WINDOW);
    assert_eq!(another_window["byte_length"], 70);
    let unverifiable_tag = string_entry("unverifiable")?;
    assert_eq!(unverifiable_tag["text"], "unverifiable");
    assert_eq!(unverifiable_tag["byte_length"], 12);

    // Arrange: pinned menu verification budget, record kind and exact texts.
    assert_eq!(MENU_VERIFY_ATTEMPTS, 5);
    assert_eq!(MENU_VERIFY_INTERVAL, Duration::from_millis(80));
    assert_eq!(MENU_VERIFY_BUDGET, Duration::from_millis(400));
    assert_eq!(SECONDARY_RECORD_ACTION_KIND, 9);
    assert_eq!(ERROR_CODE_NATIVE_SHEET_GUARD, "native_sheet_guard");
    assert_eq!(
        MESSAGE_MENU_NOT_OBSERVED,
        "AXShowMenu delivered once; menu not observed \u{2014} re-observe before continuing"
    );
    assert_eq!(
        MESSAGE_NATIVE_SHEET_BLOCKED,
        "target is blocked by an attached child sheet; dismiss the innermost sheet first and observe again. No action was delivered"
    );
    assert_eq!(
        ERROR_OTHER_WINDOW,
        "AXShowMenu target belongs to another window \u{2014} re-observe that window"
    );

    // Arrange: three-pass action match (raw, display name, canonical raw,
    // default).
    let actions = vec!["AXPress".to_owned(), "AXShowMenu".to_owned()];
    assert_eq!(match_action("AXPress", &actions), "AXPress");
    assert_eq!(
        match_action(&ax_action_display_name("AXShowMenu"), &actions),
        "AXShowMenu"
    );
    assert_eq!(
        match_action(
            "Show Menu",
            &["Show Menu".to_owned(), "AXShowMenu".to_owned()]
        ),
        "Show Menu"
    );
    assert_eq!(
        match_action("axshowmenu", &["AXShowMenu".to_owned()]),
        "AXShowMenu"
    );
    assert_eq!(match_action("AXUnknown", &actions), "AXShowMenu");

    // Arrange: a menu-bar target goes semantic with the resolved action.
    let cancel_semantic = Cancellation::new();
    let clock_semantic = in05_clock();
    let mut semantic_host = MockSecondaryHost::new();
    semantic_host
        .expect_lookup_target()
        .with(eq(TARGET_PID), eq(5))
        .times(1)
        .return_const(TargetLookup::Target(in12_target(true, false)));
    semantic_host
        .expect_record_action()
        .with(eq(TARGET_PID), eq(5), eq(SECONDARY_RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    let mut marker = unverifiable();
    marker.message = Some("semantic".to_owned());
    semantic_host
        .expect_perform_semantic_menu_action()
        .with(eq(TARGET_PID), eq(5), eq("AXShowMenu"), eq(Some(9)))
        .times(1)
        .return_const(marker.clone());
    semantic_host.expect_release_context_menu().times(0);
    semantic_host.expect_perform_action().times(0);
    let mut semantic_recovery = MockRecovery::new();
    semantic_recovery.expect_arm().times(0);
    semantic_recovery.expect_start().times(0);
    semantic_recovery.expect_stop().times(0);

    // Act
    let semantic = perform_secondary_action(
        &in12_request(Some("Show Menu")),
        &semantic_host,
        Some(&semantic_recovery),
        &in12_control(&cancel_semantic, &clock_semantic),
    );

    // Assert
    assert_eq!(semantic, marker);

    // Arrange: a context-menu target arms recovery, polls 5 x 0.08 s and
    // reports the exact menu-not-observed unverifiable outcome.
    let cancel_not_observed = Cancellation::new();
    let wait_ticks = MAINTENANCE_TICKS_PER_POLL * MENU_VERIFY_ATTEMPTS;
    let clock_not_observed = in12_wait_clock(wait_ticks);
    let mut not_observed_host = MockSecondaryHost::new();
    not_observed_host
        .expect_lookup_target()
        .with(eq(TARGET_PID), eq(5))
        .times(1)
        .return_const(TargetLookup::Target(in12_target(false, true)));
    not_observed_host
        .expect_record_action()
        .with(eq(TARGET_PID), eq(5), eq(SECONDARY_RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    not_observed_host
        .expect_release_context_menu()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    not_observed_host
        .expect_native_sheet_blocked()
        .with(eq(TARGET_PID), eq(5), eq(SecondaryElement(77)))
        .times(1)
        .return_const(Some(false));
    not_observed_host
        .expect_host_window_id()
        .with(eq(TARGET_PID), eq(SecondaryElement(77)))
        .times(1)
        .return_const(Some(9));
    not_observed_host
        .expect_burst_invalidate()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    not_observed_host
        .expect_perform_action()
        .with(eq(TARGET_PID), eq(SecondaryElement(77)), eq("AXShowMenu"))
        .times(1)
        .return_const(Ok(()));
    not_observed_host
        .expect_sleep()
        .with(eq(MAINTAIN_INTERVAL))
        .times(wait_ticks)
        .return_const(());
    not_observed_host
        .expect_observe_open_menu()
        .with(eq(TARGET_PID))
        .times(MENU_VERIFY_ATTEMPTS)
        .return_const(Some(false));
    let mut not_observed_recovery = MockRecovery::new();
    not_observed_recovery
        .expect_arm()
        .with(eq(TARGET_PID), eq(9), eq(ContextMenuOwner::default()))
        .times(1)
        .returning(|_, _, _| Ok(()));
    not_observed_recovery
        .expect_start()
        .times(1)
        .returning(|| Ok(()));
    not_observed_recovery
        .expect_stop()
        .times(1)
        .returning(|| Ok(()));
    not_observed_recovery
        .expect_maintain()
        .times(wait_ticks)
        .returning(|_| Ok(()));

    // Act
    let not_observed = perform_secondary_action(
        &in12_request(Some("AXShowMenu")),
        &not_observed_host,
        Some(&not_observed_recovery),
        &in12_control(&cancel_not_observed, &clock_not_observed),
    );

    // Assert
    assert!(not_observed.ok);
    assert_eq!(not_observed.effect.as_deref(), Some("unverifiable"));
    assert_eq!(
        not_observed.message.as_deref(),
        Some(MESSAGE_MENU_NOT_OBSERVED)
    );
    assert_eq!(not_observed.selected_text, None);

    // Arrange: an observed menu is a plain {ok:true} success and stops the
    // recovery.
    let cancel_observed = Cancellation::new();
    let clock_observed = in12_wait_clock(MAINTENANCE_TICKS_PER_POLL);
    let mut observed_host = MockSecondaryHost::new();
    observed_host
        .expect_lookup_target()
        .with(eq(TARGET_PID), eq(5))
        .times(1)
        .return_const(TargetLookup::Target(in12_target(false, true)));
    observed_host
        .expect_record_action()
        .with(eq(TARGET_PID), eq(5), eq(SECONDARY_RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    observed_host
        .expect_release_context_menu()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    observed_host
        .expect_native_sheet_blocked()
        .with(eq(TARGET_PID), eq(5), eq(SecondaryElement(77)))
        .times(1)
        .return_const(Some(false));
    observed_host
        .expect_host_window_id()
        .with(eq(TARGET_PID), eq(SecondaryElement(77)))
        .times(1)
        .return_const(Some(9));
    observed_host
        .expect_burst_invalidate()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    observed_host
        .expect_perform_action()
        .with(eq(TARGET_PID), eq(SecondaryElement(77)), eq("AXShowMenu"))
        .times(1)
        .return_const(Ok(()));
    observed_host
        .expect_sleep()
        .with(eq(MAINTAIN_INTERVAL))
        .times(MAINTENANCE_TICKS_PER_POLL)
        .return_const(());
    observed_host
        .expect_observe_open_menu()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(Some(true));
    let mut observed_recovery = MockRecovery::new();
    observed_recovery
        .expect_arm()
        .with(eq(TARGET_PID), eq(9), eq(ContextMenuOwner::default()))
        .times(1)
        .returning(|_, _, _| Ok(()));
    observed_recovery
        .expect_start()
        .times(1)
        .returning(|| Ok(()));
    observed_recovery
        .expect_maintain()
        .times(MAINTENANCE_TICKS_PER_POLL)
        .returning(|_| Ok(()));
    observed_recovery
        .expect_stop()
        .times(1)
        .returning(|| Ok(()));

    // Act
    let observed = perform_secondary_action(
        &in12_request(Some("AXShowMenu")),
        &observed_host,
        Some(&observed_recovery),
        &in12_control(&cancel_observed, &clock_observed),
    );

    // Assert
    assert!(observed.ok);
    assert_eq!(
        serde_json::to_string(&observed).unwrap_or_default(),
        "{\"ok\":true}"
    );

    // Arrange: the native-sheet guard refuses before arming or delivering.
    let cancel_sheet = Cancellation::new();
    let clock_sheet = in05_clock();
    let mut sheet_host = MockSecondaryHost::new();
    sheet_host
        .expect_lookup_target()
        .with(eq(TARGET_PID), eq(5))
        .times(1)
        .return_const(TargetLookup::Target(in12_target(false, true)));
    sheet_host
        .expect_record_action()
        .with(eq(TARGET_PID), eq(5), eq(SECONDARY_RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    sheet_host
        .expect_release_context_menu()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    sheet_host
        .expect_native_sheet_blocked()
        .with(eq(TARGET_PID), eq(5), eq(SecondaryElement(77)))
        .times(1)
        .return_const(Some(true));
    sheet_host.expect_host_window_id().times(0);
    sheet_host.expect_burst_invalidate().times(0);
    sheet_host.expect_perform_action().times(0);
    let mut sheet_recovery = MockRecovery::new();
    sheet_recovery.expect_arm().times(0);
    sheet_recovery.expect_start().times(0);
    sheet_recovery.expect_stop().times(0);

    // Act
    let sheet = perform_secondary_action(
        &in12_request(Some("AXShowMenu")),
        &sheet_host,
        Some(&sheet_recovery),
        &in12_control(&cancel_sheet, &clock_sheet),
    );

    // Assert
    assert!(!sheet.ok);
    assert_eq!(
        sheet.error_code.as_deref(),
        Some(ERROR_CODE_NATIVE_SHEET_GUARD)
    );
    assert_eq!(sheet.error.as_deref(), Some(MESSAGE_NATIVE_SHEET_BLOCKED));

    // Arrange: a foreign host window refuses before arming or delivering.
    let cancel_window = Cancellation::new();
    let clock_window = in05_clock();
    let mut window_host = MockSecondaryHost::new();
    window_host
        .expect_lookup_target()
        .with(eq(TARGET_PID), eq(5))
        .times(1)
        .return_const(TargetLookup::Target(in12_target(false, true)));
    window_host
        .expect_record_action()
        .with(eq(TARGET_PID), eq(5), eq(SECONDARY_RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    window_host
        .expect_release_context_menu()
        .with(eq(TARGET_PID))
        .times(1)
        .return_const(());
    window_host
        .expect_native_sheet_blocked()
        .with(eq(TARGET_PID), eq(5), eq(SecondaryElement(77)))
        .times(1)
        .return_const(Some(false));
    window_host
        .expect_host_window_id()
        .with(eq(TARGET_PID), eq(SecondaryElement(77)))
        .times(1)
        .return_const(Some(7));
    window_host.expect_burst_invalidate().times(0);
    window_host.expect_perform_action().times(0);
    let mut window_recovery = MockRecovery::new();
    window_recovery.expect_arm().times(0);
    window_recovery.expect_start().times(0);
    window_recovery.expect_stop().times(0);

    // Act
    let foreign = perform_secondary_action(
        &in12_request(Some("AXShowMenu")),
        &window_host,
        Some(&window_recovery),
        &in12_control(&cancel_window, &clock_window),
    );

    // Assert
    assert!(!foreign.ok);
    assert_eq!(foreign.error.as_deref(), Some(ERROR_OTHER_WINDOW));
    Ok(())
}

mod paste_spy {
    use cu_core::input::paste::{
        Activation, ElementHandle, PasteHost, PasteTarget, PendingPasteOperation, PreparedPaste,
        TextRange, WindowInfo,
    };
    use cu_core::result::OkResult;

    mockall::mock! {
        pub Host {}
        impl PasteHost for Host {
            fn explicit_action_window(&self, pid: i32, window_id: u32) -> Option<WindowInfo>;
            fn explicit_keyboard_window(&self, pid: i32) -> Option<WindowInfo>;
            fn preferred_window_from_list(&self, pid: i32) -> Option<WindowInfo>;
            fn resolve_window(&self, pid: i32) -> Option<WindowInfo>;
            fn pending_editor_write_guard(
                &self,
                target: &PasteTarget,
                operation: &PendingPasteOperation,
            ) -> Option<OkResult>;
            fn focused_text_element(&self, pid: i32) -> Option<ElementHandle>;
            fn focused_native_text_element(&self, target: &PasteTarget) -> Option<ElementHandle>;
            fn preparation_is_bound(&self, target: &PasteTarget) -> bool;
            fn preserve_inactive_text_focus(&self, target: &PasteTarget) -> Option<OkResult>;
            fn host_window_id(&self, element: ElementHandle) -> Option<u32>;
            fn string_value(&self, element: ElementHandle) -> Option<String>;
            fn selected_text_range(&self, element: ElementHandle) -> Option<TextRange>;
            fn element_equal(&self, first: ElementHandle, second: ElementHandle) -> bool;
            fn web_area_ancestor(&self, element: ElementHandle, max_depth: usize) -> bool;
            fn complete_renderer_preparation(&self, target: &PasteTarget);
            fn begin_activation(&self, activation: &Activation) -> bool;
            fn end_activation(&self, activation: &Activation, activated: bool);
            fn app_terminated(&self, pid: i32) -> bool;
            fn frontmost_pid(&self) -> Option<i32>;
            fn run_prepared_paste(
                &self,
                target: &PasteTarget,
                prepared: &PreparedPaste,
            ) -> OkResult;
        }
    }
}

use cu_core::input::paste::{
    ERROR_FOCUS_NOT_OWNED, ERROR_FOCUS_PREP_UNBOUND, ERROR_LIVE_FOCUS_UNAVAILABLE,
    ERROR_NO_WINDOW_FOR_PID, ERROR_SNAPSHOT_CHANGED, ElementHandle as PasteElement,
    FORMAT_ERROR_PREFIX, FORMAT_ERROR_SUFFIX, MAX_WEB_AREA_DEPTH, PasteControl, PasteRequest,
    PasteTarget, PendingPasteOperation, PreparedPaste, TextRange as PasteTextRange,
    WindowInfo as PasteWindow, format_unsupported, normalize_format, paste, resolve_window,
};
use paste_spy::MockHost as MockPasteHost;

const IN13_PID: i32 = 4242;
const IN13_WINDOW_ID: u32 = 9;
const IN13_ELEMENT: PasteElement = PasteElement(77);
const IN13_WINDOW: PasteWindow = PasteWindow {
    window_id: IN13_WINDOW_ID,
    pid: IN13_PID,
};
const IN13_TARGET: PasteTarget = PasteTarget {
    pid: IN13_PID,
    window_id: IN13_WINDOW_ID,
};
const IN13_RANGE: PasteTextRange = PasteTextRange {
    location: 1,
    length: 2,
};

fn in13_request(format: &str) -> PasteRequest {
    PasteRequest {
        pid: IN13_PID,
        app: None,
        format: format.to_owned(),
        screenshot_id: None,
        text: "hello".to_owned(),
        window_id: None,
    }
}

fn in13_control<'a>(
    cancel: &'a Cancellation,
    clock: &'a dyn cu_core::clock::Clock,
) -> PasteControl<'a> {
    PasteControl {
        cancel,
        clock,
        deadline: None,
    }
}

fn in13_keyboard_window(host: &mut MockPasteHost) {
    host.expect_explicit_keyboard_window()
        .with(eq(IN13_PID))
        .times(1)
        .return_const(Some(IN13_WINDOW));
}

fn in13_guard_none(host: &mut MockPasteHost) {
    host.expect_pending_editor_write_guard()
        .with(
            eq(IN13_TARGET),
            eq(PendingPasteOperation {
                format: "text".to_owned(),
                text: "hello".to_owned(),
            }),
        )
        .times(1)
        .returning(|_, _| None);
}

fn in13_snapshots(host: &mut MockPasteHost, times: usize) {
    host.expect_string_value()
        .with(eq(IN13_ELEMENT))
        .times(times)
        .return_const(Some("before".to_owned()));
    host.expect_selected_text_range()
        .with(eq(IN13_ELEMENT))
        .times(times)
        .return_const(Some(IN13_RANGE));
}

fn in13_marker() -> cu_core::result::OkResult {
    let mut result = unverifiable();
    result.message = Some("paste prepared".to_owned());
    result
}

#[test]
fn in13_paste_precedence_and_format() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the static refusal fixture is consumed against production
    // constants and exact failure outputs.
    let fixture = in_fixture("paste-refusals")?;
    let strings = fixture["strings"]
        .as_array()
        .ok_or("paste refusal strings")?;
    let expected_at = |index: usize| -> Result<&str, Box<dyn std::error::Error>> {
        Ok(strings.get(index).ok_or("paste refusal entry")?["text"]
            .as_str()
            .ok_or("paste refusal text")?)
    };

    // Assert: all six 0.7.10 refusal strings match production constants.
    let format_entry = strings.first().ok_or("format refusal entry")?;
    assert_eq!(
        format_entry["text"].as_str(),
        Some(format_unsupported("<lowercased>").as_str())
    );
    assert_eq!(format_entry["prefix"].as_str(), Some(FORMAT_ERROR_PREFIX));
    assert_eq!(format_entry["suffix"].as_str(), Some(FORMAT_ERROR_SUFFIX));
    assert_eq!(expected_at(1)?, ERROR_NO_WINDOW_FOR_PID);
    assert_eq!(expected_at(2)?, ERROR_FOCUS_NOT_OWNED);
    assert_eq!(expected_at(3)?, ERROR_FOCUS_PREP_UNBOUND);
    assert_eq!(expected_at(4)?, ERROR_LIVE_FOCUS_UNAVAILABLE);
    assert_eq!(expected_at(5)?, ERROR_SNAPSHOT_CHANGED);
    assert_eq!(fixture["0_7_10_verified"], serde_json::json!(true));

    // Arrange / Act / Assert: format normalisation, lowercasing and exact error.
    assert_eq!(normalize_format(""), Ok("text".to_owned()));
    assert_eq!(normalize_format("TEXT"), Ok("text".to_owned()));
    assert_eq!(normalize_format("Md"), Ok("md".to_owned()));
    assert_eq!(normalize_format("HTML"), Ok("html".to_owned()));
    assert_eq!(
        normalize_format("PDF"),
        Err("paste format pdf is unsupported; use text, md, or html".to_owned())
    );
    let cancel_format = Cancellation::new();
    let clock_format = in05_clock();
    let format_host = MockPasteHost::new();
    let invalid = paste(
        &in13_request("RTF"),
        &format_host,
        &in13_control(&cancel_format, &clock_format),
    );
    assert!(!invalid.ok);
    assert_eq!(
        invalid.error.as_deref(),
        Some("paste format rtf is unsupported; use text, md, or html")
    );

    // Arrange: the md/html formats pass the allow-list lowercased; an
    // unbound focus-preparation target refuses with the exact 93-byte message
    // and never claims renderer preparation or activation.
    let cancel_unbound = Cancellation::new();
    let clock_unbound = in05_clock();
    let mut md_host = MockPasteHost::new();
    md_host
        .expect_explicit_keyboard_window()
        .with(eq(IN13_PID))
        .times(1)
        .return_const(Some(IN13_WINDOW));
    md_host
        .expect_pending_editor_write_guard()
        .with(
            eq(IN13_TARGET),
            eq(PendingPasteOperation {
                format: "md".to_owned(),
                text: "hello".to_owned(),
            }),
        )
        .times(1)
        .returning(|_, _| None);
    md_host
        .expect_focused_text_element()
        .with(eq(IN13_PID))
        .times(1)
        .return_const(None);
    md_host
        .expect_focused_native_text_element()
        .with(eq(IN13_TARGET))
        .times(1)
        .return_const(None);
    md_host
        .expect_preparation_is_bound()
        .with(eq(IN13_TARGET))
        .times(1)
        .return_const(false);
    md_host.expect_begin_activation().times(0);
    md_host.expect_web_area_ancestor().times(0);
    md_host.expect_complete_renderer_preparation().times(0);
    let unbound = paste(
        &in13_request("MD"),
        &md_host,
        &in13_control(&cancel_unbound, &clock_unbound),
    );
    assert!(!unbound.ok);
    assert_eq!(unbound.error.as_deref(), Some(ERROR_FOCUS_PREP_UNBOUND));
    assert_eq!(ERROR_FOCUS_PREP_UNBOUND.len(), 93);

    // Arrange: window precedence explicit -> keyboard -> list+preferred -> resolve.
    let mut explicit_host = MockPasteHost::new();
    explicit_host
        .expect_explicit_action_window()
        .with(eq(IN13_PID), eq(IN13_WINDOW_ID))
        .times(1)
        .return_const(Some(IN13_WINDOW));
    explicit_host.expect_explicit_keyboard_window().times(0);
    explicit_host.expect_preferred_window_from_list().times(0);
    explicit_host.expect_resolve_window().times(0);
    let explicit = resolve_window(IN13_PID, Some(IN13_WINDOW_ID), &explicit_host);
    assert_eq!(explicit, Some(IN13_WINDOW));

    let mut keyboard_host = MockPasteHost::new();
    keyboard_host
        .expect_explicit_action_window()
        .with(eq(IN13_PID), eq(IN13_WINDOW_ID))
        .times(1)
        .return_const(None);
    keyboard_host
        .expect_explicit_keyboard_window()
        .with(eq(IN13_PID))
        .times(1)
        .return_const(Some(IN13_WINDOW));
    keyboard_host.expect_preferred_window_from_list().times(0);
    keyboard_host.expect_resolve_window().times(0);
    let keyboard = resolve_window(IN13_PID, Some(IN13_WINDOW_ID), &keyboard_host);
    assert_eq!(keyboard, Some(IN13_WINDOW));

    let mut preferred_host = MockPasteHost::new();
    preferred_host
        .expect_explicit_keyboard_window()
        .with(eq(IN13_PID))
        .times(1)
        .return_const(None);
    preferred_host
        .expect_preferred_window_from_list()
        .with(eq(IN13_PID))
        .times(1)
        .return_const(Some(IN13_WINDOW));
    preferred_host.expect_resolve_window().times(0);
    let preferred = resolve_window(IN13_PID, None, &preferred_host);
    assert_eq!(preferred, Some(IN13_WINDOW));

    let mut resolve_host = MockPasteHost::new();
    resolve_host
        .expect_explicit_keyboard_window()
        .with(eq(IN13_PID))
        .times(1)
        .return_const(None);
    resolve_host
        .expect_preferred_window_from_list()
        .with(eq(IN13_PID))
        .times(1)
        .return_const(None);
    resolve_host
        .expect_resolve_window()
        .with(eq(IN13_PID))
        .times(1)
        .return_const(Some(IN13_WINDOW));
    let resolved = resolve_window(IN13_PID, None, &resolve_host);
    assert_eq!(resolved, Some(IN13_WINDOW));

    // Arrange: no window resolves to the exact refusal.
    let cancel_none = Cancellation::new();
    let clock_none = in05_clock();
    let mut none_host = MockPasteHost::new();
    none_host
        .expect_explicit_keyboard_window()
        .with(eq(IN13_PID))
        .times(1)
        .return_const(None);
    none_host
        .expect_preferred_window_from_list()
        .with(eq(IN13_PID))
        .times(1)
        .return_const(None);
    none_host
        .expect_resolve_window()
        .with(eq(IN13_PID))
        .times(1)
        .return_const(None);
    none_host.expect_pending_editor_write_guard().times(0);
    let no_window = paste(
        &in13_request("text"),
        &none_host,
        &in13_control(&cancel_none, &clock_none),
    );
    assert!(!no_window.ok);
    assert_eq!(no_window.error.as_deref(), Some(ERROR_NO_WINDOW_FOR_PID));

    // Arrange: depth-64 AXWebArea ancestor triggers renderer preparation and
    // delivery passes through the prepared paste.
    let cancel_depth = Cancellation::new();
    let clock_depth = in05_clock();
    let mut depth_host = MockPasteHost::new();
    in13_keyboard_window(&mut depth_host);
    in13_guard_none(&mut depth_host);
    depth_host
        .expect_focused_text_element()
        .with(eq(IN13_PID))
        .times(2)
        .return_const(Some(IN13_ELEMENT));
    depth_host
        .expect_host_window_id()
        .with(eq(IN13_ELEMENT))
        .times(2)
        .return_const(Some(IN13_WINDOW_ID));
    in13_snapshots(&mut depth_host, 2);
    depth_host
        .expect_begin_activation()
        .with(eq(cu_core::input::paste::Activation {
            pid: IN13_PID,
            window_id: IN13_WINDOW_ID,
        }))
        .times(1)
        .return_const(true);
    depth_host
        .expect_web_area_ancestor()
        .with(eq(IN13_ELEMENT), eq(MAX_WEB_AREA_DEPTH))
        .times(1)
        .return_const(true);
    depth_host
        .expect_complete_renderer_preparation()
        .with(eq(IN13_TARGET))
        .times(1)
        .return_const(());
    depth_host
        .expect_app_terminated()
        .with(eq(IN13_PID))
        .times(1)
        .return_const(false);
    depth_host
        .expect_frontmost_pid()
        .times(1)
        .return_const(Some(IN13_PID));
    depth_host
        .expect_element_equal()
        .with(eq(IN13_ELEMENT), eq(IN13_ELEMENT))
        .times(1)
        .return_const(true);
    let delivered = in13_marker();
    depth_host
        .expect_run_prepared_paste()
        .with(
            eq(IN13_TARGET),
            eq(PreparedPaste {
                format: "text".to_owned(),
                text: "hello".to_owned(),
                element: Some(IN13_ELEMENT),
            }),
        )
        .times(1)
        .return_const(delivered.clone());
    depth_host
        .expect_end_activation()
        .with(
            eq(cu_core::input::paste::Activation {
                pid: IN13_PID,
                window_id: IN13_WINDOW_ID,
            }),
            eq(true),
        )
        .times(1)
        .return_const(());
    let depth_result = paste(
        &in13_request("text"),
        &depth_host,
        &in13_control(&cancel_depth, &clock_depth),
    );
    assert_eq!(depth_result, delivered);

    // Arrange: cross-window focus refuses before activation.
    let cancel_owned = Cancellation::new();
    let clock_owned = in05_clock();
    let mut owned_host = MockPasteHost::new();
    in13_keyboard_window(&mut owned_host);
    in13_guard_none(&mut owned_host);
    owned_host
        .expect_focused_text_element()
        .with(eq(IN13_PID))
        .times(1)
        .return_const(Some(IN13_ELEMENT));
    owned_host
        .expect_host_window_id()
        .with(eq(IN13_ELEMENT))
        .times(1)
        .return_const(Some(7));
    owned_host.expect_begin_activation().times(0);
    owned_host.expect_run_prepared_paste().times(0);
    let not_owned = paste(
        &in13_request("text"),
        &owned_host,
        &in13_control(&cancel_owned, &clock_owned),
    );
    assert!(!not_owned.ok);
    assert_eq!(not_owned.error.as_deref(), Some(ERROR_FOCUS_NOT_OWNED));

    // Arrange: focus loss after activation refuses and ends the activation.
    let cancel_loss = Cancellation::new();
    let clock_loss = in05_clock();
    let mut loss_host = MockPasteHost::new();
    in13_keyboard_window(&mut loss_host);
    in13_guard_none(&mut loss_host);
    let mut loss_seq = Sequence::new();
    loss_host
        .expect_focused_text_element()
        .with(eq(IN13_PID))
        .times(1)
        .in_sequence(&mut loss_seq)
        .return_const(Some(IN13_ELEMENT));
    loss_host
        .expect_host_window_id()
        .with(eq(IN13_ELEMENT))
        .times(1)
        .in_sequence(&mut loss_seq)
        .return_const(Some(IN13_WINDOW_ID));
    in13_snapshots(&mut loss_host, 1);
    loss_host
        .expect_begin_activation()
        .times(1)
        .return_const(true);
    loss_host
        .expect_web_area_ancestor()
        .times(1)
        .return_const(false);
    loss_host
        .expect_focused_text_element()
        .with(eq(IN13_PID))
        .times(1)
        .in_sequence(&mut loss_seq)
        .return_const(None);
    loss_host
        .expect_focused_native_text_element()
        .with(eq(IN13_TARGET))
        .times(1)
        .in_sequence(&mut loss_seq)
        .return_const(None);
    loss_host.expect_run_prepared_paste().times(0);
    loss_host
        .expect_end_activation()
        .with(
            eq(cu_core::input::paste::Activation {
                pid: IN13_PID,
                window_id: IN13_WINDOW_ID,
            }),
            eq(true),
        )
        .times(1)
        .return_const(());
    let lost = paste(
        &in13_request("text"),
        &loss_host,
        &in13_control(&cancel_loss, &clock_loss),
    );
    assert!(!lost.ok);
    assert_eq!(lost.error.as_deref(), Some(ERROR_LIVE_FOCUS_UNAVAILABLE));

    // Arrange: a changed snapshot refuses before delivery.
    let cancel_changed = Cancellation::new();
    let clock_changed = in05_clock();
    let mut changed_host = MockPasteHost::new();
    in13_keyboard_window(&mut changed_host);
    in13_guard_none(&mut changed_host);
    changed_host
        .expect_focused_text_element()
        .times(2)
        .return_const(Some(IN13_ELEMENT));
    changed_host
        .expect_host_window_id()
        .times(2)
        .return_const(Some(IN13_WINDOW_ID));
    let mut change_seq = Sequence::new();
    changed_host
        .expect_string_value()
        .with(eq(IN13_ELEMENT))
        .times(1)
        .in_sequence(&mut change_seq)
        .return_const(Some("before".to_owned()));
    changed_host
        .expect_selected_text_range()
        .with(eq(IN13_ELEMENT))
        .times(1)
        .in_sequence(&mut change_seq)
        .return_const(Some(IN13_RANGE));
    changed_host
        .expect_string_value()
        .with(eq(IN13_ELEMENT))
        .times(1)
        .in_sequence(&mut change_seq)
        .return_const(Some("after".to_owned()));
    changed_host
        .expect_selected_text_range()
        .with(eq(IN13_ELEMENT))
        .times(1)
        .in_sequence(&mut change_seq)
        .return_const(Some(IN13_RANGE));
    changed_host
        .expect_begin_activation()
        .times(1)
        .return_const(true);
    changed_host
        .expect_web_area_ancestor()
        .times(1)
        .return_const(false);
    changed_host
        .expect_app_terminated()
        .times(1)
        .return_const(false);
    changed_host
        .expect_frontmost_pid()
        .times(1)
        .return_const(Some(IN13_PID));
    changed_host
        .expect_element_equal()
        .times(1)
        .return_const(true);
    changed_host.expect_run_prepared_paste().times(0);
    changed_host
        .expect_end_activation()
        .times(1)
        .return_const(());
    let changed = paste(
        &in13_request("text"),
        &changed_host,
        &in13_control(&cancel_changed, &clock_changed),
    );
    assert!(!changed.ok);
    assert_eq!(changed.error.as_deref(), Some(ERROR_SNAPSHOT_CHANGED));
    Ok(())
}

mod drag_spy {
    use std::time::Duration;

    use cu_core::input::drag::{DragHost, DragRequest, Point, WindowElement};
    use cu_core::platform::{PlatformError, WindowBounds};

    mockall::mock! {
        pub Host {}
        impl DragHost for Host {
            fn window_frame(&self, pid: i32, window_id: Option<u32>) -> Option<WindowBounds>;
            fn role_at_point(&self, pid: i32, point: Point) -> Option<String>;
            fn ax_window(&self, pid: i32) -> Option<WindowElement>;
            fn ax_position(&self, element: WindowElement) -> Option<Point>;
            fn set_ax_position(
                &self,
                element: WindowElement,
                point: Point,
            ) -> Result<(), PlatformError>;
            fn sleep(&self, duration: Duration);
            fn synthetic_drag(&self, request: &DragRequest) -> Result<(), PlatformError>;
        }
    }
}

use cu_core::input::drag::{
    AX_MOVE_WAIT, DEFAULT_STEPS, DragControl, DragRequest as In15Request, INTERACTIVE_ROLES,
    MESSAGE_SYNTHETIC, MESSAGE_TITLE_BAR_MOVED, Point as DragPoint, TITLE_BAR_MAX_HEIGHT,
    USED_BACKEND_BACKGROUND_TARGETED, VERIFICATION_SCREENSHOT, WindowElement as DragWindow, drag,
    drag_start_is_in_window_title_bar,
};
use cu_core::platform::WindowBounds as DragWindowBounds;

const IN15_PID: i32 = 4242;
const IN15_WINDOW_ID: u32 = 9;
const IN15_WINDOW: DragWindowBounds = DragWindowBounds {
    x: 100.0,
    y: 200.0,
    width: 400.0,
    height: 300.0,
};
const IN15_START: DragPoint = DragPoint { x: 200.0, y: 210.0 };
const IN15_ORIGIN: DragPoint = DragPoint { x: 100.0, y: 200.0 };
const IN15_TARGET: DragPoint = DragPoint { x: 160.0, y: 220.0 };
const IN15_ELEMENT: DragWindow = DragWindow(11);

fn in15_request() -> In15Request {
    In15Request {
        pid: IN15_PID,
        from: IN15_START,
        to: DragPoint { x: 260.0, y: 230.0 },
        steps: DEFAULT_STEPS,
        window_id: Some(IN15_WINDOW_ID),
        hold_ms: None,
        step_ms: None,
    }
}

fn in15_control<'a>(
    cancel: &'a Cancellation,
    clock: &'a dyn cu_core::clock::Clock,
) -> DragControl<'a> {
    DragControl {
        cancel,
        clock,
        deadline: None,
    }
}

fn in15_gate_host(role: &str) -> drag_spy::MockHost {
    let mut host = drag_spy::MockHost::new();
    host.expect_window_frame()
        .with(eq(IN15_PID), eq(Some(IN15_WINDOW_ID)))
        .times(1)
        .return_const(Some(IN15_WINDOW));
    let role = role.to_owned();
    host.expect_role_at_point()
        .with(eq(IN15_PID), eq(IN15_START))
        .times(1)
        .return_const(Some(role));
    host
}

#[test]
fn in15_drag_titlebar_gate() {
    // Arrange: constants and the 29-role list.
    assert_eq!(TITLE_BAR_MAX_HEIGHT, 56.0);
    assert_eq!(AX_MOVE_WAIT, Duration::from_millis(50));
    assert_eq!(INTERACTIVE_ROLES.len(), 29);
    assert_eq!(DEFAULT_STEPS, 10);

    // Act / Assert: gate boundaries over the window frame.
    assert!(drag_start_is_in_window_title_bar(
        IN15_START,
        &IN15_WINDOW,
        "AXWindow"
    ));
    assert!(drag_start_is_in_window_title_bar(
        DragPoint { x: 100.0, y: 230.0 },
        &IN15_WINDOW,
        ""
    ));
    assert!(!drag_start_is_in_window_title_bar(
        DragPoint { x: 177.9, y: 229.9 },
        &IN15_WINDOW,
        "AXWindow"
    ));
    assert!(!drag_start_is_in_window_title_bar(
        DragPoint { x: 100.0, y: 257.0 },
        &IN15_WINDOW,
        "AXWindow"
    ));
    assert!(!drag_start_is_in_window_title_bar(
        DragPoint { x: 500.5, y: 210.0 },
        &IN15_WINDOW,
        "AXWindow"
    ));
    assert!(!drag_start_is_in_window_title_bar(
        DragPoint { x: 99.5, y: 210.0 },
        &IN15_WINDOW,
        "AXWindow"
    ));
    assert!(
        INTERACTIVE_ROLES
            .iter()
            .all(|role| !drag_start_is_in_window_title_bar(IN15_START, &IN15_WINDOW, role))
    );

    // Arrange: the title-bar path moves the window and verifies the frame.
    let cancel = Cancellation::new();
    let clock = in05_clock();
    let mut moved = in15_gate_host("AXWindow");
    moved
        .expect_ax_window()
        .with(eq(IN15_PID))
        .times(1)
        .return_const(Some(IN15_ELEMENT));
    let mut queue = std::collections::VecDeque::from([Some(IN15_ORIGIN), Some(IN15_TARGET)]);
    moved
        .expect_ax_position()
        .with(eq(IN15_ELEMENT))
        .times(2)
        .returning(move |_| queue.pop_front().flatten());
    moved
        .expect_set_ax_position()
        .with(eq(IN15_ELEMENT), eq(IN15_TARGET))
        .times(1)
        .return_const(Ok(()));
    moved
        .expect_sleep()
        .with(eq(AX_MOVE_WAIT))
        .times(1)
        .return_const(());
    moved.expect_synthetic_drag().times(0);

    // Act
    let moved_result = drag(&in15_request(), &moved, &in15_control(&cancel, &clock));

    // Assert
    assert!(moved_result.ok);
    assert_eq!(moved_result.verified, Some(true));
    assert_eq!(
        moved_result.message.as_deref(),
        Some(MESSAGE_TITLE_BAR_MOVED)
    );
    assert_eq!(moved_result.effect, None);

    // Arrange: an interactive role falls back to the synthetic path.
    let cancel_role = Cancellation::new();
    let mut fallback = in15_gate_host("AXButton");
    fallback
        .expect_synthetic_drag()
        .with(eq(in15_request()))
        .times(1)
        .return_const(Ok(()));

    // Act
    let fallback_result = drag(
        &in15_request(),
        &fallback,
        &in15_control(&cancel_role, &clock),
    );

    // Assert
    assert!(fallback_result.ok);
    assert_eq!(fallback_result.verified, Some(false));
    assert_eq!(fallback_result.effect, None);
    assert_eq!(
        fallback_result.used_backend.as_deref(),
        Some(USED_BACKEND_BACKGROUND_TARGETED)
    );
    assert_eq!(
        fallback_result.verification_required.as_deref(),
        Some(VERIFICATION_SCREENSHOT)
    );
    assert_eq!(fallback_result.message.as_deref(), Some(MESSAGE_SYNTHETIC));

    // Arrange: a failed synthetic move never reports success.
    let cancel_failed = Cancellation::new();
    let mut failed = in15_gate_host("AXButton");
    failed
        .expect_synthetic_drag()
        .with(eq(in15_request()))
        .times(1)
        .return_const(Err(PlatformError::Unavailable));

    // Act
    let failed_result = drag(
        &in15_request(),
        &failed,
        &in15_control(&cancel_failed, &clock),
    );

    // Assert
    assert!(!failed_result.ok);
    assert_eq!(failed_result.verified, None);
    assert_eq!(failed_result.effect, None);
    assert_eq!(
        failed_result.error.as_deref(),
        Some("platform service unavailable")
    );
}

mod drag_paths_spy {
    use std::time::Duration;

    use cu_core::input::drag_paths::{
        AnchorCheck, BurstCheck, BurstCheckRequest, CursorSample, DragPathsHost,
    };
    use cu_core::platform::{PlatformError, WindowBounds};
    use cu_core::tools::drag_paths::Path;

    mockall::mock! {
        pub Host {}
        impl DragPathsHost for Host {
            fn env_value(&self, key: &str) -> Option<String>;
            fn permissions_granted(&self) -> bool;
            fn anchor_check(
                &self,
                pid: i32,
                window_id: Option<u32>,
                screenshot_id: Option<String>,
            ) -> AnchorCheck;
            fn clear_anchor(
                &self,
                pid: i32,
                window_id: Option<u32>,
            ) -> Result<(), PlatformError>;
            fn has_pending_editor_write(&self, pid: i32, window_id: Option<u32>) -> Option<bool>;
            fn window_frame(&self, pid: i32, window_id: Option<u32>) -> Option<WindowBounds>;
            fn cursor_sample(&self) -> Option<CursorSample>;
            fn sleep(&self, duration: Duration);
            fn begin_activation(&self, pid: i32) -> bool;
            fn end_activation(&self, pid: i32, activated: bool);
            fn deliver_stroke(&self, pid: i32, path: &Path) -> Result<(), PlatformError>;
        }
    }

    mockall::mock! {
        pub Burst {}
        impl BurstCheck for Burst {
            fn has_context(&self, request: &BurstCheckRequest) -> bool;
        }
    }
}

use cu_core::input::drag_paths::{
    ANCHOR_FRESHNESS, CURSOR_ABORT_ENV, CURSOR_ABORT_PROVENANCE_ENV, CURSOR_RESAMPLE_DELAY,
    CursorPoint as In17Point, CursorSample, DragPathsControl, DragPathsRequest,
    ERROR_BUTTON_IN_WINDOW, ERROR_CURSOR_INTRUSION, ERROR_DEADLINE_EXCEEDED, ERROR_HOLD_MS_RANGE,
    ERROR_PATHS_RANGE, ERROR_PERMISSION_DENIED, ERROR_POINT_FINITE, ERROR_POINTS_RANGE,
    ERROR_STEP_MS_RANGE, ERROR_STEPS_RANGE, MID_BATCH_PREFIX, MID_BATCH_SUFFIX,
    PENDING_WRITE_WITHHELD, SUFFIX_NO_PATHS_POSTED, SUFFIX_REFUSING, SUFFIX_REOBSERVE,
    anchor_is_fresh, cursor_guard_enabled, drag_paths, mid_batch_message, point_in_window,
    refusal_message, validate_paths,
};
use cu_core::tools::drag_paths::Path as In17Path;
use drag_paths_spy::{MockBurst, MockHost as MockDragPathsHost};

const IN17_PID: i32 = 4242;
const IN17_WINDOW_ID: u32 = 9;
const IN17_WINDOW: DragWindowBounds = DragWindowBounds {
    x: 100.0,
    y: 200.0,
    width: 400.0,
    height: 300.0,
};
const IN17_CLEAR: In17Point = In17Point { x: 10.0, y: 10.0 };
const IN17_INSIDE: In17Point = In17Point { x: 150.0, y: 250.0 };

fn in17_path(index: f64) -> In17Path {
    In17Path {
        hold_ms: None,
        points: vec![[index, 50.0], [index + 10.0, 60.0]],
        step_ms: None,
        steps: None,
    }
}

fn in17_request(abort: Option<bool>) -> DragPathsRequest {
    DragPathsRequest {
        pid: IN17_PID,
        window_id: Some(IN17_WINDOW_ID),
        screenshot_id: None,
        paths: vec![in17_path(100.0), in17_path(200.0)],
        abort_if_cursor_in_window: abort,
    }
}

fn in17_control<'a>(
    cancel: &'a Cancellation,
    clock: &'a dyn cu_core::clock::Clock,
) -> DragPathsControl<'a> {
    DragPathsControl {
        cancel,
        clock,
        deadline: None,
    }
}

fn in17_clear_sample() -> CursorSample {
    CursorSample {
        point: IN17_CLEAR,
        buttons: 0,
    }
}

fn in17_samples(values: Vec<Option<CursorSample>>) -> impl FnMut() -> Option<CursorSample> {
    let mut queue = std::collections::VecDeque::from(values);
    move || queue.pop_front().flatten()
}

fn in17_clock(start_ms: u64, end_ms: u64) -> MockClock {
    let mut clock = MockClock::new();
    let mut queue = std::collections::VecDeque::from([
        Duration::from_millis(start_ms),
        Duration::from_millis(end_ms),
    ]);
    clock
        .expect_now()
        .times(2)
        .returning(move || queue.pop_front().unwrap_or(Duration::MAX));
    clock
}

fn in17_burst(has_context: bool) -> MockBurst {
    let mut burst = MockBurst::new();
    burst
        .expect_has_context()
        .with(eq(cu_core::input::drag_paths::BurstCheckRequest {
            pid: IN17_PID,
            window_id: Some(IN17_WINDOW_ID),
            screenshot_id: None,
        }))
        .times(1)
        .return_const(has_context);
    burst
}

fn in17_preflight(host: &mut MockDragPathsHost) {
    host.expect_anchor_check()
        .with(eq(IN17_PID), eq(Some(IN17_WINDOW_ID)), eq(None::<String>))
        .times(1)
        .return_const(cu_core::input::drag_paths::AnchorCheck::Fresh {
            age: Duration::from_millis(100),
            window_present: true,
        });
    host.expect_has_pending_editor_write()
        .with(eq(IN17_PID), eq(Some(IN17_WINDOW_ID)))
        .times(1)
        .return_const(Some(false));
    host.expect_window_frame()
        .with(eq(IN17_PID), eq(Some(IN17_WINDOW_ID)))
        .times(1)
        .return_const(Some(IN17_WINDOW));
}

#[test]
fn in17_drag_paths_cursor_guard() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: pinned fixture `input/drag-paths-stroke.json` literals.
    let fixture = in_fixture("drag-paths-stroke")?;
    let observed = &fixture["observed"];
    let binary_strings = observed["binary_strings_verified"]
        .as_array()
        .ok_or("binary strings")?;
    let string_entry = |name: &str| -> Result<&serde_json::Value, Box<dyn std::error::Error>> {
        binary_strings
            .iter()
            .find(|entry| entry["name"].as_str() == Some(name))
            .ok_or_else(|| format!("binary string {name}").into())
    };
    assert_eq!(fixture["kind"], "static");
    assert_eq!(
        observed["preflight"]["decode_error_prefix"],
        "bad drag_paths args: "
    );
    assert_eq!(observed["preflight"]["decode_error_prefix_byte_length"], 21);
    assert_eq!(observed["preflight"]["paths_count"], "1...500");
    assert_eq!(observed["preflight"]["points_count"], "2...1024");
    assert_eq!(observed["preflight"]["path_error_prefix"], "paths[");
    assert_eq!(observed["preflight"]["path_error_suffix"], "]: ");
    assert_eq!(
        observed["preflight"]["path_error_example"],
        "paths[3]: hold_ms must be in 0...1000"
    );
    assert_eq!(
        observed["preflight"]["pending_editor_write_guard"]["on_hit_message"],
        PENDING_WRITE_WITHHELD
    );
    assert_eq!(PENDING_WRITE_WITHHELD.len(), 342);
    assert_eq!(
        observed["preflight"]["pending_editor_write_guard"]["on_hit_message_byte_length"],
        342
    );
    assert_eq!(
        observed["preflight"]["anchor_freshness"]["epsilon_seconds"]
            .as_f64()
            .ok_or("epsilon")?,
        2.0
    );
    assert_eq!(
        observed["preflight"]["anchor_freshness"]["constant_bits"],
        "0x4000000000000000"
    );
    assert_eq!(ANCHOR_FRESHNESS, Duration::from_secs(2));
    assert_eq!(observed["cursor_guard"]["default"], "on");
    assert_eq!(
        observed["cursor_guard"]["env_key"],
        CURSOR_ABORT_PROVENANCE_ENV
    );
    assert_eq!(CURSOR_ABORT_PROVENANCE_ENV.len(), 31);
    assert_eq!(CURSOR_ABORT_ENV, "ANTON_CU_DRAG_PATHS_CURSOR_ABORT");
    assert_eq!(
        observed["cursor_guard"]["button_down_refusal"],
        ERROR_BUTTON_IN_WINDOW
    );
    assert_eq!(ERROR_BUTTON_IN_WINDOW.len(), 57);
    assert_eq!(
        observed["cursor_guard"]["intrusion_reasons"]["button"]["text"],
        ERROR_BUTTON_IN_WINDOW
    );
    assert_eq!(
        observed["cursor_guard"]["intrusion_reasons"]["moved"]["text"],
        ERROR_CURSOR_INTRUSION
    );
    assert_eq!(ERROR_CURSOR_INTRUSION.len(), 46);
    let resample_seconds = observed["cursor_guard"]["resample_sleep_seconds"]
        .as_f64()
        .ok_or("resample seconds")?;
    assert!((resample_seconds - 0.1).abs() < f64::EPSILON);
    assert_eq!(
        observed["cursor_guard"]["resample_sleep_constant_bits"],
        "0x3fb999999999999a"
    );
    assert_eq!(CURSOR_RESAMPLE_DELAY, Duration::from_millis(100));
    assert_eq!(observed["cursor_guard"]["resample_rounds"], 1);
    assert_eq!(observed["cursor_guard"]["refusal_suffix"], SUFFIX_REFUSING);
    assert_eq!(SUFFIX_REFUSING.len(), 112);
    assert_eq!(observed["cursor_guard"]["refusal_suffix_byte_length"], 112);
    assert_eq!(
        observed["cursor_guard"]["no_paths_posted_suffix"],
        SUFFIX_NO_PATHS_POSTED
    );
    assert_eq!(SUFFIX_NO_PATHS_POSTED.len(), 101);
    assert_eq!(
        observed["cursor_guard"]["no_paths_posted_suffix_byte_length"],
        101
    );
    assert_eq!(
        observed["cursor_guard"]["mid_batch_abort"]["prefix"],
        MID_BATCH_PREFIX
    );
    assert_eq!(MID_BATCH_PREFIX.len(), 28);
    assert_eq!(
        observed["cursor_guard"]["mid_batch_abort"]["prefix_byte_length"],
        28
    );
    assert_eq!(
        observed["cursor_guard"]["mid_batch_abort"]["suffix"],
        MID_BATCH_SUFFIX
    );
    assert_eq!(MID_BATCH_SUFFIX.len(), 166);
    assert_eq!(
        observed["cursor_guard"]["mid_batch_abort"]["suffix_byte_length"],
        166
    );
    assert_eq!(
        observed["cursor_guard"]["mid_batch_abort"]["secondary_reason_joiner"],
        " also rejected: "
    );
    assert_eq!(
        observed["stroke_semantics"]["intermediate_waypoint_min_dwell_ms"],
        35
    );
    assert_eq!(observed["result"]["error_result_suffix"], SUFFIX_REOBSERVE);
    assert_eq!(SUFFIX_REOBSERVE.len(), 43);
    assert_eq!(observed["result"]["error_result_suffix_byte_length"], 43);
    let paths_range = string_entry("paths_range")?;
    assert_eq!(paths_range["text"], ERROR_PATHS_RANGE);
    assert_eq!(ERROR_PATHS_RANGE.len(), 32);
    assert_eq!(paths_range["byte_length"], 32);
    let points_range = string_entry("points_range")?;
    assert_eq!(points_range["text"], ERROR_POINTS_RANGE);
    assert_eq!(ERROR_POINTS_RANGE.len(), 35);
    let finite_points = string_entry("finite_points")?;
    assert_eq!(finite_points["text"], ERROR_POINT_FINITE);
    assert_eq!(ERROR_POINT_FINITE.len(), 40);
    let hold_range = string_entry("hold_ms_range")?;
    assert_eq!(hold_range["text"], ERROR_HOLD_MS_RANGE);
    assert_eq!(ERROR_HOLD_MS_RANGE.len(), 27);
    let step_range = string_entry("step_ms_range")?;
    assert_eq!(step_range["text"], ERROR_STEP_MS_RANGE);
    assert_eq!(ERROR_STEP_MS_RANGE.len(), 26);
    let steps_range = string_entry("steps_range")?;
    assert_eq!(steps_range["text"], ERROR_STEPS_RANGE);
    assert_eq!(ERROR_STEPS_RANGE.len(), 24);
    let withheld = string_entry("screenshot_withheld")?;
    assert_eq!(withheld["text"], PENDING_WRITE_WITHHELD);
    assert_eq!(withheld["byte_length"], 342);
    let refusing = string_entry("refusing_suffix")?;
    assert_eq!(refusing["text"], SUFFIX_REFUSING);
    assert_eq!(refusing["byte_length"], 112);
    let no_paths = string_entry("no_paths_posted_suffix")?;
    assert_eq!(no_paths["text"], SUFFIX_NO_PATHS_POSTED);
    assert_eq!(no_paths["byte_length"], 101);
    let mid_prefix = string_entry("mid_batch_prefix")?;
    assert_eq!(mid_prefix["text"], MID_BATCH_PREFIX);
    assert_eq!(mid_prefix["byte_length"], 28);
    let mid_suffix = string_entry("mid_batch_suffix")?;
    assert_eq!(mid_suffix["text"], MID_BATCH_SUFFIX);
    assert_eq!(mid_suffix["byte_length"], 166);
    let strokes_posted = string_entry("strokes_posted_suffix")?;
    assert_eq!(strokes_posted["text"], SUFFIX_REOBSERVE);
    assert_eq!(strokes_posted["byte_length"], 43);
    let cursor_env = string_entry("cursor_abort_env")?;
    assert_eq!(cursor_env["text"], CURSOR_ABORT_PROVENANCE_ENV);
    assert_eq!(cursor_env["byte_length"], 31);
    let button_down = string_entry("button_down")?;
    assert_eq!(button_down["text"], ERROR_BUTTON_IN_WINDOW);
    assert_eq!(button_down["byte_length"], 57);
    let cursor_moved = string_entry("cursor_moved")?;
    assert_eq!(cursor_moved["text"], ERROR_CURSOR_INTRUSION);
    assert_eq!(cursor_moved["byte_length"], 46);
    assert_eq!(
        observed["result"]["debug_log_format"],
        "drag_paths <delivered>/<total> in <ms>ms"
    );
    assert_eq!(observed["result"]["error_result_suffix"], SUFFIX_REOBSERVE);
    assert_eq!(observed["result"]["rejected_prefix"], "rejected: ");
    assert_eq!(
        observed["result"]["also_rejected_prefix"],
        " also rejected: "
    );

    // Arrange: pinned constants, env provenance and validation boundaries.
    assert_eq!(ANCHOR_FRESHNESS, Duration::from_secs(2));
    assert_eq!(CURSOR_RESAMPLE_DELAY, Duration::from_millis(100));
    assert_eq!(CURSOR_ABORT_ENV, "ANTON_CU_DRAG_PATHS_CURSOR_ABORT");
    assert_eq!(
        CURSOR_ABORT_PROVENANCE_ENV,
        "KIMI_CU_DRAG_PATHS_CURSOR_ABORT"
    );
    assert_eq!(
        refusal_message(ERROR_CURSOR_INTRUSION),
        format!("{ERROR_CURSOR_INTRUSION}{SUFFIX_REFUSING}")
    );
    assert_eq!(
        mid_batch_message(ERROR_CURSOR_INTRUSION, 0),
        format!("{ERROR_CURSOR_INTRUSION}{SUFFIX_NO_PATHS_POSTED}")
    );
    assert_eq!(
        mid_batch_message(ERROR_CURSOR_INTRUSION, 1),
        format!("{ERROR_CURSOR_INTRUSION}{MID_BATCH_PREFIX}1{MID_BATCH_SUFFIX}")
    );
    assert_eq!(
        validate_paths(&[
            in17_path(0.0),
            in17_path(0.0),
            in17_path(0.0),
            In17Path {
                hold_ms: Some(1001),
                ..in17_path(0.0)
            },
        ]),
        Err("paths[3]: hold_ms must be in 0...1000".to_owned())
    );
    assert!(cursor_guard_enabled(None, None));
    assert!(cursor_guard_enabled(None, Some("1")));
    assert!(!cursor_guard_enabled(None, Some("0")));
    assert!(!cursor_guard_enabled(Some(false), None));
    assert!(cursor_guard_enabled(Some(true), Some("0")));
    assert!(anchor_is_fresh(Duration::from_millis(1999)));
    assert!(anchor_is_fresh(Duration::from_millis(2000)));
    assert!(!anchor_is_fresh(Duration::from_millis(2001)));
    assert_eq!(
        validate_paths(&[]),
        Err("paths must contain 1...500 items".to_owned())
    );
    assert_eq!(validate_paths(&vec![in17_path(0.0); 500]), Ok(()));
    assert_eq!(
        validate_paths(&vec![in17_path(0.0); 501]),
        Err("paths must contain 1...500 items".to_owned())
    );
    let one_point = In17Path {
        points: vec![[1.0, 2.0]],
        ..in17_path(0.0)
    };
    assert_eq!(
        validate_paths(&[one_point]),
        Err("paths[0]: points must contain 2...1024 points".to_owned())
    );
    let infinite = In17Path {
        points: vec![[f64::NAN, 1.0], [2.0, 3.0]],
        ..in17_path(0.0)
    };
    assert_eq!(
        validate_paths(&[in17_path(0.0), infinite]),
        Err("paths[1]: every point must be a finite [x, y] pair".to_owned())
    );
    let bad_hold = In17Path {
        hold_ms: Some(1001),
        ..in17_path(0.0)
    };
    assert_eq!(
        validate_paths(&[in17_path(0.0), bad_hold]),
        Err("paths[1]: hold_ms must be in 0...1000".to_owned())
    );
    let bad_step = In17Path {
        step_ms: Some(101),
        ..in17_path(0.0)
    };
    assert_eq!(
        validate_paths(&[bad_step]),
        Err("paths[0]: step_ms must be in 0...100".to_owned())
    );
    let bad_steps = In17Path {
        steps: Some(0),
        ..in17_path(0.0)
    };
    assert_eq!(
        validate_paths(&[bad_steps]),
        Err("paths[0]: steps must be in 1...500".to_owned())
    );
    let bounded = In17Path {
        hold_ms: Some(1000),
        points: vec![[1.0, 2.0], [3.0, 4.0]],
        step_ms: Some(100),
        steps: Some(500),
    };
    assert_eq!(validate_paths(&[bounded]), Ok(()));
    assert!(point_in_window(
        In17Point { x: 100.0, y: 200.0 },
        &IN17_WINDOW
    ));
    assert!(!point_in_window(
        In17Point { x: 500.0, y: 200.0 },
        &IN17_WINDOW
    ));

    // Arrange: guard on by default; clear samples proceed with activation and
    // the delivered/total/ms result fold.
    let cancel_ok = Cancellation::new();
    let clock_ok = in17_clock(1000, 1042);
    let mut ok_host = MockDragPathsHost::new();
    ok_host
        .expect_env_value()
        .with(eq(CURSOR_ABORT_ENV))
        .times(1)
        .return_const(None);
    ok_host
        .expect_permissions_granted()
        .times(1)
        .return_const(true);
    in17_preflight(&mut ok_host);
    ok_host
        .expect_cursor_sample()
        .times(3)
        .return_const(Some(in17_clear_sample()));
    ok_host
        .expect_sleep()
        .with(eq(CURSOR_RESAMPLE_DELAY))
        .times(1)
        .return_const(());
    ok_host
        .expect_begin_activation()
        .with(eq(IN17_PID))
        .times(1)
        .return_const(true);
    ok_host
        .expect_deliver_stroke()
        .with(eq(IN17_PID), eq(in17_path(100.0)))
        .times(1)
        .return_const(Ok(()));
    ok_host
        .expect_deliver_stroke()
        .with(eq(IN17_PID), eq(in17_path(200.0)))
        .times(1)
        .return_const(Ok(()));
    ok_host
        .expect_end_activation()
        .with(eq(IN17_PID), eq(true))
        .times(1)
        .return_const(());
    let burst_ok = in17_burst(false);

    // Act
    let delivered = drag_paths(
        &in17_request(None),
        &ok_host,
        &burst_ok,
        &in17_control(&cancel_ok, &clock_ok),
    );

    // Assert: top-level ok and delivered/total/ms/cursor_in_window.
    assert!(delivered.ok);
    assert_eq!(delivered.error, None);
    assert_eq!(delivered.results, Some(vec![true, true]));
    assert_eq!(delivered.delivered, Some(2));
    assert_eq!(delivered.total, Some(2));
    assert_eq!(delivered.ms, Some(42));
    assert_eq!(delivered.cursor_in_window, Some(false));

    // Arrange: a real button down inside the window refuses immediately with
    // no dwell and nothing posted.
    let cancel_button = Cancellation::new();
    let clock_button = in17_clock(2000, 2005);
    let mut button_host = MockDragPathsHost::new();
    button_host.expect_env_value().times(0);
    button_host
        .expect_permissions_granted()
        .times(1)
        .return_const(true);
    in17_preflight(&mut button_host);
    button_host
        .expect_cursor_sample()
        .times(1)
        .return_const(Some(CursorSample {
            point: IN17_INSIDE,
            buttons: 1,
        }));
    button_host.expect_sleep().times(0);
    button_host.expect_begin_activation().times(0);
    button_host.expect_deliver_stroke().times(0);
    let burst_button = in17_burst(false);

    // Act
    let refused_button = drag_paths(
        &in17_request(Some(true)),
        &button_host,
        &burst_button,
        &in17_control(&cancel_button, &clock_button),
    );

    // Assert
    assert!(!refused_button.ok);
    assert_eq!(
        refused_button.error.as_deref(),
        Some(format!("{ERROR_BUTTON_IN_WINDOW}{SUFFIX_REFUSING}").as_str())
    );
    assert_eq!(refused_button.results, Some(vec![false, false]));
    assert_eq!(refused_button.delivered, Some(0));
    assert_eq!(refused_button.total, Some(2));
    assert_eq!(refused_button.ms, Some(5));
    assert_eq!(refused_button.cursor_in_window, Some(true));

    // Arrange: cursor intrusion during the 0.1 s dwell refuses the batch.
    let cancel_dwell = Cancellation::new();
    let clock_dwell = in17_clock(3000, 3100);
    let mut dwell_host = MockDragPathsHost::new();
    dwell_host.expect_env_value().times(0);
    dwell_host
        .expect_permissions_granted()
        .times(1)
        .return_const(true);
    in17_preflight(&mut dwell_host);
    dwell_host
        .expect_cursor_sample()
        .times(2)
        .returning(in17_samples(vec![
            Some(in17_clear_sample()),
            Some(CursorSample {
                point: IN17_INSIDE,
                buttons: 0,
            }),
        ]));
    dwell_host
        .expect_sleep()
        .with(eq(CURSOR_RESAMPLE_DELAY))
        .times(1)
        .return_const(());
    dwell_host.expect_begin_activation().times(0);
    dwell_host.expect_deliver_stroke().times(0);
    let burst_dwell = in17_burst(false);

    // Act
    let refused_dwell = drag_paths(
        &in17_request(Some(true)),
        &dwell_host,
        &burst_dwell,
        &in17_control(&cancel_dwell, &clock_dwell),
    );

    // Assert
    assert!(!refused_dwell.ok);
    assert_eq!(
        refused_dwell.error.as_deref(),
        Some(format!("{ERROR_CURSOR_INTRUSION}{SUFFIX_REFUSING}").as_str())
    );
    assert_eq!(refused_dwell.delivered, Some(0));
    assert_eq!(refused_dwell.cursor_in_window, Some(true));

    // Arrange: abort_if_cursor_in_window=false disables the guard per call.
    let cancel_off = Cancellation::new();
    let clock_off = in17_clock(4000, 4001);
    let mut off_host = MockDragPathsHost::new();
    off_host.expect_env_value().times(0);
    off_host
        .expect_permissions_granted()
        .times(1)
        .return_const(true);
    in17_preflight(&mut off_host);
    off_host.expect_cursor_sample().times(0);
    off_host.expect_sleep().times(0);
    off_host
        .expect_begin_activation()
        .with(eq(IN17_PID))
        .times(1)
        .return_const(true);
    off_host
        .expect_deliver_stroke()
        .with(eq(IN17_PID), eq(in17_path(100.0)))
        .times(1)
        .return_const(Ok(()));
    off_host
        .expect_deliver_stroke()
        .with(eq(IN17_PID), eq(in17_path(200.0)))
        .times(1)
        .return_const(Ok(()));
    off_host
        .expect_end_activation()
        .with(eq(IN17_PID), eq(true))
        .times(1)
        .return_const(());
    let burst_off = in17_burst(false);

    // Act
    let off = drag_paths(
        &in17_request(Some(false)),
        &off_host,
        &burst_off,
        &in17_control(&cancel_off, &clock_off),
    );

    // Assert
    assert!(off.ok);
    assert_eq!(off.cursor_in_window, None);

    // Arrange: ANTON_CU_DRAG_PATHS_CURSOR_ABORT=0 disables the default guard.
    let cancel_env = Cancellation::new();
    let clock_env = in17_clock(5000, 5001);
    let mut env_host = MockDragPathsHost::new();
    env_host
        .expect_env_value()
        .with(eq(CURSOR_ABORT_ENV))
        .times(1)
        .return_const(Some("0".to_owned()));
    env_host
        .expect_permissions_granted()
        .times(1)
        .return_const(true);
    in17_preflight(&mut env_host);
    env_host.expect_cursor_sample().times(0);
    env_host.expect_sleep().times(0);
    env_host
        .expect_begin_activation()
        .times(1)
        .return_const(true);
    env_host
        .expect_deliver_stroke()
        .times(2)
        .return_const(Ok(()));
    env_host.expect_end_activation().times(1).return_const(());
    let burst_env = in17_burst(false);

    // Act
    let env_off = drag_paths(
        &in17_request(None),
        &env_host,
        &burst_env,
        &in17_control(&cancel_env, &clock_env),
    );

    // Assert
    assert!(env_off.ok);
    assert_eq!(env_off.cursor_in_window, None);

    // Arrange: mid-batch abort stops the remaining strokes and does not roll
    // back the delivered stroke.
    let cancel_mid = Cancellation::new();
    let clock_mid = in17_clock(6000, 6020);
    let mut mid_host = MockDragPathsHost::new();
    mid_host
        .expect_env_value()
        .with(eq(CURSOR_ABORT_ENV))
        .times(1)
        .return_const(None);
    mid_host
        .expect_permissions_granted()
        .times(1)
        .return_const(true);
    mid_host.expect_anchor_check().times(1).return_const(
        cu_core::input::drag_paths::AnchorCheck::Fresh {
            age: Duration::ZERO,
            window_present: true,
        },
    );
    mid_host
        .expect_has_pending_editor_write()
        .times(1)
        .return_const(Some(false));
    mid_host
        .expect_window_frame()
        .times(1)
        .return_const(Some(IN17_WINDOW));
    mid_host
        .expect_cursor_sample()
        .times(3)
        .returning(in17_samples(vec![
            Some(in17_clear_sample()),
            Some(in17_clear_sample()),
            Some(CursorSample {
                point: IN17_INSIDE,
                buttons: 0,
            }),
        ]));
    mid_host
        .expect_sleep()
        .with(eq(CURSOR_RESAMPLE_DELAY))
        .times(1)
        .return_const(());
    mid_host
        .expect_begin_activation()
        .times(1)
        .return_const(true);
    mid_host
        .expect_deliver_stroke()
        .with(eq(IN17_PID), eq(in17_path(100.0)))
        .times(1)
        .return_const(Ok(()));
    mid_host
        .expect_deliver_stroke()
        .with(eq(IN17_PID), eq(in17_path(200.0)))
        .times(0);
    mid_host
        .expect_end_activation()
        .with(eq(IN17_PID), eq(true))
        .times(1)
        .return_const(());
    let burst_mid = in17_burst(false);
    let mut mid_request = in17_request(None);
    mid_request.paths = vec![in17_path(100.0), in17_path(200.0), in17_path(300.0)];

    // Act
    let aborted = drag_paths(
        &mid_request,
        &mid_host,
        &burst_mid,
        &in17_control(&cancel_mid, &clock_mid),
    );

    // Assert: the delivered stroke stays true; the remaining two are false.
    assert!(!aborted.ok);
    assert_eq!(aborted.results, Some(vec![true, false, false]));
    assert_eq!(aborted.delivered, Some(1));
    assert_eq!(aborted.total, Some(3));
    assert_eq!(aborted.ms, Some(20));
    assert_eq!(aborted.cursor_in_window, Some(true));
    assert_eq!(
        aborted.error.as_deref(),
        Some(format!("{ERROR_CURSOR_INTRUSION}{MID_BATCH_PREFIX}1{MID_BATCH_SUFFIX}").as_str())
    );

    // Arrange: stale anchor beyond 2.0 s clears the anchor and refuses.
    let cancel_stale = Cancellation::new();
    let clock_stale = in05_clock();
    let mut stale_host = MockDragPathsHost::new();
    stale_host.expect_env_value().times(0);
    stale_host
        .expect_permissions_granted()
        .times(1)
        .return_const(true);
    stale_host
        .expect_anchor_check()
        .with(eq(IN17_PID), eq(Some(IN17_WINDOW_ID)), eq(None::<String>))
        .times(1)
        .return_const(cu_core::input::drag_paths::AnchorCheck::Fresh {
            age: Duration::from_millis(2001),
            window_present: true,
        });
    stale_host
        .expect_clear_anchor()
        .with(eq(IN17_PID), eq(Some(IN17_WINDOW_ID)))
        .times(1)
        .return_const(Ok(()));
    stale_host.expect_has_pending_editor_write().times(0);
    let burst_stale = in17_burst(false);

    // Act
    let stale = drag_paths(
        &in17_request(None),
        &stale_host,
        &burst_stale,
        &in17_control(&cancel_stale, &clock_stale),
    );

    // Assert
    assert!(!stale.ok);
    assert_eq!(
        stale.error.as_deref(),
        Some("window_id 9 moved or resized since its screenshot — call get_app_state again")
    );
    assert_eq!(stale.results, Some(vec![false, false]));
    assert_eq!(stale.ms, Some(0));

    // Arrange: pending editor write refusal carries the exact 342-byte text.
    let cancel_pending = Cancellation::new();
    let clock_pending = in05_clock();
    let mut pending_host = MockDragPathsHost::new();
    pending_host
        .expect_permissions_granted()
        .times(1)
        .return_const(true);
    pending_host.expect_anchor_check().times(1).return_const(
        cu_core::input::drag_paths::AnchorCheck::Fresh {
            age: Duration::ZERO,
            window_present: true,
        },
    );
    pending_host
        .expect_has_pending_editor_write()
        .with(eq(IN17_PID), eq(Some(IN17_WINDOW_ID)))
        .times(1)
        .return_const(Some(true));
    pending_host.expect_window_frame().times(0);
    let burst_pending = in17_burst(false);

    // Act
    let pending = drag_paths(
        &in17_request(None),
        &pending_host,
        &burst_pending,
        &in17_control(&cancel_pending, &clock_pending),
    );

    // Assert
    assert_eq!(PENDING_WRITE_WITHHELD.len(), 342);
    assert!(!pending.ok);
    assert_eq!(pending.error.as_deref(), Some(PENDING_WRITE_WITHHELD));
    assert_eq!(pending.results, Some(vec![false, false]));
    assert_eq!(pending.delivered, Some(0));

    // Arrange: no burst context and permission missing refuses; burst context
    // permits the same call.
    let cancel_perm = Cancellation::new();
    let clock_perm = in05_clock();
    let mut perm_host = MockDragPathsHost::new();
    perm_host
        .expect_permissions_granted()
        .times(1)
        .return_const(false);
    perm_host.expect_anchor_check().times(0);
    let burst_perm = in17_burst(false);

    // Act
    let denied = drag_paths(
        &in17_request(None),
        &perm_host,
        &burst_perm,
        &in17_control(&cancel_perm, &clock_perm),
    );

    // Assert
    assert!(!denied.ok);
    assert_eq!(denied.error.as_deref(), Some(ERROR_PERMISSION_DENIED));
    assert_eq!(denied.ms, Some(0));

    // Arrange: cancelled request posts nothing.
    let cancel_flag = Cancellation::new();
    cancel_flag.cancel();
    let clock_cancelled = in05_clock();
    let cancelled_host = MockDragPathsHost::new();
    let burst_cancelled = MockBurst::new();

    // Act
    let cancelled = drag_paths(
        &in17_request(None),
        &cancelled_host,
        &burst_cancelled,
        &in17_control(&cancel_flag, &clock_cancelled),
    );

    // Assert
    assert!(!cancelled.ok);
    assert_eq!(cancelled.error.as_deref(), Some(ERROR_CANCELLED));
    assert_eq!(cancelled.results, Some(vec![false, false]));

    // Arrange: an expired deadline reports deadline_exceeded.
    let cancel_deadline = Cancellation::new();
    let mut clock_deadline = MockClock::new();
    clock_deadline
        .expect_now()
        .times(1)
        .return_const(Duration::from_secs(10));
    let deadline_host = MockDragPathsHost::new();
    let burst_deadline = MockBurst::new();
    let deadline_control = DragPathsControl {
        cancel: &cancel_deadline,
        clock: &clock_deadline,
        deadline: Some(Duration::from_secs(10)),
    };

    // Act
    let expired = drag_paths(
        &in17_request(None),
        &deadline_host,
        &burst_deadline,
        &deadline_control,
    );

    // Assert
    assert!(!expired.ok);
    assert_eq!(expired.error.as_deref(), Some(ERROR_DEADLINE_EXCEEDED));

    // Arrange: a failed stroke is false and partial delivery reports the count.
    let cancel_partial = Cancellation::new();
    let clock_partial = in17_clock(7000, 7010);
    let mut partial_host = MockDragPathsHost::new();
    partial_host
        .expect_env_value()
        .with(eq(CURSOR_ABORT_ENV))
        .times(1)
        .return_const(None);
    partial_host
        .expect_permissions_granted()
        .times(1)
        .return_const(true);
    in17_preflight(&mut partial_host);
    partial_host
        .expect_cursor_sample()
        .times(3)
        .return_const(Some(in17_clear_sample()));
    partial_host.expect_sleep().times(1).return_const(());
    partial_host
        .expect_begin_activation()
        .times(1)
        .return_const(true);
    partial_host
        .expect_deliver_stroke()
        .with(eq(IN17_PID), eq(in17_path(100.0)))
        .times(1)
        .return_const(Ok(()));
    partial_host
        .expect_deliver_stroke()
        .with(eq(IN17_PID), eq(in17_path(200.0)))
        .times(1)
        .return_const(Err(PlatformError::Unavailable));
    partial_host
        .expect_end_activation()
        .with(eq(IN17_PID), eq(true))
        .times(1)
        .return_const(());
    let burst_partial = in17_burst(false);

    // Act
    let partial = drag_paths(
        &in17_request(None),
        &partial_host,
        &burst_partial,
        &in17_control(&cancel_partial, &clock_partial),
    );

    // Assert
    assert!(!partial.ok);
    assert_eq!(partial.results, Some(vec![true, false]));
    assert_eq!(partial.delivered, Some(1));
    assert_eq!(partial.total, Some(2));
    assert_eq!(
        partial.error.as_deref(),
        Some(format!("1/2{SUFFIX_REOBSERVE}").as_str())
    );
    assert_eq!(
        cu_core::input::burst::decide(
            &cu_core::input::burst::BurstContextPolicy::default(),
            None,
            &cu_core::input::burst::BurstContextKey {
                pid: IN17_PID,
                window_id: i64::from(IN17_WINDOW_ID),
                observation_context: String::new(),
            },
            Duration::from_millis(100),
            false,
            0,
            cu_core::input::burst::FrameProbe::Live(IN17_WINDOW),
        ),
        cu_core::input::burst::BurstDecision::NoContext
    );
    Ok(())
}

mod context_menu_spy {
    use std::time::Duration;

    use cu_core::error::ToolFailure;
    use cu_core::input::context_menu::{ContextMenuHost, CursorPoint, ProcessIdentity, TapSource};

    mockall::mock! {
        pub Clock {}
        impl cu_core::clock::Clock for Clock {
            fn now(&self) -> Duration;
        }
    }

    mockall::mock! {
        pub Host {}
        impl ContextMenuHost for Host {
            fn spi_available(&self) -> bool;
            fn running_identity(&self, pid: i32) -> Option<ProcessIdentity>;
            fn frontmost_identity(&self) -> Option<ProcessIdentity>;
            fn focused_window_id(&self, pid: i32) -> Option<u32>;
            fn cursor_position(&self) -> Option<CursorPoint>;
            fn any_mouse_button_down(&self) -> bool;
            fn window_owner(&self, window_id: u32) -> Option<i32>;
            fn on_screen_order(&self) -> Vec<u32>;
            fn click_counters(&self) -> [u32; 3];
        }
    }

    mockall::mock! {
        pub Tap {}
        impl TapSource for Tap {
            fn install(&self, pid: i32) -> Result<(), ToolFailure>;
            fn uninstall(&self);
            fn accepted_token(&self) -> Option<u32>;
        }
    }
}

use context_menu_spy as in21_spy;
use cu_core::error::ToolFailure;
use cu_core::input::context_menu::{
    CURSOR_MOVEMENT_THRESHOLD, ContextMenuRecovery, ContextMenuStateMachine,
    CursorPoint as In21Cursor, MESSAGE_DEADLINE_EXCEEDED, MESSAGE_GUARD_CHANGED,
    MESSAGE_MISSING_INITIAL_IDENTITY, ProcessIdentity as In21Identity, RECOVERY_DEADLINE,
};

const IN21_PID: i32 = 4242;
const IN21_FRONT_PID: i32 = 5151;
const IN21_WINDOW_ID: u32 = 9;
const IN21_FRONT_WINDOW_ID: u32 = 12;
const IN21_CLICKS: [u32; 3] = [1, 2, 3];

fn in21_identity(pid: i32, launch_date: u64) -> In21Identity {
    In21Identity { pid, launch_date }
}

fn in21_cursor(x: f64, y: f64) -> In21Cursor {
    In21Cursor { x, y }
}

fn in21_clock() -> in21_spy::MockClock {
    let mut clock = in21_spy::MockClock::new();
    clock
        .expect_now()
        .times(1)
        .return_const(Duration::from_millis(1000));
    clock
}

#[test]
fn in21_context_menu_recovery() {
    // Arrange: the contractual deadline, maintenance tick and guard threshold.
    assert_eq!(RECOVERY_DEADLINE, Duration::from_millis(2500));
    assert_eq!(MAINTAIN_INTERVAL, Duration::from_millis(20));
    assert_eq!(CURSOR_MOVEMENT_THRESHOLD, 1.0);
    assert_eq!(
        MESSAGE_MISSING_INITIAL_IDENTITY,
        "menu-recovery missing initial identity/focus"
    );
    assert_eq!(MESSAGE_MISSING_INITIAL_IDENTITY.len(), 44);

    // Arrange: a full arm, start, healthy tick and the 2.5 s deadline abort.
    let mut host = in21_spy::MockHost::new();
    host.expect_spi_available().times(1).return_const(true);
    host.expect_running_identity()
        .with(eq(IN21_PID))
        .times(2)
        .return_const(Some(in21_identity(IN21_PID, 100)));
    host.expect_frontmost_identity()
        .times(2)
        .return_const(Some(in21_identity(IN21_FRONT_PID, 200)));
    host.expect_focused_window_id()
        .with(eq(IN21_FRONT_PID))
        .times(1)
        .return_const(Some(IN21_FRONT_WINDOW_ID));
    host.expect_cursor_position()
        .times(2)
        .return_const(Some(in21_cursor(10.0, 20.0)));
    host.expect_any_mouse_button_down()
        .times(2)
        .return_const(false);
    host.expect_window_owner()
        .with(eq(IN21_WINDOW_ID))
        .times(2)
        .return_const(Some(IN21_PID));
    host.expect_on_screen_order()
        .times(1)
        .return_const(vec![IN21_FRONT_WINDOW_ID, IN21_WINDOW_ID]);
    host.expect_click_counters()
        .times(2)
        .return_const(IN21_CLICKS);
    let mut tap = in21_spy::MockTap::new();
    tap.expect_install()
        .with(eq(IN21_PID))
        .times(1)
        .returning(|_| Ok(()));
    tap.expect_uninstall().times(1).return_const(());
    let machine = ContextMenuStateMachine::new(in21_clock(), host, tap);

    // Act
    let armed = machine.arm(IN21_PID, IN21_WINDOW_ID, ContextMenuOwner::default());
    let started = machine.start();
    let before_deadline = machine.maintain(Duration::from_millis(3499));
    let at_deadline = machine.maintain(Duration::from_millis(3500));
    let stopped_again = machine.stop();

    // Assert
    assert_eq!(armed, Ok(()));
    assert_eq!(started, Ok(()));
    assert_eq!(before_deadline, Ok(()));
    assert_eq!(
        at_deadline,
        Err(ToolFailure::preflight(MESSAGE_DEADLINE_EXCEEDED))
    );
    assert_eq!(stopped_again, Ok(()));

    // Arrange: a 1.0 pt cursor move aborts the recovery.
    let mut host = in21_spy::MockHost::new();
    host.expect_spi_available().times(1).return_const(true);
    host.expect_running_identity()
        .with(eq(IN21_PID))
        .times(2)
        .return_const(Some(in21_identity(IN21_PID, 100)));
    host.expect_frontmost_identity()
        .times(2)
        .return_const(Some(in21_identity(IN21_FRONT_PID, 200)));
    host.expect_focused_window_id()
        .with(eq(IN21_FRONT_PID))
        .times(1)
        .return_const(Some(IN21_FRONT_WINDOW_ID));
    let mut cursors =
        std::collections::VecDeque::from([in21_cursor(10.0, 20.0), in21_cursor(11.0, 20.0)]);
    host.expect_cursor_position()
        .times(2)
        .returning(move || cursors.pop_front());
    host.expect_any_mouse_button_down()
        .times(1)
        .return_const(false);
    host.expect_window_owner()
        .with(eq(IN21_WINDOW_ID))
        .times(2)
        .return_const(Some(IN21_PID));
    host.expect_on_screen_order()
        .times(1)
        .return_const(vec![IN21_FRONT_WINDOW_ID, IN21_WINDOW_ID]);
    host.expect_click_counters()
        .times(1)
        .return_const(IN21_CLICKS);
    let mut tap = in21_spy::MockTap::new();
    tap.expect_install()
        .with(eq(IN21_PID))
        .times(1)
        .returning(|_| Ok(()));
    tap.expect_uninstall().times(1).return_const(());
    let machine = ContextMenuStateMachine::new(in21_clock(), host, tap);

    // Act
    let armed = machine.arm(IN21_PID, IN21_WINDOW_ID, ContextMenuOwner::default());
    let started = machine.start();
    let moved = machine.maintain(Duration::from_millis(1500));
    let stopped = machine.stop();

    // Assert
    assert_eq!(armed, Ok(()));
    assert_eq!(started, Ok(()));
    assert_eq!(moved, Err(ToolFailure::preflight(MESSAGE_GUARD_CHANGED)));
    assert_eq!(stopped, Ok(()));

    // Arrange: a held mouse button aborts the recovery.
    let mut host = in21_spy::MockHost::new();
    host.expect_spi_available().times(1).return_const(true);
    host.expect_running_identity()
        .with(eq(IN21_PID))
        .times(2)
        .return_const(Some(in21_identity(IN21_PID, 100)));
    host.expect_frontmost_identity()
        .times(2)
        .return_const(Some(in21_identity(IN21_FRONT_PID, 200)));
    host.expect_focused_window_id()
        .with(eq(IN21_FRONT_PID))
        .times(1)
        .return_const(Some(IN21_FRONT_WINDOW_ID));
    host.expect_cursor_position()
        .times(2)
        .return_const(Some(in21_cursor(10.0, 20.0)));
    let mut buttons = std::collections::VecDeque::from([false, true]);
    host.expect_any_mouse_button_down()
        .times(2)
        .returning(move || buttons.pop_front().unwrap_or(false));
    host.expect_window_owner()
        .with(eq(IN21_WINDOW_ID))
        .times(2)
        .return_const(Some(IN21_PID));
    host.expect_on_screen_order()
        .times(1)
        .return_const(vec![IN21_FRONT_WINDOW_ID, IN21_WINDOW_ID]);
    host.expect_click_counters()
        .times(1)
        .return_const(IN21_CLICKS);
    let mut tap = in21_spy::MockTap::new();
    tap.expect_install()
        .with(eq(IN21_PID))
        .times(1)
        .returning(|_| Ok(()));
    tap.expect_uninstall().times(1).return_const(());
    let machine = ContextMenuStateMachine::new(in21_clock(), host, tap);

    // Act
    let armed = machine.arm(IN21_PID, IN21_WINDOW_ID, ContextMenuOwner::default());
    let started = machine.start();
    let pressed = machine.maintain(Duration::from_millis(1500));

    // Assert
    assert_eq!(armed, Ok(()));
    assert_eq!(started, Ok(()));
    assert_eq!(pressed, Err(ToolFailure::preflight(MESSAGE_GUARD_CHANGED)));

    // Arrange: a changed target launch date aborts the recovery.
    let mut host = in21_spy::MockHost::new();
    host.expect_spi_available().times(1).return_const(true);
    let mut identities = std::collections::VecDeque::from([
        in21_identity(IN21_PID, 100),
        in21_identity(IN21_PID, 101),
    ]);
    host.expect_running_identity()
        .with(eq(IN21_PID))
        .times(2)
        .returning(move |_| identities.pop_front());
    host.expect_frontmost_identity()
        .times(1)
        .return_const(Some(in21_identity(IN21_FRONT_PID, 200)));
    host.expect_focused_window_id()
        .with(eq(IN21_FRONT_PID))
        .times(1)
        .return_const(Some(IN21_FRONT_WINDOW_ID));
    host.expect_cursor_position()
        .times(1)
        .return_const(Some(in21_cursor(10.0, 20.0)));
    host.expect_any_mouse_button_down()
        .times(1)
        .return_const(false);
    host.expect_window_owner()
        .with(eq(IN21_WINDOW_ID))
        .times(1)
        .return_const(Some(IN21_PID));
    host.expect_on_screen_order()
        .times(1)
        .return_const(vec![IN21_FRONT_WINDOW_ID, IN21_WINDOW_ID]);
    host.expect_click_counters()
        .times(1)
        .return_const(IN21_CLICKS);
    let mut tap = in21_spy::MockTap::new();
    tap.expect_install()
        .with(eq(IN21_PID))
        .times(1)
        .returning(|_| Ok(()));
    tap.expect_uninstall().times(1).return_const(());
    let machine = ContextMenuStateMachine::new(in21_clock(), host, tap);

    // Act
    let armed = machine.arm(IN21_PID, IN21_WINDOW_ID, ContextMenuOwner::default());
    let started = machine.start();
    let relaunched = machine.maintain(Duration::from_millis(1500));

    // Assert
    assert_eq!(armed, Ok(()));
    assert_eq!(started, Ok(()));
    assert_eq!(
        relaunched,
        Err(ToolFailure::preflight(MESSAGE_GUARD_CHANGED))
    );

    // Arrange: an uninstalled tap refuses start and stop stays idempotent.
    let mut host = in21_spy::MockHost::new();
    host.expect_spi_available().times(1).return_const(true);
    host.expect_running_identity()
        .with(eq(IN21_PID))
        .times(1)
        .return_const(Some(in21_identity(IN21_PID, 100)));
    host.expect_frontmost_identity()
        .times(1)
        .return_const(Some(in21_identity(IN21_FRONT_PID, 200)));
    host.expect_focused_window_id()
        .with(eq(IN21_FRONT_PID))
        .times(1)
        .return_const(Some(IN21_FRONT_WINDOW_ID));
    host.expect_cursor_position()
        .times(1)
        .return_const(Some(in21_cursor(10.0, 20.0)));
    host.expect_any_mouse_button_down()
        .times(1)
        .return_const(false);
    host.expect_window_owner()
        .with(eq(IN21_WINDOW_ID))
        .times(1)
        .return_const(Some(IN21_PID));
    host.expect_on_screen_order()
        .times(1)
        .return_const(vec![IN21_FRONT_WINDOW_ID, IN21_WINDOW_ID]);
    host.expect_click_counters()
        .times(1)
        .return_const(IN21_CLICKS);
    let mut tap = in21_spy::MockTap::new();
    tap.expect_install()
        .with(eq(IN21_PID))
        .times(1)
        .returning(|_| Err(ToolFailure::preflight("tap refused")));
    tap.expect_uninstall().times(0);
    let machine = ContextMenuStateMachine::new(in21_clock(), host, tap);

    // Act
    let armed = machine.arm(IN21_PID, IN21_WINDOW_ID, ContextMenuOwner::default());
    let refused = machine.start();
    let stopped = machine.stop();
    let stopped_again = machine.stop();

    // Assert
    assert_eq!(armed, Ok(()));
    assert_eq!(refused, Err(ToolFailure::preflight("tap refused")));
    assert_eq!(stopped, Ok(()));
    assert_eq!(stopped_again, Ok(()));

    // Arrange: stop on a started recovery uninstalls once and stays idempotent.
    let mut host = in21_spy::MockHost::new();
    host.expect_spi_available().times(1).return_const(true);
    host.expect_running_identity()
        .with(eq(IN21_PID))
        .times(1)
        .return_const(Some(in21_identity(IN21_PID, 100)));
    host.expect_frontmost_identity()
        .times(1)
        .return_const(Some(in21_identity(IN21_FRONT_PID, 200)));
    host.expect_focused_window_id()
        .with(eq(IN21_FRONT_PID))
        .times(1)
        .return_const(Some(IN21_FRONT_WINDOW_ID));
    host.expect_cursor_position()
        .times(1)
        .return_const(Some(in21_cursor(10.0, 20.0)));
    host.expect_any_mouse_button_down()
        .times(1)
        .return_const(false);
    host.expect_window_owner()
        .with(eq(IN21_WINDOW_ID))
        .times(1)
        .return_const(Some(IN21_PID));
    host.expect_on_screen_order()
        .times(1)
        .return_const(vec![IN21_FRONT_WINDOW_ID, IN21_WINDOW_ID]);
    host.expect_click_counters()
        .times(1)
        .return_const(IN21_CLICKS);
    let mut tap = in21_spy::MockTap::new();
    tap.expect_install()
        .with(eq(IN21_PID))
        .times(1)
        .returning(|_| Ok(()));
    tap.expect_uninstall().times(1).return_const(());
    let machine = ContextMenuStateMachine::new(in21_clock(), host, tap);

    // Act
    let armed = machine.arm(IN21_PID, IN21_WINDOW_ID, ContextMenuOwner::default());
    let started = machine.start();
    let first_stop = machine.stop();
    let second_stop = machine.stop();
    let after_stop = machine.maintain(Duration::from_millis(1100));

    // Assert
    assert_eq!(armed, Ok(()));
    assert_eq!(started, Ok(()));
    assert_eq!(first_stop, Ok(()));
    assert_eq!(second_stop, Ok(()));
    assert_eq!(after_stop, Ok(()));

    // Arrange: a missing SkyLight SPI refuses the arm.
    let mut host = in21_spy::MockHost::new();
    host.expect_spi_available().times(1).return_const(false);
    let mut tap = in21_spy::MockTap::new();
    tap.expect_install().times(0);
    tap.expect_uninstall().times(0);
    let machine = ContextMenuStateMachine::new(in21_clock(), host, tap);

    // Act
    let refused = machine.arm(IN21_PID, IN21_WINDOW_ID, ContextMenuOwner::default());

    // Assert
    assert_eq!(
        refused,
        Err(ToolFailure::preflight(MESSAGE_MISSING_INITIAL_IDENTITY))
    );

    // Arrange: a window order missing the target reports the exact indexes.
    let mut host = in21_spy::MockHost::new();
    host.expect_spi_available().times(1).return_const(true);
    host.expect_running_identity()
        .with(eq(IN21_PID))
        .times(1)
        .return_const(Some(in21_identity(IN21_PID, 100)));
    host.expect_frontmost_identity()
        .times(1)
        .return_const(Some(in21_identity(IN21_FRONT_PID, 200)));
    host.expect_focused_window_id()
        .with(eq(IN21_FRONT_PID))
        .times(1)
        .return_const(Some(IN21_FRONT_WINDOW_ID));
    host.expect_cursor_position()
        .times(1)
        .return_const(Some(in21_cursor(10.0, 20.0)));
    host.expect_any_mouse_button_down()
        .times(1)
        .return_const(false);
    host.expect_window_owner()
        .with(eq(IN21_WINDOW_ID))
        .times(1)
        .return_const(Some(IN21_PID));
    host.expect_on_screen_order()
        .times(1)
        .return_const(vec![IN21_FRONT_WINDOW_ID]);
    let mut tap = in21_spy::MockTap::new();
    tap.expect_install().times(0);
    tap.expect_uninstall().times(0);
    let machine = ContextMenuStateMachine::new(in21_clock(), host, tap);

    // Act
    let refused = machine.arm(IN21_PID, IN21_WINDOW_ID, ContextMenuOwner::default());

    // Assert
    assert_eq!(
        refused,
        Err(ToolFailure::preflight(
            "menu-recovery initial order target=-1 front=0"
        ))
    );
}

#[test]
fn in23_burst_verify_after() -> Result<(), Box<dyn std::error::Error>> {
    use cu_core::input::burst::{
        BurstContextKey, BurstContextPolicy, BurstContextSnapshot, BurstDecision, FrameProbe,
        INVALIDATE_MASK, SKIP_MASK, apply_decision, decide, verify_after,
    };
    use cu_core::platform::WindowBounds;

    // Arrange
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/kimicu-0.7.10/input/burst-tag3.json"
    );
    let fixture: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let observed = &fixture["observed"];
    let frame = WindowBounds {
        x: 100.0,
        y: 200.0,
        width: 400.0,
        height: 300.0,
    };
    let key = BurstContextKey {
        pid: 42,
        window_id: 9,
        observation_context: "ctx-1".to_owned(),
    };
    let snapshot = BurstContextSnapshot {
        pid: 42,
        window_id: 9,
        observation_context: "ctx-1".to_owned(),
        refreshed_at: Duration::from_millis(1_000),
        anchor_generation: 7,
        frame,
    };
    let policy = BurstContextPolicy::new(2000);
    let now = Duration::from_millis(1_500);
    let mut cache = Some(snapshot.clone());

    // Act
    let decision = verify_after(
        &policy,
        cache.as_ref(),
        &key,
        now,
        7,
        FrameProbe::Live(frame),
    );
    let applied = apply_decision(&mut cache, decision, now);
    let reuse = decide(
        &policy,
        cache.as_ref(),
        &key,
        now,
        false,
        7,
        FrameProbe::Live(frame),
    );
    let invalidate_bit = (1_u16 << decision.tag()) & INVALIDATE_MASK;
    let skip_bit = (1_u16 << decision.tag()) & SKIP_MASK;

    // Assert — fixture-gated tag-3 warmth (U-36)
    assert_eq!(fixture["kind"], "static");
    assert_eq!(observed["tag"], 3);
    assert_eq!(observed["reason"], "verifyAfter");
    assert_eq!(observed["invalidate_mask"], "0xF4");
    assert_eq!(observed["skip_mask"], "0xB");
    assert_eq!(observed["tag3_invalidates"], false);
    assert_eq!(observed["tag3_skipped"], true);
    assert_eq!(observed["tag3_refreshes"], false);
    assert_eq!(
        fixture["asserts"].as_str(),
        Some(
            "tag 3 (verifyAfter) returns a miss tag before the cache is inspected; invalidate set 1<<tag & 0xF4 excludes bit 3; skip set 1<<tag & 0xB includes bit 3; tag 3 leaves the cached burst context valid without reuse or invalidation"
        )
    );
    assert_eq!(decision, BurstDecision::VerifyAfter);
    assert_eq!(decision.tag(), 3);
    assert!(!decision.invalidates());
    assert!(decision.is_skipped());
    assert_eq!(invalidate_bit, 0);
    assert_eq!(skip_bit, 8);
    assert_eq!(applied, None);
    assert_eq!(cache, Some(snapshot));
    assert_eq!(reuse, BurstDecision::Reuse);
    Ok(())
}

fn in_fixture(name: &str) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let path = format!(
        "{}/../../fixtures/kimicu-0.7.10/input/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

#[test]
fn in04_click_delivery_timing() -> Result<(), Box<dyn std::error::Error>> {
    use cu_core::input::click::{
        ClickRouteRequest, MESSAGE_UNVERIFIED, USED_BACKEND_BACKGROUND_TARGETED,
        VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT, click_steps, unconfirmed_delivery,
    };
    use cu_core::tools::click::{Args as ClickArgs, Button};

    // Arrange: fixture request decoding and the fixture-pinned result.
    let fixture = in_fixture("click-delivery")?;
    let observed = &fixture["observed"];
    let args: ClickArgs = serde_json::from_value(observed["request"]["arguments"].clone())?;
    let request = ClickRouteRequest::from_args(&args);
    assert_eq!(request.count, 2);
    assert_eq!(request.button, Button::Left);
    assert_eq!(request.hold_ms, 80);
    assert_eq!(request.hover_ms, Some(30));
    assert_eq!(request.window_id, Some(1064));
    assert_eq!(request.x, Some(480.0));
    assert_eq!(request.y, Some(352.0));

    // Act
    let expected = unconfirmed_delivery(request.window_id);
    let steps = click_steps(request.count, request.hold_ms, request.hover_ms);

    // Assert: response fields match the oracle reply.
    let value = &observed["response"]["value"];
    assert_eq!(value["ok"].as_bool(), Some(expected.ok));
    assert_eq!(value["verified"].as_bool(), expected.verified);
    assert_eq!(
        value["verification_required"].as_str(),
        expected.verification_required.as_deref()
    );
    assert_eq!(value["effect"].as_str(), expected.effect.as_deref());
    assert_eq!(value["message"].as_str(), expected.message.as_deref());
    assert_eq!(
        value["used_backend"].as_str(),
        expected.used_backend.as_deref()
    );
    assert_eq!(value["window_id"].as_i64(), expected.window_id);
    assert_eq!(expected.message.as_deref(), Some(MESSAGE_UNVERIFIED));
    assert_eq!(
        expected.used_backend.as_deref(),
        Some(USED_BACKEND_BACKGROUND_TARGETED)
    );
    assert_eq!(
        expected.verification_required.as_deref(),
        Some(VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT)
    );

    // Assert: the target click step plan matches the oracle event trace.
    assert_eq!(
        steps
            .iter()
            .map(|step| step.click_state)
            .collect::<Vec<_>>(),
        vec![1, 1, 2, 2]
    );
    assert!(steps[0].mouse_down);
    assert!(!steps[1].mouse_down);
    assert_eq!(steps[0].delay_before, Some(Duration::from_millis(30)));
    assert_eq!(steps[1].delay_before, None);
    assert_eq!(steps[2].delay_before, Some(Duration::from_millis(80)));
    assert_eq!(steps[3].delay_before, None);

    let events = observed["events"].as_array().ok_or("click events")?;
    assert_eq!(events.len(), steps.len());
    for (index, (event, step)) in events.iter().zip(&steps).enumerate() {
        assert_eq!(event["event"], "nsevent");
        assert_eq!(
            event["type"].as_i64(),
            Some(if step.mouse_down { 1 } else { 2 })
        );
        assert_eq!(event["click_count"].as_i64(), Some(step.click_state));
        assert_eq!(event["button"].as_i64(), Some(0));
        if index > 0 {
            let previous = events[index - 1]["ts"].as_f64().ok_or("previous ts")?;
            let current = event["ts"].as_f64().ok_or("ts")?;
            assert!(current >= previous);
        }
    }
    let first_x = events[0]["location_x"].as_f64().ok_or("location_x")?;
    let first_y = events[0]["location_y"].as_f64().ok_or("location_y")?;
    let first_sx = events[0]["screen_x"].as_f64().ok_or("screen_x")?;
    let first_sy = events[0]["screen_y"].as_f64().ok_or("screen_y")?;
    for event in events {
        assert_eq!(event["location_x"].as_f64(), Some(first_x));
        assert_eq!(event["location_y"].as_f64(), Some(first_y));
        assert_eq!(event["screen_x"].as_f64(), Some(first_sx));
        assert_eq!(event["screen_y"].as_f64(), Some(first_sy));
    }
    let within_1 = events[1]["ts"].as_f64().ok_or("ts")? - events[0]["ts"].as_f64().ok_or("ts")?;
    let within_2 = events[3]["ts"].as_f64().ok_or("ts")? - events[2]["ts"].as_f64().ok_or("ts")?;
    let between = events[2]["ts"].as_f64().ok_or("ts")? - events[1]["ts"].as_f64().ok_or("ts")?;
    assert!(within_1 < 0.005 && within_2 < 0.005);
    let hold = request.hold_ms as f64;
    assert!(
        (between * 1000.0 - hold).abs() <= 15.0,
        "inter-click gap {between}s vs hold_ms {hold}"
    );
    Ok(())
}

#[test]
fn in07_key_batch_timing() -> Result<(), Box<dyn std::error::Error>> {
    use cu_core::input::press_key::{
        INTER_KEY_GAP, KEY_HOLD, KeyDispatch, KeySpec, PressKeyControl, PressKeyRequest,
        batch_delivery_result, press_key, tokenize_keys,
    };
    use cu_core::tools::press_key::Args as PressKeyArgs;

    // Arrange: fixture request decoding.
    let fixture = in_fixture("key-batch-timing")?;
    let observed = &fixture["observed"];
    let args: PressKeyArgs = serde_json::from_value(observed["request"]["arguments"].clone())?;
    let pid = args.pid.ok_or("pid")?;
    let tokens = tokenize_keys(&args.keys);
    assert_eq!(tokens, vec!["a", "b", "c", "d"]);
    let request = PressKeyRequest::from_args(pid, &args);
    assert_eq!(request.keys, "a b c d");
    assert_eq!(request.window_id, Some(1064));

    // Act: a pure batch routes every token in order with dispatch timestamps.
    let times = [
        Duration::from_millis(0),
        Duration::from_millis(100),
        Duration::from_millis(200),
        Duration::from_millis(300),
    ];
    let cancel = Cancellation::new();
    let mut sequence_times = times.into_iter();
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(tokens.len())
        .returning(move || sequence_times.next().unwrap_or(Duration::MAX));
    let mut sequence = Sequence::new();
    let mut host = MockPressKeyHost::new();
    host.expect_capture_open_panel_baseline().times(0);
    host.expect_raise_app().times(0);
    for (index, token) in ["a", "b", "c", "d"].into_iter().enumerate() {
        host.expect_menu_command()
            .with(eq(pid), eq(token))
            .times(1)
            .in_sequence(&mut sequence)
            .returning(|_, _| None);
        let expected = KeyDispatch {
            token: token.to_owned(),
            spec: KeySpec::parse(token),
            background: true,
            panel_baseline: None,
            dispatch_at: Some(times[index]),
        };
        host.expect_deliver_key()
            .with(eq(pid), eq(expected))
            .times(1)
            .in_sequence(&mut sequence)
            .returning(|_, _| Ok(()));
    }
    let control = PressKeyControl {
        cancel: &cancel,
        clock: &clock,
        deadline: None,
    };
    let result = press_key(&request, &host, &control);

    // Assert: result matches the oracle reply and the batch message.
    let expected_result = batch_delivery_result(&tokens);
    assert_eq!(result, expected_result);
    let value = &observed["response"]["value"];
    assert_eq!(value["ok"].as_bool(), Some(result.ok));
    assert_eq!(value["verified"].as_bool(), result.verified);
    assert_eq!(
        value["verification_required"].as_str(),
        result.verification_required.as_deref()
    );
    assert_eq!(value["message"].as_str(), result.message.as_deref());
    assert_eq!(result.effect, None);
    assert_eq!(result.used_backend, None);
    assert_eq!(value.get("effect"), None);
    assert_eq!(
        result.message.as_deref(),
        Some("delivered 4 keys in order: a b c d")
    );

    // Assert: fixture key trace matches the recovered hold/gap policy.
    assert_eq!(KEY_HOLD, Duration::from_millis(100));
    assert_eq!(INTER_KEY_GAP, Duration::from_millis(70));
    let events = observed["events"].as_array().ok_or("key events")?;
    assert_eq!(events.len(), tokens.len() * 2);
    let codes = [0, 11, 8, 2];
    for (index, token) in tokens.iter().enumerate() {
        let down = &events[index * 2];
        let up = &events[index * 2 + 1];
        assert_eq!(down["type"].as_i64(), Some(10));
        assert_eq!(up["type"].as_i64(), Some(11));
        assert_eq!(down["key_code"].as_i64(), Some(codes[index]));
        assert_eq!(up["key_code"].as_i64(), Some(codes[index]));
        assert_eq!(down["chars"].as_str(), Some(token.as_str()));
        assert_eq!(up["chars"].as_str(), Some(token.as_str()));
        let hold_ms =
            (up["ts"].as_f64().ok_or("up ts")? - down["ts"].as_f64().ok_or("down ts")?) * 1000.0;
        assert!(
            (hold_ms - 100.0).abs() <= 20.0,
            "key hold {hold_ms}ms for {token}"
        );
        if index + 1 < tokens.len() {
            let next_down = &events[(index + 1) * 2];
            let gap_ms = (next_down["ts"].as_f64().ok_or("next ts")?
                - up["ts"].as_f64().ok_or("up ts")?)
                * 1000.0;
            assert!(
                (gap_ms - 70.0).abs() <= 20.0,
                "inter-key gap {gap_ms}ms after {token}"
            );
        }
    }
    Ok(())
}

#[test]
fn in10_set_value_electron_path() -> Result<(), Box<dyn std::error::Error>> {
    use cu_core::input::set_value::{
        AXWRITE_FIRST_ENV, FocusClickRequest, PENDING_EDITOR_WRITE_OPERATION, READBACK_DEADLINE,
        READBACK_POLL_INTERVAL, RECORD_ACTION_KIND, SetValueRequest, USED_BACKEND_AX_VALUE,
        USED_BACKEND_BACKGROUND_MENU_PASTE, VISIBLE_FRACTION_THRESHOLD, input_pid_for, set_value,
    };
    use cu_core::platform::{AppClassification, PlatformError};
    use cu_core::tools::set_value::Args as SetValueArgs;

    // Arrange: fixture request decoding and pinned timing constants.
    let fixture = in_fixture("set-value-electron")?;
    let observed = &fixture["observed"];
    let args: SetValueArgs = serde_json::from_value(observed["request"].clone())?;
    let pid = args.pid.ok_or("pid")?;
    let request = SetValueRequest::from_args(pid, &args);
    let expected_value = args.value.clone();
    assert_eq!(request.index, args.index);
    assert_eq!(request.value, expected_value);
    assert_eq!(request.window_id, args.window_id);
    assert_eq!(READBACK_DEADLINE, Duration::from_secs(2));
    assert_eq!(READBACK_POLL_INTERVAL, Duration::from_millis(100));
    assert_eq!(VISIBLE_FRACTION_THRESHOLD, 0.002);
    assert!(!cu_core::input::set_value::electron::legacy_axwrite_first(
        None
    ));
    assert!(cu_core::input::set_value::electron::legacy_axwrite_first(
        Some("0")
    ));
    assert!(!cu_core::input::set_value::electron::legacy_axwrite_first(
        Some("1")
    ));

    // Act: run the default Electron staged path through the production
    // `set_value` seam with a mockall host and the fixture value as input.
    let cancel = Cancellation::new();
    let mut clock = MockClock::new();
    clock.expect_now().times(1).returning(|| Duration::ZERO);
    let element = ElementHandle(77);
    let mut sequence = Sequence::new();
    let mut host = MockSetValueHost::new();
    host.expect_cached_element()
        .with(eq(pid), eq(request.index))
        .times(1)
        .return_const(None);
    host.expect_is_independent_native_sheet_text_field()
        .times(0);
    host.expect_pending_editor_write_guard()
        .with(eq(pid), eq(None), eq(PENDING_EDITOR_WRITE_OPERATION))
        .times(1)
        .return_const(None);
    host.expect_record_action()
        .with(eq(pid), eq(request.index), eq(RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    host.expect_classify_app()
        .with(eq(pid))
        .times(1)
        .return_const(AppClassification {
            is_electron: true,
            has_cef: false,
            has_chromium_input_surface: true,
        });
    host.expect_resolve_element()
        .with(eq(pid), eq(request.index))
        .times(1)
        .return_const(Some(element));
    host.expect_element_role()
        .with(eq(pid), eq(element))
        .times(1)
        .return_const(Some("AXTextArea".to_owned()));
    host.expect_axwrite_first_env()
        .with(eq(AXWRITE_FIRST_ENV))
        .times(1)
        .return_const(None);
    host.expect_focus_click_for_set_value().times(0);
    host.expect_ax_set_value().times(0);
    host.expect_electron_clear()
        .with(eq(pid), eq(element))
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _| Ok(()));
    let expected_type_value = expected_value.clone();
    host.expect_electron_type()
        .with(
            eq(pid),
            eq(element),
            mockall::predicate::function(move |candidate: &str| {
                candidate == expected_type_value.as_str()
            }),
        )
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|_, _, _| Ok(()));
    let observed_value = expected_value.clone();
    host.expect_ax_string_value()
        .with(eq(pid), eq(element))
        .times(1)
        .returning(move |_, _| Some(observed_value.clone()));
    let result = set_value(&request, &host, &in09_control(&cancel, &clock));

    // Assert: production result matches the fixture reply; the staged Clear
    // then Type order ran and no effect/message/error key was added.
    let value = &observed["response"]["value"];
    assert_eq!(value["ok"].as_bool(), Some(result.ok));
    assert_eq!(value["verified"].as_bool(), result.verified);
    assert_eq!(
        value["used_backend"].as_str(),
        result.used_backend.as_deref()
    );
    assert_eq!(
        value["foreground_changed"].as_bool(),
        result.foreground_changed
    );
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_BACKGROUND_MENU_PASTE)
    );
    assert_eq!(result.foreground_changed, Some(false));
    assert_eq!(result.effect, None);
    assert_eq!(result.message, None);
    assert_eq!(result.error, None);
    assert_eq!(value.get("effect"), None);

    // Act: the legacy ANTON_CU_SET_VALUE_AXWRITE_FIRST=0 path runs
    // FocusClick then AxValueWrite and reports the ax_value backend.
    let cancel_legacy = Cancellation::new();
    let mut clock_legacy = MockClock::new();
    clock_legacy
        .expect_now()
        .times(1)
        .returning(|| Duration::ZERO);
    let mut host_legacy = MockSetValueHost::new();
    host_legacy
        .expect_cached_element()
        .with(eq(pid), eq(request.index))
        .times(1)
        .return_const(None);
    host_legacy
        .expect_is_independent_native_sheet_text_field()
        .times(0);
    host_legacy
        .expect_pending_editor_write_guard()
        .with(eq(pid), eq(None), eq(PENDING_EDITOR_WRITE_OPERATION))
        .times(1)
        .return_const(None);
    host_legacy
        .expect_record_action()
        .with(eq(pid), eq(request.index), eq(RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    host_legacy
        .expect_classify_app()
        .with(eq(pid))
        .times(1)
        .return_const(AppClassification {
            is_electron: true,
            has_cef: false,
            has_chromium_input_surface: true,
        });
    host_legacy
        .expect_resolve_element()
        .with(eq(pid), eq(request.index))
        .times(1)
        .return_const(Some(element));
    host_legacy
        .expect_element_role()
        .with(eq(pid), eq(element))
        .times(1)
        .return_const(Some("AXTextArea".to_owned()));
    host_legacy
        .expect_axwrite_first_env()
        .with(eq(AXWRITE_FIRST_ENV))
        .times(1)
        .return_const(Some("0".to_owned()));
    host_legacy.expect_electron_clear().times(0);
    host_legacy.expect_electron_type().times(0);
    let expected_focus = FocusClickRequest {
        pid,
        input_pid: input_pid_for(pid, request.window_id),
        window_id: request.window_id,
        element,
        role: Some("AXTextArea".to_owned()),
        is_electron_input: true,
    };
    host_legacy
        .expect_focus_click_for_set_value()
        .with(eq(expected_focus))
        .times(1)
        .return_const(());
    let legacy_value = expected_value.clone();
    host_legacy
        .expect_ax_set_value()
        .with(
            eq(pid),
            eq(element),
            mockall::predicate::function(move |candidate: &str| candidate == legacy_value.as_str()),
        )
        .times(1)
        .returning(|_, _, _| Ok(()));
    let legacy_observed = expected_value.clone();
    host_legacy
        .expect_ax_string_value()
        .with(eq(pid), eq(element))
        .times(1)
        .returning(move |_, _| Some(legacy_observed.clone()));
    let legacy = set_value(
        &request,
        &host_legacy,
        &in09_control(&cancel_legacy, &clock_legacy),
    );
    assert!(legacy.ok);
    assert_eq!(legacy.verified, Some(true));
    assert_eq!(legacy.used_backend.as_deref(), Some(USED_BACKEND_AX_VALUE));
    assert_eq!(legacy.foreground_changed, Some(false));

    // Act: a clear failure propagates as the typed PlatformError result and
    // never reaches Type or the readback.
    let cancel_clear = Cancellation::new();
    let mut clock_clear = MockClock::new();
    clock_clear.expect_now().times(0);
    let mut host_clear = MockSetValueHost::new();
    host_clear
        .expect_cached_element()
        .with(eq(pid), eq(request.index))
        .times(1)
        .return_const(None);
    host_clear
        .expect_is_independent_native_sheet_text_field()
        .times(0);
    host_clear
        .expect_pending_editor_write_guard()
        .with(eq(pid), eq(None), eq(PENDING_EDITOR_WRITE_OPERATION))
        .times(1)
        .return_const(None);
    host_clear
        .expect_record_action()
        .with(eq(pid), eq(request.index), eq(RECORD_ACTION_KIND))
        .times(1)
        .return_const(());
    host_clear
        .expect_classify_app()
        .with(eq(pid))
        .times(1)
        .return_const(AppClassification {
            is_electron: true,
            has_cef: false,
            has_chromium_input_surface: true,
        });
    host_clear
        .expect_resolve_element()
        .with(eq(pid), eq(request.index))
        .times(1)
        .return_const(Some(element));
    host_clear
        .expect_element_role()
        .with(eq(pid), eq(element))
        .times(1)
        .return_const(Some("AXTextArea".to_owned()));
    host_clear
        .expect_axwrite_first_env()
        .with(eq(AXWRITE_FIRST_ENV))
        .times(1)
        .return_const(None);
    host_clear
        .expect_electron_clear()
        .with(eq(pid), eq(element))
        .times(1)
        .returning(|_, _| Err(PlatformError::Denied));
    host_clear.expect_electron_type().times(0);
    host_clear.expect_ax_string_value().times(0);
    let failed_clear = set_value(
        &request,
        &host_clear,
        &in09_control(&cancel_clear, &clock_clear),
    );
    assert!(!failed_clear.ok);
    assert_eq!(failed_clear.error.as_deref(), Some("permission denied"));
    assert_eq!(failed_clear.verified, None);
    Ok(())
}

#[test]
fn in14_paste_delivery() -> Result<(), Box<dyn std::error::Error>> {
    use std::fmt::Write as _;

    use cu_core::input::paste::{
        MESSAGE_UNOBSERVED, PasteRequest, PreparedPaste, USED_BACKEND_BACKGROUND_CLIPBOARD_PASTE,
        VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT, unobserved_delivery,
    };
    use cu_core::input::verify::EFFECT_UNVERIFIABLE;
    use cu_core::tools::paste::Args as PasteArgs;
    use sha2::{Digest, Sha256};

    // Arrange: fixture request decoding and fixture-pinned clipboard evidence.
    let fixture = in_fixture("paste-delivery")?;
    let observed = &fixture["observed"];
    let raw_args = &observed["request"]["arguments"];
    let args: PasteArgs = serde_json::from_value(raw_args.clone())?;
    let pid = args.pid.ok_or("pid")?;
    let window_id = args.window_id.ok_or("window_id")?;
    let text = raw_args["text"].as_str().ok_or("text")?.to_owned();
    let format = raw_args["format"].as_str().ok_or("format")?.to_owned();
    let request = PasteRequest::from_args(pid, &args);
    assert_eq!(request.text, text);
    assert_eq!(request.format, format);
    assert_eq!(request.window_id, Some(window_id));

    // Act: run the full paste orchestration with the production
    // unobserved-delivery seam keyed by the resolved target window.
    let target = PasteTarget { pid, window_id };
    let element = PasteElement(77);
    let range = PasteTextRange {
        location: 1,
        length: 2,
    };
    let window = PasteWindow { window_id, pid };
    let cancel = Cancellation::new();
    let clock = in05_clock();
    let mut host = MockPasteHost::new();
    host.expect_explicit_action_window()
        .with(eq(pid), eq(window_id))
        .times(1)
        .return_const(Some(window));
    host.expect_explicit_keyboard_window().times(0);
    host.expect_preferred_window_from_list().times(0);
    host.expect_resolve_window().times(0);
    host.expect_pending_editor_write_guard()
        .with(
            eq(target),
            eq(PendingPasteOperation {
                format: format.clone(),
                text: text.clone(),
            }),
        )
        .times(1)
        .returning(|_, _| None);
    host.expect_focused_text_element()
        .with(eq(pid))
        .times(2)
        .return_const(Some(element));
    host.expect_host_window_id()
        .with(eq(element))
        .times(2)
        .return_const(Some(window_id));
    host.expect_string_value()
        .with(eq(element))
        .times(2)
        .return_const(Some("before".to_owned()));
    host.expect_selected_text_range()
        .with(eq(element))
        .times(2)
        .return_const(Some(range));
    host.expect_begin_activation()
        .with(eq(cu_core::input::paste::Activation { pid, window_id }))
        .times(1)
        .return_const(true);
    host.expect_web_area_ancestor()
        .with(eq(element), eq(MAX_WEB_AREA_DEPTH))
        .times(1)
        .return_const(false);
    host.expect_complete_renderer_preparation().times(0);
    host.expect_app_terminated()
        .with(eq(pid))
        .times(1)
        .return_const(false);
    host.expect_frontmost_pid().times(1).return_const(Some(pid));
    host.expect_element_equal()
        .with(eq(element), eq(element))
        .times(1)
        .return_const(true);
    host.expect_run_prepared_paste()
        .with(
            eq(target),
            eq(PreparedPaste {
                format: format.clone(),
                text: text.clone(),
                element: Some(element),
            }),
        )
        .times(1)
        .returning(|target, _| unobserved_delivery(target.window_id));
    host.expect_end_activation()
        .with(
            eq(cu_core::input::paste::Activation { pid, window_id }),
            eq(true),
        )
        .times(1)
        .return_const(());
    let result = paste(&request, &host, &in13_control(&cancel, &clock));

    // Assert: production result matches the fixture reply.
    let value = &observed["response"]["value"];
    assert_eq!(value["ok"].as_bool(), Some(result.ok));
    assert_eq!(value["verified"].as_bool(), result.verified);
    assert_eq!(
        value["verification_required"].as_str(),
        result.verification_required.as_deref()
    );
    assert_eq!(value["effect"].as_str(), result.effect.as_deref());
    assert_eq!(value["message"].as_str(), result.message.as_deref());
    assert_eq!(
        value["used_backend"].as_str(),
        result.used_backend.as_deref()
    );
    assert_eq!(value["window_id"].as_i64(), result.window_id);
    assert_eq!(result.message.as_deref(), Some(MESSAGE_UNOBSERVED));
    assert_eq!(result.effect.as_deref(), Some(EFFECT_UNVERIFIABLE));
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_BACKGROUND_CLIPBOARD_PASTE)
    );
    assert_eq!(
        result.verification_required.as_deref(),
        Some(VERIFICATION_ACCESSIBILITY_OR_SCREENSHOT)
    );

    // Assert: the fixture clipboard evidence is the digest of the fixture
    // request text and was retained unchanged across the paste.
    let digest = Sha256::digest(text.as_bytes());
    let sha256_hex = digest.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    });
    let length = u64::try_from(text.len())?;
    let pre = &observed["pre"]["clipboard"];
    let post = &observed["post"];
    assert_eq!(pre["sha256"].as_str(), Some(sha256_hex.as_str()));
    assert_eq!(post["sha256"].as_str(), Some(sha256_hex.as_str()));
    assert_eq!(pre["length"].as_u64(), Some(length));
    assert_eq!(post["length"].as_u64(), Some(length));
    assert!(
        result
            .message
            .as_deref()
            .is_some_and(|message| message.contains("retained"))
    );
    let events = observed["events"].as_array().ok_or("paste events")?;
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["type"].as_i64(), Some(10));
    assert_eq!(events[1]["type"].as_i64(), Some(11));
    assert_eq!(events[0]["key_code"].as_i64(), Some(9));
    assert_eq!(events[1]["key_code"].as_i64(), Some(9));
    assert_eq!(events[0]["chars"].as_str(), Some("v"));
    assert_eq!(events[1]["chars"].as_str(), Some("v"));
    Ok(())
}

#[test]
fn in16_drag_synthetic_fallback() -> Result<(), Box<dyn std::error::Error>> {
    use cu_core::input::drag::{
        DragRequest as FixtureDragRequest, MESSAGE_SYNTHETIC, USED_BACKEND_BACKGROUND_TARGETED,
        VERIFICATION_SCREENSHOT,
    };
    use cu_core::tools::drag::Args as DragArgs;

    // Arrange: fixture request decoding.
    let fixture = in_fixture("drag-synthetic")?;
    let observed = &fixture["observed"];
    let raw_args = &observed["request"]["arguments"];
    let args: DragArgs = serde_json::from_value(raw_args.clone())?;
    let pid = args.pid.ok_or("pid")?;
    let window_id = args.window_id.ok_or("window_id")?;
    let request = FixtureDragRequest::try_from_args(pid, &args)?;
    let expected_steps = raw_args["steps"].as_i64().ok_or("steps")?;
    assert_eq!(request.steps, expected_steps);
    assert_eq!(request.window_id, Some(window_id));
    assert_eq!(request.from.x, args.from_x);
    assert_eq!(request.from.y, args.from_y);
    assert_eq!(request.to.x, args.to_x);
    assert_eq!(request.to.y, args.to_y);
    assert_eq!(request.hold_ms, Some(40));
    assert_eq!(request.step_ms, Some(10));
    assert_eq!(request.hold_ms, args.hold_ms);
    assert_eq!(request.step_ms, args.step_ms);

    // Act: missing window frame falls back to the production synthetic drag
    // seam with no title-bar lookup or move.
    let mut host = drag_spy::MockHost::new();
    host.expect_window_frame()
        .with(eq(pid), eq(Some(window_id)))
        .times(1)
        .return_const(None);
    host.expect_role_at_point().times(0);
    host.expect_ax_window().times(0);
    host.expect_ax_position().times(0);
    host.expect_set_ax_position().times(0);
    host.expect_sleep().times(0);
    host.expect_synthetic_drag()
        .with(eq(request.clone()))
        .times(1)
        .return_const(Ok(()));
    let cancel = Cancellation::new();
    let clock = in05_clock();
    let result = drag(&request, &host, &in15_control(&cancel, &clock));

    // Assert: result matches the oracle reply (used_backend, not effect).
    let value = &observed["response"]["value"];
    assert_eq!(value["ok"].as_bool(), Some(result.ok));
    assert_eq!(value["verified"].as_bool(), result.verified);
    assert_eq!(
        value["verification_required"].as_str(),
        result.verification_required.as_deref()
    );
    assert_eq!(value["message"].as_str(), result.message.as_deref());
    assert_eq!(
        value["used_backend"].as_str(),
        result.used_backend.as_deref()
    );
    assert_eq!(value.get("effect"), None);
    assert_eq!(result.effect, None);
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_BACKGROUND_TARGETED)
    );
    assert_eq!(
        result.verification_required.as_deref(),
        Some(VERIFICATION_SCREENSHOT)
    );
    assert_eq!(result.message.as_deref(), Some(MESSAGE_SYNTHETIC));

    // Assert: the oracle trace has one down, steps - 1 monotone moves and one
    // up step; the last move coincides with the up event.
    let events = observed["events"].as_array().ok_or("drag events")?;
    let steps = usize::try_from(expected_steps)?;
    assert_eq!(events.len(), steps + 1);
    let down = events.first().ok_or("down event")?;
    let up = events.last().ok_or("up event")?;
    let moves = events.get(1..events.len() - 1).ok_or("move events")?;
    assert_eq!(moves.len(), steps - 1);
    let first_move = moves.first().ok_or("first move")?;
    let middle_move = moves.get(1).ok_or("middle move")?;
    let last_move = moves.last().ok_or("last move")?;
    assert_eq!(down["type"].as_i64(), Some(1));
    assert_eq!(first_move["type"].as_i64(), Some(6));
    assert_eq!(middle_move["type"].as_i64(), Some(6));
    assert_eq!(last_move["type"].as_i64(), Some(6));
    assert_eq!(up["type"].as_i64(), Some(2));
    assert_eq!(last_move["screen_x"], up["screen_x"]);
    assert_eq!(last_move["screen_y"], up["screen_y"]);
    let x_values = [
        down["screen_x"].as_f64().ok_or("down screen_x")?,
        first_move["screen_x"].as_f64().ok_or("first screen_x")?,
        middle_move["screen_x"].as_f64().ok_or("middle screen_x")?,
        last_move["screen_x"].as_f64().ok_or("last screen_x")?,
        up["screen_x"].as_f64().ok_or("up screen_x")?,
    ];
    let timestamps = [
        down["ts"].as_f64().ok_or("down ts")?,
        first_move["ts"].as_f64().ok_or("first ts")?,
        middle_move["ts"].as_f64().ok_or("middle ts")?,
        last_move["ts"].as_f64().ok_or("last ts")?,
        up["ts"].as_f64().ok_or("up ts")?,
    ];
    assert!(x_values.windows(2).all(|pair| pair[0] <= pair[1]));
    assert!(timestamps.windows(2).all(|pair| pair[0] <= pair[1]));

    // Act: a synthetic-drag failure surfaces the platform error and never
    // reports a backend or effect.
    let cancel_fail = Cancellation::new();
    let clock_fail = in05_clock();
    let mut fail_host = drag_spy::MockHost::new();
    fail_host
        .expect_window_frame()
        .with(eq(pid), eq(Some(window_id)))
        .times(1)
        .return_const(None);
    fail_host
        .expect_synthetic_drag()
        .with(eq(request.clone()))
        .times(1)
        .return_const(Err(cu_core::platform::PlatformError::Unavailable));
    let failed = drag(
        &request,
        &fail_host,
        &in15_control(&cancel_fail, &clock_fail),
    );
    assert!(!failed.ok);
    assert_eq!(
        failed.error.as_deref(),
        Some("platform service unavailable")
    );
    assert_eq!(failed.used_backend, None);
    assert_eq!(failed.effect, None);
    Ok(())
}

mod activate_spy {
    use std::time::Duration;

    use cu_core::platform::{
        AppEntry, AppId, AppLabel, PermissionStatus, Permissions, PlatformError, PlatformWindow,
        ProcessAndWindows, SupplementalWindow,
    };

    mockall::mock! {
        pub Apps {}
        impl ProcessAndWindows for Apps {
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
    }

    mockall::mock! {
        pub PermissionProbe {}
        impl Permissions for PermissionProbe {
            fn status(&self) -> PermissionStatus;
        }
    }
}

#[test]
fn in19_activate_effect_literal() -> Result<(), Box<dyn std::error::Error>> {
    use activate_spy::{MockApps, MockPermissionProbe};
    use cu_core::platform::PermissionStatus;
    use cu_core::tools::activate_window::{
        self, RunContext, USED_BACKEND_FOREGROUND_TARGETED, WindowBindings,
    };

    // Arrange: fixture request decoding.
    let fixture = in_fixture("activate-window-effect")?;
    let observed = &fixture["observed"];
    let arguments = observed["request"]["arguments"]
        .as_object()
        .ok_or("activate arguments")?;
    let args = activate_window::from_arguments(arguments).map_err(|_| "bad args")?;
    let pid = args.pid.ok_or("pid")?;

    // Act: pid-mode activation through the mockall platform seam where the
    // fixture pid stays frontmost before and after activation.
    let mut apps = MockApps::new();
    apps.expect_frontmost_pid().times(2).return_const(Some(pid));
    apps.expect_activate_application()
        .with(eq(pid), eq(args.window_id))
        .times(1)
        .returning(|_, _| Ok(()));
    let mut permissions = MockPermissionProbe::new();
    permissions
        .expect_status()
        .times(1)
        .return_const(PermissionStatus {
            accessibility: true,
            screen_recording: true,
        });
    let mut bindings = WindowBindings::default();
    let result = activate_window::run(
        RunContext {
            apps: &apps,
            permissions: &permissions,
            bindings: &mut bindings,
        },
        &args,
    );

    // Assert: result matches the oracle wire reply and omits effect.
    let value = &observed["response"]["value"];
    assert_eq!(value["ok"].as_bool(), Some(result.ok));
    assert_eq!(value["verified"].as_bool(), result.verified);
    assert_eq!(
        value["used_backend"].as_str(),
        result.used_backend.as_deref()
    );
    assert_eq!(
        value["foreground_changed"].as_bool(),
        result.foreground_changed
    );
    assert_eq!(value.get("effect"), None);
    assert_eq!(
        result.used_backend.as_deref(),
        Some(USED_BACKEND_FOREGROUND_TARGETED)
    );
    assert_eq!(result.verified, Some(true));
    assert_eq!(result.foreground_changed, Some(false));
    assert_eq!(result.effect, None);
    let wire = result.into_value();
    assert_eq!(wire.get("effect"), None);
    assert_eq!(wire["ok"], value["ok"]);
    assert_eq!(wire["used_backend"], value["used_backend"]);
    assert_eq!(wire["verified"], value["verified"]);
    assert_eq!(wire["foreground_changed"], value["foreground_changed"]);
    Ok(())
}

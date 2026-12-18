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

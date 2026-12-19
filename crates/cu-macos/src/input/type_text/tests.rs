// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the macOS `type_text` host seams (RE4 RT38).

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use cu_core::input::type_text::{
    AxRedelivery, AxRedeliveryRequest, FieldSnapshot, SubmitOutcome, TypeTextHost, TypeTextTarget,
    UsedBackend, WriteInput, WriteOutcome,
};
use cu_core::platform::{AppLabel, PlatformError};

use super::{
    KeycodePress, MacTypeTextHost, TextSegment, TypeTextSeams, WriteBackend, focus_element_with,
    focus_indexed_target_with, indexed_element_with, keycode_text_segments, layout_modifier_flags,
    read_field_with, redeliver_with, renderer_from_label, string_from_raw, submit_outcome_with,
    write_text_with,
};
use crate::ax::attrs::RawValue;

fn target() -> TypeTextTarget {
    TypeTextTarget {
        index: 2,
        window_id: Some(7),
    }
}

fn write_input() -> WriteInput {
    WriteInput {
        request: cu_core::input::type_text::TypeTextRequest {
            pid: 42,
            text: "hello".to_owned(),
            index: Some(2),
            window_id: Some(7),
            submit: false,
            clear: false,
            activate: false,
            x: None,
            y: None,
        },
        pre_read: FieldSnapshot::default(),
        content_already_present: false,
    }
}

fn redelivery_request() -> AxRedeliveryRequest {
    AxRedeliveryRequest {
        index: 2,
        window_id: Some(7),
        expected: "hello".to_owned(),
    }
}

fn counted_seams() -> (TypeTextSeams, Vec<Arc<AtomicUsize>>) {
    let counts: Vec<Arc<AtomicUsize>> = (0..7).map(|_| Arc::new(AtomicUsize::new(0))).collect();
    let front = Arc::clone(&counts[0]);
    let read = Arc::clone(&counts[1]);
    let write = Arc::clone(&counts[2]);
    let redeliver = Arc::clone(&counts[3]);
    let renderer = Arc::clone(&counts[4]);
    let submit = Arc::clone(&counts[5]);
    let sleep = Arc::clone(&counts[6]);
    let seams = TypeTextSeams {
        frontmost: Arc::new(move || {
            front.fetch_add(1, Ordering::SeqCst);
            Some(7)
        }),
        read_field: Arc::new(move |_pid, _target| {
            read.fetch_add(1, Ordering::SeqCst);
            FieldSnapshot::default()
        }),
        write_text: Arc::new(move |_pid, _input| {
            write.fetch_add(1, Ordering::SeqCst);
            Ok(WriteOutcome {
                used_backend: UsedBackend::AxInsert,
            })
        }),
        ax_redeliver: Arc::new(move |_pid, _input| {
            redeliver.fetch_add(1, Ordering::SeqCst);
            AxRedelivery::Written
        }),
        renderer: Arc::new(move |_pid| {
            renderer.fetch_add(1, Ordering::SeqCst);
            true
        }),
        submit: Arc::new(move |_pid| {
            submit.fetch_add(1, Ordering::SeqCst);
            SubmitOutcome::Delivered
        }),
        sleep: Arc::new(move |_duration| {
            sleep.fetch_add(1, Ordering::SeqCst);
        }),
    };
    (seams, counts)
}

#[test]
fn test_type_text_mac_host_delegates_every_method_to_its_seams() {
    // Arrange
    let (seams, counts) = counted_seams();
    let host = MacTypeTextHost::with_seams(seams);

    // Act
    let frontmost = host.frontmost_pid();
    let snapshot = host.read_field(42, &target());
    let write = host.write_text(42, &write_input());
    let redelivery = host.ax_redeliver(42, &redelivery_request());
    let renderer = host.renderer_editing_family(42);
    let submit = host.submit(42);
    host.sleep(Duration::from_millis(1200));

    // Assert
    assert_eq!(frontmost, Some(7));
    assert_eq!(snapshot, FieldSnapshot::default());
    assert_eq!(
        write,
        Ok(WriteOutcome {
            used_backend: UsedBackend::AxInsert,
        })
    );
    assert_eq!(redelivery, AxRedelivery::Written);
    assert!(renderer);
    assert_eq!(submit, SubmitOutcome::Delivered);
    let seen: Vec<usize> = counts
        .iter()
        .map(|count| count.load(Ordering::SeqCst))
        .collect();
    assert_eq!(seen, vec![1, 1, 1, 1, 1, 1, 1]);
}

#[test]
fn test_type_text_mac_string_from_raw_accepts_only_string_values() {
    // Arrange / Act
    let text = string_from_raw(Some(RawValue::String("hello".to_owned())));
    let boolean = string_from_raw(Some(RawValue::Bool(true)));
    let missing = string_from_raw(None);

    // Assert
    assert_eq!(text.as_deref(), Some("hello"));
    assert_eq!(boolean, None);
    assert_eq!(missing, None);
}

#[test]
fn test_type_text_mac_renderer_from_label_classifies_families() {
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
    let electron_renderer = renderer_from_label(Some(&electron));
    let native_renderer = renderer_from_label(Some(&native));
    let missing_renderer = renderer_from_label(None);

    // Assert
    assert!(electron_renderer);
    assert!(!native_renderer);
    assert!(!missing_renderer);
}

#[test]
fn test_type_text_mac_submit_outcome_requires_focus_and_delivery() {
    // Arrange
    let delivered_calls = Arc::new(AtomicUsize::new(0));
    let delivered_count = Arc::clone(&delivered_calls);
    let skipped_delivery = Arc::new(AtomicUsize::new(0));
    let skipped_count = Arc::clone(&skipped_delivery);
    let failed_delivery = Arc::new(AtomicUsize::new(0));
    let failed_count = Arc::clone(&failed_delivery);

    // Act
    let unfocused = submit_outcome_with(
        || false,
        || {
            skipped_count.fetch_add(1, Ordering::SeqCst);
            Ok(())
        },
    );
    let delivered = submit_outcome_with(
        || true,
        || {
            delivered_count.fetch_add(1, Ordering::SeqCst);
            Ok(())
        },
    );
    let failed = submit_outcome_with(
        || true,
        || {
            failed_count.fetch_add(1, Ordering::SeqCst);
            Err(PlatformError::Unavailable)
        },
    );
    let timed_out = submit_outcome_with(|| true, || Err(PlatformError::TimedOut));

    // Assert
    assert_eq!(unfocused, SubmitOutcome::LiveEditorMissing);
    assert_eq!(delivered, SubmitOutcome::Delivered);
    assert_eq!(
        failed,
        SubmitOutcome::DeliveryFailed(PlatformError::Unavailable)
    );
    assert_eq!(
        timed_out,
        SubmitOutcome::DeliveryFailed(PlatformError::TimedOut)
    );
    assert_eq!(delivered_calls.load(Ordering::SeqCst), 1);
    assert_eq!(skipped_delivery.load(Ordering::SeqCst), 0);
    assert_eq!(failed_delivery.load(Ordering::SeqCst), 1);
}

#[test]
fn test_type_text_mac_system_host_is_safe_on_the_test_process() {
    // Arrange
    let host = MacTypeTextHost::system();
    let pid = i32::try_from(std::process::id()).unwrap_or(1);
    let mut empty_input = write_input();
    empty_input.request.text = String::new();
    empty_input.request.index = None;

    // Act
    let _frontmost = host.frontmost_pid();
    let snapshot = host.read_field(pid, &target());
    let write = host.write_text(pid, &empty_input);
    let redelivery = host.ax_redeliver(pid, &redelivery_request());
    let _renderer = host.renderer_editing_family(pid);
    host.sleep(Duration::ZERO);

    // Assert
    assert_eq!(snapshot.selection, None);
    assert_eq!(
        write,
        Ok(WriteOutcome {
            used_backend: UsedBackend::AxInsert,
        })
    );
    assert_eq!(redelivery, AxRedelivery::LiveEditorMissing);
}

fn text_input(text: &str) -> WriteInput {
    let mut input = write_input();
    input.request.text = text.to_owned();
    input
}

fn clear_input() -> WriteInput {
    let mut input = write_input();
    input.request.clear = true;
    input
}

type Log = Arc<Mutex<Vec<String>>>;

fn logging_backend<L, S, R>(
    log: &Log,
    layout_lookup: L,
    selection_matches: S,
    read_value: R,
) -> WriteBackend
where
    L: Fn(u16) -> Option<(u16, u32)> + Send + Sync + 'static,
    S: Fn(i32) -> bool + Send + Sync + 'static,
    R: Fn(i32) -> Option<String> + Send + Sync + 'static,
{
    let key_log = Arc::clone(log);
    let text_log = Arc::clone(log);
    WriteBackend {
        post_key: Arc::new(move |_pid, keycode, flags| {
            let _ = key_log
                .lock()
                .map(|mut seen| seen.push(format!("key:{keycode}:{flags}")));
            Ok(())
        }),
        post_text: Arc::new(move |_pid, text| {
            let _ = text_log
                .lock()
                .map(|mut seen| seen.push(format!("text:{text}")));
            Ok(())
        }),
        layout_lookup: Arc::new(layout_lookup),
        read_value: Arc::new(read_value),
        selection_matches: Arc::new(selection_matches),
    }
}

#[test]
fn test_type_text_mac_layout_modifier_flags_maps_shift_alt_and_ctrl_bits() {
    // Act
    let none = layout_modifier_flags(0);
    let shift = layout_modifier_flags(1 << 9);
    let alt = layout_modifier_flags(1 << 11);
    let ctrl = layout_modifier_flags(1 << 12);
    let shift_alt = layout_modifier_flags((1 << 9) | (1 << 11));
    let all = layout_modifier_flags((1 << 9) | (1 << 11) | (1 << 12));

    // Assert
    assert_eq!(
        (none, shift, alt, ctrl, shift_alt, all),
        (0, 0x2_0000, 0x8_0000, 0x4_0000, 0xa_0000, 0xe_0000)
    );
}

#[test]
fn test_type_text_mac_keycode_segments_empty_text_returns_empty() {
    // Act
    let segments = keycode_text_segments("", |_unit| Some((0, 0)));

    // Assert
    assert_eq!(segments, Vec::<TextSegment>::new());
}

#[test]
fn test_type_text_mac_keycode_segments_consecutive_hits_form_one_keycode_segment() {
    // Act
    let segments = keycode_text_segments("ab", |unit| match unit {
        97 => Some((0, 1 << 9)),
        98 => Some((1, 0)),
        _ => None,
    });

    // Assert
    assert_eq!(
        segments,
        vec![TextSegment::Keycodes(vec![
            KeycodePress {
                keycode: 0,
                raw_flags: 1 << 9,
                modifiers: 0x2_0000,
                character: Some("a".to_owned()),
            },
            KeycodePress {
                keycode: 1,
                raw_flags: 0,
                modifiers: 0,
                character: Some("b".to_owned()),
            },
        ])]
    );
}

#[test]
fn test_type_text_mac_keycode_segments_lookup_normalizes_lf_to_cr() {
    // Arrange
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_units = Arc::clone(&seen);

    // Act
    let segments = keycode_text_segments("x\na", |unit| {
        seen_units.lock().map(|mut units| units.push(unit)).ok();
        match unit {
            0x000D => Some((36, 0)),
            97 => Some((0, 0)),
            _ => None,
        }
    });

    // Assert
    assert_eq!(
        *seen.lock().unwrap_or_else(|error| error.into_inner()),
        vec![u16::from(b'x'), 0x000D, u16::from(b'a')]
    );
    assert_eq!(
        segments,
        vec![
            TextSegment::Text("x".to_owned()),
            TextSegment::Keycodes(vec![
                KeycodePress {
                    keycode: 36,
                    raw_flags: 0,
                    modifiers: 0,
                    character: Some("\r".to_owned()),
                },
                KeycodePress {
                    keycode: 0,
                    raw_flags: 0,
                    modifiers: 0,
                    character: Some("a".to_owned()),
                },
            ]),
        ]
    );
}

#[test]
fn test_type_text_mac_keycode_segments_misses_keep_original_lf_and_non_bmp_text() {
    // Act
    let lf_miss = keycode_text_segments("a\nb", |_unit| None);
    let emoji = keycode_text_segments("😀", |_unit| None);

    // Assert
    assert_eq!(lf_miss, vec![TextSegment::Text("a\nb".to_owned())]);
    assert_eq!(emoji, vec![TextSegment::Text("😀".to_owned())]);
}

#[test]
fn test_type_text_mac_write_text_posts_keycodes_then_literal_text() {
    // Arrange
    let log: Log = Arc::new(Mutex::new(Vec::new()));
    let read = |_pid: i32| Some(String::new());
    let selected = |_pid: i32| true;
    let layout = |unit: u16| (unit == u16::from(b'a')).then_some((0, 0));
    let backend = logging_backend(&log, layout, selected, read);

    // Act
    let result = write_text_with(42, &text_input("a b"), &backend);

    // Assert
    assert_eq!(
        result,
        Ok(WriteOutcome {
            used_backend: UsedBackend::AxInsert,
        })
    );
    let seen = log.lock().map(|guard| guard.clone()).unwrap_or_default();
    assert_eq!(seen, vec!["key:0:0".to_owned(), "text: b".to_owned()]);
}

#[test]
fn test_type_text_mac_write_text_clear_posts_select_all_delete_then_text() {
    // Arrange
    let log: Log = Arc::new(Mutex::new(Vec::new()));
    let read = |_pid: i32| Some(String::new());
    let selected = |_pid: i32| true;
    let layout = |_unit: u16| None;
    let backend = logging_backend(&log, layout, selected, read);

    // Act
    let result = write_text_with(42, &clear_input(), &backend);

    // Assert
    assert_eq!(
        result,
        Ok(WriteOutcome {
            used_backend: UsedBackend::AxInsert,
        })
    );
    let seen = log.lock().map(|guard| guard.clone()).unwrap_or_default();
    assert_eq!(
        seen,
        vec![
            "key:0:1048576".to_owned(),
            "key:51:0".to_owned(),
            "text:hello".to_owned(),
        ]
    );
}

#[test]
fn test_type_text_mac_write_text_clear_selection_mismatch_refuses_before_delete() {
    // Arrange
    let log: Log = Arc::new(Mutex::new(Vec::new()));
    let read = |_pid: i32| Some(String::new());
    let selected = |_pid: i32| false;
    let layout = |_unit: u16| None;
    let backend = logging_backend(&log, layout, selected, read);

    // Act
    let result = write_text_with(42, &clear_input(), &backend);

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    let seen = log.lock().map(|guard| guard.clone()).unwrap_or_default();
    assert_eq!(seen, vec!["key:0:1048576".to_owned()]);
}

#[test]
fn test_type_text_mac_write_text_clear_uncleared_value_refuses_typing() {
    // Arrange
    let log: Log = Arc::new(Mutex::new(Vec::new()));
    let read = |_pid: i32| Some("still here".to_owned());
    let selected = |_pid: i32| true;
    let layout = |_unit: u16| None;
    let backend = logging_backend(&log, layout, selected, read);

    // Act
    let result = write_text_with(42, &clear_input(), &backend);

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
    let seen = log.lock().map(|guard| guard.clone()).unwrap_or_default();
    assert_eq!(
        seen,
        vec!["key:0:1048576".to_owned(), "key:51:0".to_owned()]
    );
}

#[test]
fn test_type_text_mac_write_text_clear_missing_readback_refuses_typing() {
    // Arrange
    let log: Log = Arc::new(Mutex::new(Vec::new()));
    let read = |_pid: i32| None;
    let selected = |_pid: i32| true;
    let layout = |_unit: u16| None;
    let backend = logging_backend(&log, layout, selected, read);

    // Act
    let result = write_text_with(42, &clear_input(), &backend);

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
}

#[test]
fn test_type_text_mac_write_text_propagates_post_text_failure() {
    // Arrange
    let selected = |_pid: i32| true;
    let read = |_pid: i32| Some(String::new());
    let layout = |_unit: u16| None;
    let backend = WriteBackend {
        post_key: Arc::new(|_pid, _keycode, _flags| Ok(())),
        post_text: Arc::new(|_pid, _text| Err(PlatformError::TimedOut)),
        layout_lookup: Arc::new(layout),
        read_value: Arc::new(read),
        selection_matches: Arc::new(selected),
    };

    // Act
    let result = write_text_with(42, &text_input("z"), &backend);

    // Assert
    assert_eq!(result, Err(PlatformError::TimedOut));
}

#[test]
fn test_type_text_mac_write_text_propagates_post_key_failure() {
    // Arrange
    let selected = |_pid: i32| true;
    let read = |_pid: i32| Some(String::new());
    let layout = |unit: u16| (unit == u16::from(b'a')).then_some((0, 0));
    let backend = WriteBackend {
        post_key: Arc::new(|_pid, _keycode, _flags| Err(PlatformError::Denied)),
        post_text: Arc::new(|_pid, _text| Ok(())),
        layout_lookup: Arc::new(layout),
        read_value: Arc::new(read),
        selection_matches: Arc::new(selected),
    };

    // Act
    let result = write_text_with(42, &text_input("a"), &backend);

    // Assert
    assert_eq!(result, Err(PlatformError::Denied));
}

#[test]
fn test_type_text_mac_redeliver_missing_element_returns_live_editor_missing() {
    // Act
    let outcome = redeliver_with(
        42,
        &redelivery_request(),
        |_pid, _index, _window_id| None::<u32>,
        |_element| false,
        |_element, _value| true,
        |_element| Some("hello".to_owned()),
    );

    // Assert
    assert_eq!(outcome, AxRedelivery::LiveEditorMissing);
}

#[test]
fn test_type_text_mac_redeliver_refusal_returns_refused_editing_commands() {
    // Act
    let outcome = redeliver_with(
        42,
        &redelivery_request(),
        |_pid, _index, _window_id| Some(7_u32),
        |_element| true,
        |_element, _value| true,
        |_element| Some("hello".to_owned()),
    );

    // Assert
    assert_eq!(outcome, AxRedelivery::RefusedEditingCommands);
}

#[test]
fn test_type_text_mac_redeliver_write_failure_returns_did_not_verify() {
    // Act
    let outcome = redeliver_with(
        42,
        &redelivery_request(),
        |_pid, _index, _window_id| Some(7_u32),
        |_element| false,
        |_element, _value| false,
        |_element| Some("hello".to_owned()),
    );

    // Assert
    assert_eq!(outcome, AxRedelivery::DidNotVerify);
}

#[test]
fn test_type_text_mac_redeliver_normalized_readback_mismatch_returns_did_not_verify() {
    // Act
    let outcome = redeliver_with(
        42,
        &redelivery_request(),
        |_pid, _index, _window_id| Some(7_u32),
        |_element| false,
        |_element, _value| true,
        |_element| Some("hello!".to_owned()),
    );

    // Assert
    assert_eq!(outcome, AxRedelivery::DidNotVerify);
}

#[test]
fn test_type_text_mac_redeliver_missing_readback_returns_did_not_verify() {
    // Act
    let outcome = redeliver_with(
        42,
        &redelivery_request(),
        |_pid, _index, _window_id| Some(7_u32),
        |_element| false,
        |_element, _value| true,
        |_element| None,
    );

    // Assert
    assert_eq!(outcome, AxRedelivery::DidNotVerify);
}

#[test]
fn test_type_text_mac_redeliver_normalized_readback_match_returns_written() {
    // Arrange
    let mut request = redelivery_request();
    request.expected = "hello\rworld".to_owned();

    // Act
    let outcome = redeliver_with(
        42,
        &request,
        |_pid, _index, _window_id| Some(7_u32),
        |_element| false,
        |_element, _value| true,
        |_element| Some("hello\nworld".to_owned()),
    );

    // Assert
    assert_eq!(outcome, AxRedelivery::Written);
}

#[test]
fn test_type_text_mac_read_field_with_uses_indexed_element_not_focused() {
    // Arrange
    let indexed_value = |element: &u32, name: &str| match (*element, name) {
        (2, "AXValue") => Some(RawValue::String("indexed".to_owned())),
        (1, "AXValue") => Some(RawValue::String("focused".to_owned())),
        _ => None,
    };

    // Act
    let snapshot = read_field_with(Some(2_u32), || Some(1_u32), indexed_value);

    // Assert
    assert_eq!(snapshot.value.as_deref(), Some("indexed"));
}

#[test]
fn test_type_text_mac_read_field_with_falls_back_to_focused_when_index_missing() {
    // Arrange
    let read = |_element: &u32, name: &str| {
        (name == "AXValue").then(|| RawValue::String("focused".to_owned()))
    };

    // Act
    let snapshot = read_field_with(None::<u32>, || Some(1_u32), read);

    // Assert
    assert_eq!(snapshot.value.as_deref(), Some("focused"));
}

#[test]
fn test_type_text_mac_indexed_element_with_prefers_cached_handle() {
    // Act
    let resolved = indexed_element_with(
        7_i64,
        |_index| Some(11_u64),
        |handle| u32::try_from(handle).ok().map(|value| value + 100),
        |_index| Some(vec![1, 2]),
        |_path| Some(999_u32),
    );

    // Assert
    assert_eq!(resolved, Some(111_u32));
}

#[test]
fn test_type_text_mac_indexed_element_with_resolves_path_when_handle_missing() {
    // Act
    let resolved = indexed_element_with(
        7_i64,
        |_index| Some(11_u64),
        |_handle| None::<u32>,
        |_index| Some(vec![1, 2]),
        |path| Some(u32::try_from(path.len()).unwrap_or(0)),
    );

    // Assert
    assert_eq!(resolved, Some(2_u32));
}

#[test]
fn test_type_text_mac_indexed_element_with_missing_path_returns_none() {
    // Act
    let resolved = indexed_element_with(
        7_i64,
        |_index| None,
        |_handle| Some(1_u32),
        |_index| None,
        |_path| Some(2_u32),
    );

    // Assert
    assert_eq!(resolved, None);
}

#[test]
fn test_type_text_mac_focus_indexed_target_with_focuses_indexed_element() {
    // Arrange
    let focused = std::sync::Mutex::new(Vec::new());

    // Act
    let result = focus_indexed_target_with(
        Some(2_i64),
        |index| (index == 2).then_some(2_u32),
        |element| {
            focused
                .lock()
                .map(|mut seen| seen.push(*element))
                .unwrap_or(());
            *element == 2
        },
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(
        focused.lock().map(|seen| seen.clone()).unwrap_or_default(),
        vec![2]
    );
}

#[test]
fn test_type_text_mac_focus_indexed_target_with_missing_index_skips_focus() {
    // Arrange
    let called = std::cell::Cell::new(false);

    // Act
    let result = focus_indexed_target_with(
        None,
        |_index| {
            called.set(true);
            Some(1_u32)
        },
        |_element| {
            called.set(true);
            true
        },
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert!(!called.get());
}

#[test]
fn test_type_text_mac_focus_indexed_target_with_missing_element_refuses() {
    // Act
    let result = focus_indexed_target_with(None::<i64>, |_index| None::<u32>, |_element| true);
    let missing = focus_indexed_target_with(Some(2_i64), |_index| None::<u32>, |_element| true);

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(missing, Err(PlatformError::Unavailable));
}

#[test]
fn test_type_text_mac_focus_indexed_target_with_failed_focus_refuses() {
    // Act
    let result = focus_indexed_target_with(Some(2_i64), |_index| Some(2_u32), |_element| false);

    // Assert
    assert_eq!(result, Err(PlatformError::Unavailable));
}

#[test]
fn test_type_text_mac_focus_element_with_prefers_press_and_falls_back() {
    // Arrange
    let fallback_called = std::cell::Cell::new(false);

    // Act
    let pressed = focus_element_with(
        &7_u32,
        |_element| true,
        |_element| {
            fallback_called.set(true);
            true
        },
    );
    let fallback = focus_element_with(
        &7_u32,
        |_element| false,
        |_element| {
            fallback_called.set(true);
            true
        },
    );

    // Assert
    assert!(pressed);
    assert!(fallback);
    assert!(fallback_called.get());
}

fn press_for(character: &str) -> KeycodePress {
    KeycodePress {
        keycode: 0,
        raw_flags: 1 << 9,
        modifiers: 0x2_0000,
        character: Some(character.to_owned()),
    }
}

fn present_focused_element() -> Option<u32> {
    Some(1)
}

fn absent_focused_element() -> Option<u32> {
    None
}

fn read_field_attribute(element: &u32, name: &str) -> Option<RawValue> {
    match (*element, name) {
        (2, "AXValue") => Some(RawValue::String("indexed".to_owned())),
        (1, "AXRole") => Some(RawValue::String("AXTextField".to_owned())),
        _ => None,
    }
}

#[test]
fn test_type_text_mac_host_debug_names_the_host() {
    // Arrange
    let (seams, _counts) = counted_seams();
    let host = MacTypeTextHost::with_seams(seams);

    // Act
    let debug = format!("{host:?}");

    // Assert
    assert!(debug.contains("MacTypeTextHost"));
}

#[test]
fn test_type_text_mac_read_field_with_reused_callbacks_covers_sources() {
    // Arrange
    let present: fn() -> Option<u32> = present_focused_element;
    let absent: fn() -> Option<u32> = absent_focused_element;

    // Act
    let indexed = read_field_with(Some(2_u32), present, read_field_attribute);
    let focused = read_field_with(None::<u32>, present, read_field_attribute);
    let missing = read_field_with(None::<u32>, absent, read_field_attribute);

    // Assert
    assert_eq!(indexed.value.as_deref(), Some("indexed"));
    assert_eq!(focused.role.as_deref(), Some("AXTextField"));
    assert_eq!(missing, FieldSnapshot::default());
}

#[test]
fn test_type_text_mac_indexed_element_with_reused_callbacks_covers_paths() {
    // Arrange
    let cached = |index: i64| match index {
        1 => Some(11_u64),
        2 => Some(12_u64),
        _ => None,
    };
    let by_handle = |handle: u64| (handle == 11).then_some(111_u32);
    let path = |index: i64| match index {
        3 => Some(vec![0, 1]),
        4 => Some(Vec::new()),
        _ => None,
    };
    let resolve = |segments: &[i64]| (!segments.is_empty()).then_some(202_u32);

    // Act
    let cached_hit = indexed_element_with(1, cached, by_handle, path, resolve);
    let handle_miss_and_path_miss = indexed_element_with(2, cached, by_handle, path, resolve);
    let resolved = indexed_element_with(3, cached, by_handle, path, resolve);
    let resolve_miss = indexed_element_with(4, cached, by_handle, path, resolve);

    // Assert
    assert_eq!(cached_hit, Some(111));
    assert_eq!(handle_miss_and_path_miss, None);
    assert_eq!(resolved, Some(202));
    assert_eq!(resolve_miss, None);
}

#[test]
fn test_type_text_mac_keycode_segments_reused_lookup_covers_all_branches() {
    // Arrange
    let mode = std::cell::Cell::new(0_u8);
    let lookup = |unit: u16| match mode.get() {
        0 => matches!(unit, 0x000D | 0x0061).then_some((0_u16, 1_u32 << 9)),
        _ => None,
    };

    // Act
    let text_then_key = keycode_text_segments("ba", lookup);
    let key_then_text = keycode_text_segments("ab", lookup);
    let linefeed = keycode_text_segments("\n", lookup);
    let key_run = keycode_text_segments("aa", lookup);
    let mixed_run = keycode_text_segments("aabbaabb", lookup);
    let empty = keycode_text_segments("", lookup);
    mode.set(1);
    let all_misses = keycode_text_segments("aa", lookup);

    // Assert
    assert_eq!(
        text_then_key,
        vec![
            TextSegment::Text("b".to_owned()),
            TextSegment::Keycodes(vec![press_for("a")]),
        ]
    );
    assert_eq!(
        key_then_text,
        vec![
            TextSegment::Keycodes(vec![press_for("a")]),
            TextSegment::Text("b".to_owned()),
        ]
    );
    assert_eq!(linefeed, vec![TextSegment::Keycodes(vec![press_for("\r")])]);
    assert_eq!(
        key_run,
        vec![TextSegment::Keycodes(vec![press_for("a"), press_for("a")])]
    );
    assert_eq!(
        mixed_run,
        vec![
            TextSegment::Keycodes(vec![press_for("a"), press_for("a")]),
            TextSegment::Text("bb".to_owned()),
            TextSegment::Keycodes(vec![press_for("a"), press_for("a")]),
            TextSegment::Text("bb".to_owned()),
        ]
    );
    assert_eq!(empty, Vec::<TextSegment>::new());
    assert_eq!(all_misses, vec![TextSegment::Text("aa".to_owned())]);
}

#[test]
fn test_type_text_mac_focus_indexed_target_with_reused_callbacks_covers_paths() {
    // Arrange
    let resolve = |index: i64| match index {
        2 => Some(2_u32),
        3 => Some(3_u32),
        _ => None,
    };
    let focus = |element: &u32| *element == 2;

    // Act
    let focused = focus_indexed_target_with(Some(2), resolve, focus);
    let skipped = focus_indexed_target_with(None, resolve, focus);
    let focus_refused = focus_indexed_target_with(Some(3), resolve, focus);
    let missing = focus_indexed_target_with(Some(4), resolve, focus);

    // Assert
    assert_eq!(focused, Ok(()));
    assert_eq!(skipped, Ok(()));
    assert_eq!(focus_refused, Err(PlatformError::Unavailable));
    assert_eq!(missing, Err(PlatformError::Unavailable));
}

#[test]
fn test_type_text_mac_focus_element_with_reused_callbacks_covers_paths() {
    // Arrange
    let press = |element: &u32| *element == 1;
    let set_focused = |element: &u32| *element != 0;

    // Act
    let pressed = focus_element_with(&1_u32, press, set_focused);
    let fallback = focus_element_with(&2_u32, press, set_focused);
    let failed = focus_element_with(&0_u32, press, set_focused);

    // Assert
    assert!(pressed);
    assert!(fallback);
    assert!(!failed);
}

#[test]
fn test_type_text_mac_redeliver_with_reused_callbacks_covers_all_outcomes() {
    // Arrange
    let stage = std::cell::Cell::new(0_u8);
    let resolve =
        |_pid: i32, _index: i64, _window: Option<u32>| (stage.get() != 0).then_some(7_u32);
    let refuse = |_element: &u32| stage.get() == 2;
    let write_value = |_element: &u32, _value: &str| stage.get() != 3;
    let read_value = |_element: &u32| match stage.get() {
        4 => None,
        5 => Some("hello!".to_owned()),
        _ => Some("hello".to_owned()),
    };
    let request = redelivery_request();

    // Act
    let missing = redeliver_with(42, &request, resolve, refuse, write_value, read_value);
    stage.set(2);
    let refused = redeliver_with(42, &request, resolve, refuse, write_value, read_value);
    stage.set(3);
    let write_failed = redeliver_with(42, &request, resolve, refuse, write_value, read_value);
    stage.set(4);
    let no_readback = redeliver_with(42, &request, resolve, refuse, write_value, read_value);
    stage.set(5);
    let mismatch = redeliver_with(42, &request, resolve, refuse, write_value, read_value);
    stage.set(1);
    let written = redeliver_with(42, &request, resolve, refuse, write_value, read_value);

    // Assert
    assert_eq!(missing, AxRedelivery::LiveEditorMissing);
    assert_eq!(refused, AxRedelivery::RefusedEditingCommands);
    assert_eq!(write_failed, AxRedelivery::DidNotVerify);
    assert_eq!(no_readback, AxRedelivery::DidNotVerify);
    assert_eq!(mismatch, AxRedelivery::DidNotVerify);
    assert_eq!(written, AxRedelivery::Written);
}

#[test]
fn test_type_text_mac_submit_outcome_with_reused_callbacks_covers_paths() {
    // Arrange
    let stage = std::cell::Cell::new(0_u8);
    let focused = || stage.get() != 1;
    let deliver = || match stage.get() {
        2 => Err(PlatformError::Unavailable),
        _ => Ok(()),
    };

    // Act
    let delivered = submit_outcome_with(focused, deliver);
    stage.set(1);
    let missing = submit_outcome_with(focused, deliver);
    stage.set(2);
    let failed = submit_outcome_with(focused, deliver);

    // Assert
    assert_eq!(delivered, SubmitOutcome::Delivered);
    assert_eq!(missing, SubmitOutcome::LiveEditorMissing);
    assert_eq!(
        failed,
        SubmitOutcome::DeliveryFailed(PlatformError::Unavailable)
    );
}

#[test]
fn test_type_text_mac_renderer_from_label_accepts_cef_and_chromium_labels() {
    // Arrange
    let cef = AppLabel {
        bundle_id: Some("com.example.chromiumembedded.helper".to_owned()),
        name: None,
    };
    let chrome = AppLabel {
        bundle_id: Some("com.google.chrome".to_owned()),
        name: None,
    };

    // Act
    let cef_renderer = renderer_from_label(Some(&cef));
    let chrome_renderer = renderer_from_label(Some(&chrome));

    // Assert
    assert!(cef_renderer);
    assert!(chrome_renderer);
}

#[test]
fn test_type_text_mac_indexed_target_helpers_return_none_without_cached_element() {
    // Act
    let value = super::target_ax_value(0, Some(0));
    let selected = super::full_field_selected(0, Some(0));

    // Assert
    assert_eq!(value, None);
    assert!(!selected);
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the macOS `type_text` host seams (RE4 RT38).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use cu_core::input::type_text::{
    AxRedelivery, AxRedeliveryRequest, FieldSnapshot, SubmitOutcome, TypeTextHost, TypeTextTarget,
    UsedBackend, WriteInput, WriteOutcome,
};
use cu_core::platform::{AppLabel, PlatformError};

use super::{
    MacTypeTextHost, TypeTextSeams, redelivery_with_focus, renderer_from_label, string_from_raw,
    submit_outcome_with,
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
fn test_type_text_mac_redelivery_without_focus_reports_live_editor_missing() {
    // Arrange / Act
    let missing = redelivery_with_focus(false);
    let focused = redelivery_with_focus(true);

    // Assert
    assert_eq!(missing, AxRedelivery::LiveEditorMissing);
    assert_eq!(focused, AxRedelivery::DidNotVerify);
}

#[test]
fn test_type_text_mac_system_host_is_safe_on_the_test_process() {
    // Arrange
    let host = MacTypeTextHost::system();
    let pid = i32::try_from(std::process::id()).unwrap_or(1);

    // Act
    let _frontmost = host.frontmost_pid();
    let snapshot = host.read_field(pid, &target());
    let write = host.write_text(pid, &write_input());
    let redelivery = host.ax_redeliver(pid, &redelivery_request());
    let _renderer = host.renderer_editing_family(pid);
    host.sleep(Duration::ZERO);

    // Assert
    assert_eq!(snapshot.selection, None);
    assert_eq!(write, Err(cu_core::platform::PlatformError::Unavailable));
    assert!(matches!(
        redelivery,
        AxRedelivery::LiveEditorMissing | AxRedelivery::DidNotVerify
    ));
}

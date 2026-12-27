// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the live accessibility observation delegate over injected seams.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cu_core::observation::snapshot::{Bounds, WindowRole};
use cu_core::platform::{
    AppClassification, AppLabel, AxError, CaptureRequest, NodeRef, ObservationProvider,
    PlatformError,
};
use mockall::predicate::eq;

use super::{AxSeams, LiveObservation, bounds_from_attrs};
use crate::ax::attrs::{AttributeMap, RawValue};
use crate::ax::chromium::{BundleInfoSource, MockBundleInfoSource};

fn label(bundle_id: Option<&str>, name: Option<&str>) -> AppLabel {
    AppLabel {
        bundle_id: bundle_id.map(str::to_owned),
        name: name.map(str::to_owned),
    }
}

fn attrs_map(element: u32) -> AttributeMap {
    let mut map = AttributeMap::new();
    let (role, title, position, size) = match element {
        10 => (
            "AXWindow",
            Some("Main"),
            Some([1.0, 2.0]),
            Some([300.0, 200.0]),
        ),
        11 => ("AXButton", Some("Save"), None, None),
        12 => ("AXStaticText", Some("Text"), None, None),
        20 => ("AXGroup", None, None, None),
        _ => ("AXGroup", Some("Root"), None, None),
    };
    map.insert("AXRole", RawValue::String(role.to_owned()));
    if let Some(title) = title {
        map.insert("AXTitle", RawValue::String(title.to_owned()));
    }
    if let Some([x, y]) = position {
        map.insert("AXPosition", RawValue::Point([x, y]));
    }
    if let Some([width, height]) = size {
        map.insert("AXSize", RawValue::Size([width, height]));
    }
    map
}

fn values_for(names: &[String], element: u32) -> Vec<RawValue> {
    let map = attrs_map(element);
    names
        .iter()
        .map(|name| map.get(name).cloned().unwrap_or(RawValue::Other))
        .collect()
}

fn bundle_info_without_frameworks(calls: usize) -> Arc<dyn BundleInfoSource> {
    let mut source = MockBundleInfoSource::new();
    source
        .expect_bundle_url()
        .with(eq(42))
        .times(calls)
        .return_const(None);
    Arc::new(source)
}

fn framework_bundle_info(
    bundle: &str,
    entries: Vec<&str>,
    identifier: Option<&str>,
) -> Arc<dyn BundleInfoSource> {
    let bundle_path = PathBuf::from(bundle);
    let frameworks = bundle_path.join("Contents").join("Frameworks");
    let mut source = MockBundleInfoSource::new();
    source
        .expect_bundle_url()
        .with(eq(42))
        .times(1)
        .return_const(Some(bundle_path.clone()));
    source
        .expect_directory_entries()
        .with(eq(frameworks))
        .times(1)
        .return_const(Some(
            entries
                .iter()
                .map(|entry| (*entry).to_owned())
                .collect::<Vec<_>>(),
        ));
    source
        .expect_bundle_identifier()
        .with(eq(bundle_path))
        .times(1)
        .return_const(identifier.map(str::to_owned));
    Arc::new(source)
}

fn test_seams_with_bundle_calls(calls: usize) -> AxSeams<u32> {
    AxSeams {
        create_application: Arc::new(|_| Ok(1)),
        set_messaging_timeout: Arc::new(|_, _| Ok(())),
        copy_attribute: Arc::new(|element, _| {
            (0, Some(RawValue::String(format!("single-{element}"))))
        }),
        copy_attributes: Arc::new(|element, names| Some(values_for(names, *element))),
        copy_actions: Arc::new(|element| {
            Some(if *element == 11 {
                vec!["AXPress".to_owned()]
            } else {
                Vec::new()
            })
        }),
        copy_children: Arc::new(|element| match *element {
            10 => Some(vec![11, 12]),
            _ => None,
        }),
        copy_windows: Arc::new(|element| if *element == 1 { Some(vec![10]) } else { None }),
        window_id: Arc::new(|element| (*element == 10).then_some(7)),
        same_element: Arc::new(|left, right| left == right),
        app_label: Arc::new(|_| Some(label(Some("com.example.ada"), Some("Ada")))),
        bundle_info: bundle_info_without_frameworks(calls),
        prime: Arc::new(|_| Ok(())),
        monitor: Arc::new(|_| Ok(())),
        readback: Arc::new(|_, _| Ok(())),
        now: Arc::new(|| Duration::ZERO),
        cancelled: Arc::new(|| false),
        publish_snapshot: Arc::new(|_, _, _| {}),
    }
}

fn test_seams() -> AxSeams<u32> {
    test_seams_with_bundle_calls(1)
}

fn test_seams_without_bundle_lookup() -> AxSeams<u32> {
    test_seams_with_bundle_calls(0)
}

fn request(window_id: Option<u32>) -> CaptureRequest {
    CaptureRequest { pid: 42, window_id }
}

#[test]
fn test_live_read_node_attrs_unknown_index_returns_multi_attribute_error() {
    let live: LiveObservation<u32> = LiveObservation::new(test_seams_without_bundle_lookup());

    let result = live.read_node_attrs(&NodeRef::new(0));

    assert_eq!(result, Err(AxError::MultiAttribute));
}

#[test]
fn test_live_capture_builds_nodes_windows_and_element_map() {
    let live: LiveObservation<u32> = LiveObservation::new(test_seams());

    let snapshot = live.capture_snapshot(&request(Some(7)));

    let snapshot = snapshot.unwrap_or_else(|error| panic!("capture failed: {error}"));
    assert_eq!(snapshot.pid, 42);
    assert_eq!(snapshot.app, "com.example.ada");
    assert_eq!(
        snapshot
            .nodes
            .iter()
            .map(|node| (node.index, node.depth, node.description.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (0, 0, "AXWindow \"Main\""),
            (1, 1, "AXButton \"Save\""),
            (2, 1, "AXStaticText \"Text\""),
        ]
    );
    assert_eq!(snapshot.node_count, 3);
    assert_eq!(snapshot.element_count, 3);
    assert_eq!(snapshot.elements.len(), 3);
    assert_eq!(snapshot.primary_window_id, Some(7));
    assert_eq!(snapshot.windows.len(), 1);
    assert_eq!(snapshot.windows[0].window_id, 7);
    assert_eq!(snapshot.windows[0].role, WindowRole::Primary);
    assert_eq!(snapshot.windows[0].title, "Main");
    assert_eq!(
        snapshot.windows[0].frame,
        Some(Bounds {
            x: 1.0,
            y: 2.0,
            width: 300.0,
            height: 200.0,
        })
    );
    assert_eq!(snapshot.captured_bounds, snapshot.windows[0].frame);
    assert!(!snapshot.truncated);
    assert_eq!(snapshot.truncation_reasons.len(), 0);
}

#[test]
fn test_live_capture_read_node_attrs_uses_element_map_after_capture() {
    let live: LiveObservation<u32> = LiveObservation::new(test_seams());
    let _snapshot = live.capture_snapshot(&request(Some(7)));

    let attrs = live.read_node_attrs(&NodeRef::new(1));
    let missing = live.read_node_attrs(&NodeRef::new(9));

    assert_eq!(
        attrs,
        Ok(cu_core::platform::NodeAttrs {
            role: Some("AXButton".to_owned()),
            title: Some("Save".to_owned()),
            actions: vec!["AXPress".to_owned()],
            ..cu_core::platform::NodeAttrs::default()
        })
    );
    assert_eq!(missing, Err(AxError::MultiAttribute));
}

#[test]
fn test_live_capture_without_window_id_uses_app_root_and_first_window_primary() {
    let mut seams = test_seams();
    seams.copy_windows = Arc::new(|_| Some(vec![10]));
    seams.copy_children = Arc::new(|element| match *element {
        1 => Some(vec![20]),
        _ => None,
    });
    let live: LiveObservation<u32> = LiveObservation::new(seams);

    let snapshot = live.capture_snapshot(&request(None));

    let snapshot = snapshot.unwrap_or_else(|error| panic!("capture failed: {error}"));
    assert_eq!(snapshot.elements.len(), 2);
    assert_eq!(snapshot.primary_window_id, Some(7));
    assert_eq!(snapshot.windows[0].role, WindowRole::Primary);
    assert_eq!(snapshot.nodes[0].description, "AXGroup \"Root\"");
}

#[test]
fn test_live_capture_requested_window_missing_returns_unavailable() {
    let live: LiveObservation<u32> = LiveObservation::new(test_seams());

    let result = live.capture_snapshot(&request(Some(99)));

    assert_eq!(result, Err(PlatformError::Unavailable));
}

#[test]
fn test_live_capture_create_error_returns_unavailable() {
    let mut seams = test_seams_without_bundle_lookup();
    seams.create_application = Arc::new(|_| Err(crate::ffi::FfiError::InvalidHandle));
    let live: LiveObservation<u32> = LiveObservation::new(seams);

    let result = live.capture_snapshot(&request(None));

    assert_eq!(result, Err(PlatformError::Unavailable));
}

#[test]
fn test_live_capture_timeout_error_returns_unavailable() {
    let mut seams = test_seams_without_bundle_lookup();
    seams.set_messaging_timeout = Arc::new(|_, _| Err(crate::ffi::FfiError::AxError(-25205)));
    let live: LiveObservation<u32> = LiveObservation::new(seams);

    let result = live.capture_snapshot(&request(None));

    assert_eq!(result, Err(PlatformError::Unavailable));
}

#[test]
fn test_live_read_node_attrs_timeout_error_returns_multi_attribute_error() {
    let fail_timeout = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&fail_timeout);
    let mut seams = test_seams();
    seams.set_messaging_timeout = Arc::new(move |_, _| {
        if flag.load(Ordering::SeqCst) {
            Err(crate::ffi::FfiError::AxError(-25205))
        } else {
            Ok(())
        }
    });
    let live: LiveObservation<u32> = LiveObservation::new(seams);
    let _snapshot = live.capture_snapshot(&request(Some(7)));
    fail_timeout.store(true, Ordering::SeqCst);

    let result = live.read_node_attrs(&NodeRef::new(1));

    assert_eq!(result, Err(AxError::MultiAttribute));
}

#[test]
fn test_live_capture_uses_stored_messaging_timeout_and_defaults_to_point_two() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&seen);
    let mut seams = test_seams_with_bundle_calls(2);
    seams.set_messaging_timeout = Arc::new(move |_, seconds| {
        if let Ok(mut values) = record.lock() {
            values.push(seconds);
        }
        Ok(())
    });
    let live: LiveObservation<u32> = LiveObservation::new(seams);

    let _first = live.capture_snapshot(&request(None));
    live.set_messaging_timeout(0.5);
    let _second = live.capture_snapshot(&request(None));

    let values = seen.lock().map(|values| values.clone()).unwrap_or_default();
    assert!(values.contains(&0.2_f32));
    assert!(values.contains(&0.5_f32));
}

#[test]
fn test_live_read_node_attrs_uses_stored_messaging_timeout() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&seen);
    let mut seams = test_seams();
    seams.set_messaging_timeout = Arc::new(move |_, seconds| {
        if let Ok(mut values) = record.lock() {
            values.push(seconds);
        }
        Ok(())
    });
    let live: LiveObservation<u32> = LiveObservation::new(seams);
    let _snapshot = live.capture_snapshot(&request(Some(7)));
    live.set_messaging_timeout(0.75_f32);
    if let Ok(mut values) = seen.lock() {
        values.clear();
    }

    let result = live.read_node_attrs(&NodeRef::new(1));

    let values = seen.lock().map(|values| values.clone()).unwrap_or_default();
    assert!(result.is_ok());
    assert_eq!(values, vec![0.75_f32]);
}

#[test]
fn test_live_capture_cancelled_walk_sets_request_cancelled() {
    let mut seams = test_seams();
    seams.copy_windows = Arc::new(|_| Some(Vec::new()));
    seams.cancelled = Arc::new(|| true);
    let live: LiveObservation<u32> = LiveObservation::new(seams);

    let snapshot = live.capture_snapshot(&request(None));

    let snapshot = snapshot.unwrap_or_else(|error| panic!("capture failed: {error}"));
    assert_eq!(snapshot.nodes.len(), 0);
    assert!(snapshot.truncated);
    assert_eq!(
        snapshot.truncation_reasons.labels(),
        vec!["request_cancelled"]
    );
}

#[test]
fn test_live_capture_skips_window_without_window_id() {
    let mut seams = test_seams();
    seams.copy_windows = Arc::new(|_| Some(vec![10, 11]));
    seams.copy_children = Arc::new(|_| None);
    let live: LiveObservation<u32> = LiveObservation::new(seams);

    let snapshot = live.capture_snapshot(&request(None));

    let snapshot = snapshot.unwrap_or_else(|error| panic!("capture failed: {error}"));
    assert_eq!(snapshot.windows.len(), 1);
    assert_eq!(snapshot.windows[0].window_id, 7);
}

#[test]
fn test_live_classify_app_uses_label_seam() {
    let live: LiveObservation<u32> = LiveObservation::new(test_seams());

    let result = live.classify_app(42);

    assert_eq!(
        result,
        AppClassification {
            is_electron: false,
            has_cef: false,
            has_chromium_input_surface: false,
        }
    );
}

#[test]
fn test_live_classify_app_reads_electron_and_chromium_markers() {
    let mut seams = test_seams();
    seams.app_label = Arc::new(|_| Some(label(Some("com.github.Electron"), Some("Ada"))));
    let electron: LiveObservation<u32> = LiveObservation::new(seams);
    let mut chromeless = test_seams();
    chromeless.app_label = Arc::new(|_| Some(label(Some("com.google.Chrome"), Some("Chrome"))));
    let chrome: LiveObservation<u32> = LiveObservation::new(chromeless);
    let mut plain = test_seams();
    plain.app_label = Arc::new(|_| Some(label(Some("com.apple.Safari"), Some("Safari"))));
    let safari: LiveObservation<u32> = LiveObservation::new(plain);

    assert_eq!(
        electron.classify_app(42),
        AppClassification {
            is_electron: true,
            has_cef: false,
            has_chromium_input_surface: true,
        }
    );
    assert_eq!(
        chrome.classify_app(42),
        AppClassification {
            is_electron: false,
            has_cef: false,
            has_chromium_input_surface: true,
        }
    );
    assert_eq!(safari.classify_app(42), AppClassification::default());
}

#[test]
fn test_live_prime_chromium_ax_runs_only_for_chromium_like_apps() {
    let calls = Arc::new(AtomicUsize::new(0));
    let record = Arc::clone(&calls);
    let mut seams = test_seams();
    seams.app_label = Arc::new(|_| Some(label(Some("com.github.Electron"), Some("Ada"))));
    seams.prime = Arc::new(move |_| {
        record.fetch_add(1, Ordering::Relaxed);
        Ok(())
    });
    let electron: LiveObservation<u32> = LiveObservation::new(seams);

    electron.prime_chromium_ax(42);
    let after_electron = calls.load(Ordering::Relaxed);

    let mut plain_seams = test_seams();
    let plain_calls = Arc::new(AtomicUsize::new(0));
    let plain_record = Arc::clone(&plain_calls);
    plain_seams.app_label = Arc::new(|_| Some(label(Some("com.apple.Safari"), Some("Safari"))));
    plain_seams.prime = Arc::new(move |_| {
        plain_record.fetch_add(1, Ordering::Relaxed);
        Ok(())
    });
    let plain: LiveObservation<u32> = LiveObservation::new(plain_seams);
    plain.prime_chromium_ax(42);

    assert_eq!(
        (after_electron, plain_calls.load(Ordering::Relaxed)),
        (1, 0)
    );
}

#[test]
fn test_live_prime_chromium_ax_handles_seam_error_as_best_effort() {
    let calls = Arc::new(AtomicUsize::new(0));
    let record = Arc::clone(&calls);
    let mut seams = test_seams();
    seams.app_label = Arc::new(|_| Some(label(Some("com.github.Electron"), Some("Ada"))));
    seams.prime = Arc::new(move |_| {
        record.fetch_add(1, Ordering::SeqCst);
        Err(crate::ffi::FfiError::AxError(-25205))
    });
    let electron: LiveObservation<u32> = LiveObservation::new(seams);

    electron.prime_chromium_ax(42);

    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn test_live_acquire_monitor_and_readback_use_injected_seams() {
    let requests = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&requests);
    let mut seams = test_seams_without_bundle_lookup();
    seams.monitor = Arc::new(|pid| (pid == 42).then_some(()).ok_or(PlatformError::TimedOut));
    seams.readback = Arc::new(move |pid, window_id| {
        let _ = record
            .lock()
            .map(|mut values| values.push((pid, window_id)));
        Err(PlatformError::Unavailable)
    });
    let live: LiveObservation<u32> = LiveObservation::new(seams);

    let monitor_ok = live.acquire_monitor(42);
    let monitor_timeout = live.acquire_monitor(7);
    let readback = live.readback_capture(42, Some(7));

    assert_eq!(
        (monitor_ok, monitor_timeout, readback),
        (
            Ok(()),
            Err(PlatformError::TimedOut),
            Err(PlatformError::Unavailable),
        )
    );
    assert_eq!(
        requests
            .lock()
            .map(|values| values.clone())
            .unwrap_or_default(),
        vec![(42, Some(7))]
    );
}

#[test]
fn test_live_bounds_from_attrs_requires_position_and_size() {
    let complete = cu_core::platform::NodeAttrs {
        position: Some([1.0, 2.0]),
        size: Some([3.0, 4.0]),
        ..cu_core::platform::NodeAttrs::default()
    };
    let no_position = cu_core::platform::NodeAttrs {
        size: Some([3.0, 4.0]),
        ..cu_core::platform::NodeAttrs::default()
    };
    let no_size = cu_core::platform::NodeAttrs {
        position: Some([1.0, 2.0]),
        ..cu_core::platform::NodeAttrs::default()
    };

    assert_eq!(
        (
            bounds_from_attrs(&complete),
            bounds_from_attrs(&no_position),
            bounds_from_attrs(&no_size),
        ),
        (
            Some(Bounds {
                x: 1.0,
                y: 2.0,
                width: 3.0,
                height: 4.0,
            }),
            None,
            None,
        )
    );
}

#[test]
fn test_live_debug_omits_seams() {
    let live: LiveObservation<u32> = LiveObservation::new(test_seams_without_bundle_lookup());

    let rendered = format!("{live:?}");

    assert_eq!(rendered, "LiveObservation { .. }");
}

fn poison<T: Send>(mutex: &Mutex<T>) {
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
fn test_live_read_node_attrs_recovers_after_poisoned_elements_lock() {
    let live: LiveObservation<u32> = LiveObservation::new(test_seams());
    let _snapshot = live.capture_snapshot(&request(Some(7)));
    poison(&live.elements);

    let attrs = live.read_node_attrs(&NodeRef::new(1));

    assert_eq!(
        attrs,
        Ok(cu_core::platform::NodeAttrs {
            role: Some("AXButton".to_owned()),
            title: Some("Save".to_owned()),
            actions: vec!["AXPress".to_owned()],
            ..cu_core::platform::NodeAttrs::default()
        })
    );
}

#[test]
fn test_live_classify_app_prefers_bundle_frameworks_over_label_markers() {
    let mut seams = test_seams_with_bundle_calls(0);
    seams.app_label = Arc::new(|_| Some(label(Some("com.github.Electron"), Some("Ada"))));
    seams.bundle_info =
        framework_bundle_info("/Applications/Ada.app", Vec::new(), Some("com.example.ada"));
    let live: LiveObservation<u32> = LiveObservation::new(seams);

    let result = live.classify_app(42);

    assert_eq!(result, AppClassification::default());
}

#[test]
fn test_live_classify_app_uses_electron_framework_entry() {
    let mut seams = test_seams_with_bundle_calls(0);
    seams.app_label = Arc::new(|_| Some(label(Some("com.example.ada"), Some("Ada"))));
    seams.bundle_info = framework_bundle_info(
        "/Applications/Ada.app",
        vec!["Electron Framework.framework"],
        Some("com.example.ada"),
    );
    let live: LiveObservation<u32> = LiveObservation::new(seams);

    let result = live.classify_app(42);

    assert_eq!(
        result,
        AppClassification {
            is_electron: true,
            has_cef: false,
            has_chromium_input_surface: true,
        }
    );
}

#[test]
fn test_live_capture_snapshot_writes_framework_flags() {
    let mut seams = test_seams_with_bundle_calls(0);
    seams.app_label = Arc::new(|_| Some(label(Some("com.example.ada"), Some("Ada"))));
    seams.bundle_info = framework_bundle_info(
        "/Applications/Ada.app",
        vec!["Chromium Embedded Framework.framework"],
        Some("com.example.ada"),
    );
    let live: LiveObservation<u32> = LiveObservation::new(seams);

    let snapshot = live
        .capture_snapshot(&request(Some(7)))
        .unwrap_or_else(|error| panic!("capture failed: {error}"));

    assert_eq!((snapshot.is_electron, snapshot.has_cef), (false, true));
}

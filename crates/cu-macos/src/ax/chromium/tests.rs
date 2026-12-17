// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for Chromium-family classification and priming.

use std::cell::RefCell;

use cu_core::observation::snapshot::AxSnapshot;
use cu_core::platform::{
    AppClassification, AppLabel, CaptureRequest, NodeAttrs, NodeRef, ObservationProvider,
    PlatformError,
};

use super::{ChromiumObservation, classify_app_label};

fn label(bundle_id: Option<&str>, name: Option<&str>) -> AppLabel {
    AppLabel {
        bundle_id: bundle_id.map(str::to_owned),
        name: name.map(str::to_owned),
    }
}

fn chromium_all() -> AppClassification {
    AppClassification {
        is_electron: true,
        has_cef: true,
        has_chromium_input_surface: true,
    }
}

fn snapshot() -> AxSnapshot {
    AxSnapshot {
        node_count: 1,
        ..AxSnapshot::default()
    }
}

#[test]
fn test_chromium_observation_classify_app_delegates_to_callback() {
    let pids = RefCell::new(Vec::new());
    let provider = ChromiumObservation::new(
        |pid: i32| {
            pids.borrow_mut().push(pid);
            chromium_all()
        },
        |_: i32| {},
        |_: &CaptureRequest| Ok(snapshot()),
    );

    let result = provider.classify_app(42);

    assert_eq!((result, pids.borrow().clone()), (chromium_all(), vec![42]));
}

#[test]
fn test_chromium_observation_prime_chromium_ax_delegates_to_callback() {
    let pids = RefCell::new(Vec::new());
    let provider = ChromiumObservation::new(
        |_: i32| chromium_all(),
        |pid: i32| pids.borrow_mut().push(pid),
        |_: &CaptureRequest| Ok(snapshot()),
    );

    provider.prime_chromium_ax(42);

    assert_eq!(pids.borrow().clone(), vec![42]);
}

#[test]
fn test_chromium_observation_capture_snapshot_delegates_to_callback() {
    let requests = RefCell::new(Vec::new());
    let provider = ChromiumObservation::new(
        |_: i32| chromium_all(),
        |_: i32| {},
        |request: &CaptureRequest| {
            requests.borrow_mut().push(request.clone());
            Ok(snapshot())
        },
    );
    let request = CaptureRequest {
        pid: 42,
        window_id: Some(7),
    };

    let result = provider.capture_snapshot(&request);

    assert_eq!(result, Ok(snapshot()));
    assert_eq!(requests.borrow().clone(), vec![request]);
}

#[test]
fn test_chromium_observation_capture_snapshot_propagates_callback_error() {
    let provider = ChromiumObservation::new(
        |_: i32| chromium_all(),
        |_: i32| {},
        |_: &CaptureRequest| Err(PlatformError::TimedOut),
    );
    let request = CaptureRequest {
        pid: 42,
        window_id: None,
    };

    let result = provider.capture_snapshot(&request);

    assert_eq!(result, Err(PlatformError::TimedOut));
}

#[test]
fn test_chromium_observation_acquire_monitor_returns_ok() {
    let provider = ChromiumObservation::new(
        |_: i32| chromium_all(),
        |_: i32| {},
        |_: &CaptureRequest| Ok(AxSnapshot::default()),
    );

    let result = provider.acquire_monitor(42);

    assert_eq!(result, Ok(()));
}

#[test]
fn test_chromium_observation_readback_capture_returns_ok() {
    let provider = ChromiumObservation::new(
        |_: i32| chromium_all(),
        |_: i32| {},
        |_: &CaptureRequest| Ok(AxSnapshot::default()),
    );

    let result = provider.readback_capture(42, Some(7));

    assert_eq!(result, Ok(()));
}

#[test]
fn test_chromium_observation_read_node_attrs_returns_default() {
    let provider = ChromiumObservation::new(
        |_: i32| chromium_all(),
        |_: i32| {},
        |_: &CaptureRequest| Ok(AxSnapshot::default()),
    );

    let result = provider.read_node_attrs(&NodeRef::new(1));

    assert_eq!(result, Ok(NodeAttrs::default()));
}

#[test]
fn test_chromium_observation_set_messaging_timeout_keeps_classification() {
    let provider = ChromiumObservation::new(
        |_: i32| chromium_all(),
        |_: i32| {},
        |_: &CaptureRequest| Ok(AxSnapshot::default()),
    );

    provider.set_messaging_timeout(0.2);

    assert_eq!(provider.classify_app(42), chromium_all());
}

#[test]
fn test_chromium_observation_debug_omits_callbacks() {
    let provider = ChromiumObservation::new(
        |_: i32| chromium_all(),
        |_: i32| {},
        |_: &CaptureRequest| Ok::<AxSnapshot, PlatformError>(AxSnapshot::default()),
    );

    let rendered = format!("{provider:?}");

    assert_eq!(rendered, "ChromiumObservation { .. }");
}

#[test]
fn test_chromium_classify_absent_label_is_all_false() {
    assert_eq!(classify_app_label(None), AppClassification::default());
}

#[test]
fn test_chromium_classify_electron_bundle_sets_electron_and_input_surface() {
    let result = classify_app_label(Some(&label(Some("com.github.Electron"), Some("Ada"))));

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
fn test_chromium_classify_known_electron_bundle_sets_electron() {
    let result = classify_app_label(Some(&label(Some("com.microsoft.VSCode"), None)));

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
fn test_chromium_classify_cef_bundle_sets_cef_and_input_surface() {
    let result = classify_app_label(Some(&label(Some("com.example.cef.App"), None)));

    assert_eq!(
        result,
        AppClassification {
            is_electron: false,
            has_cef: true,
            has_chromium_input_surface: true,
        }
    );
}

#[test]
fn test_chromium_classify_cef_display_name_sets_cef() {
    let result = classify_app_label(Some(&label(None, Some("Ada CEF Shell"))));

    assert_eq!(
        result,
        AppClassification {
            is_electron: false,
            has_cef: true,
            has_chromium_input_surface: true,
        }
    );
}

#[test]
fn test_chromium_classify_browser_bundle_sets_chromium_input_surface_only() {
    let result = classify_app_label(Some(&label(Some("com.google.Chrome"), Some("Chrome"))));

    assert_eq!(
        result,
        AppClassification {
            is_electron: false,
            has_cef: false,
            has_chromium_input_surface: true,
        }
    );
}

#[test]
fn test_chromium_classify_recovered_browser_bundles_and_sub_bundles() {
    let opera = classify_app_label(Some(&label(Some("com.operasoftware.Opera"), Some("Opera"))));
    let edge_helper = classify_app_label(Some(&label(
        Some("com.microsoft.edgemac.helper"),
        Some("Helper"),
    )));
    let lookalike = classify_app_label(Some(&label(
        Some("com.google.ChromiumClone"),
        Some("Clone"),
    )));

    assert_eq!(
        (
            opera.has_chromium_input_surface,
            edge_helper.has_chromium_input_surface,
            lookalike,
        ),
        (true, true, AppClassification::default())
    );
}

#[test]
fn test_chromium_classify_browser_display_name_sets_chromium_input_surface() {
    let result = classify_app_label(Some(&label(None, Some("Microsoft Edge"))));

    assert_eq!(
        result,
        AppClassification {
            is_electron: false,
            has_cef: false,
            has_chromium_input_surface: true,
        }
    );
}

#[test]
fn test_chromium_classify_plain_app_is_all_false() {
    let result = classify_app_label(Some(&label(Some("com.apple.Safari"), Some("Safari"))));

    assert_eq!(result, AppClassification::default());
}

#[test]
fn test_chromium_classify_bare_cef_bundle_part_sets_cef() {
    let result = classify_app_label(Some(&label(Some("com.example.cef"), None)));

    assert!(result.has_cef);
    assert!(result.has_chromium_input_surface);
    assert!(!result.is_electron);
}

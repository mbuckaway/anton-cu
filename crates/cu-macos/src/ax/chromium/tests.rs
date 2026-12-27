// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for Chromium-family classification and priming.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

use cu_core::observation::snapshot::AxSnapshot;
use cu_core::platform::{
    AppClassification, AppLabel, CaptureRequest, NodeAttrs, NodeRef, ObservationProvider,
    PlatformError,
};
use mockall::predicate::eq;

use super::{
    BundleFrameworkInfo, BundleInfoSource, BundleInspection, ChromiumObservation,
    MockBundleInfoSource, SystemBundleInfo, classify_app_label, classify_app_pid,
    inspect_bundle_frameworks,
};

fn frameworks_path(bundle: &str) -> PathBuf {
    PathBuf::from(bundle).join("Contents").join("Frameworks")
}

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

#[test]
fn test_chromium_classify_electron_display_name_sets_electron() {
    let result = classify_app_label(Some(&label(None, Some("Ada Electron"))));

    assert_eq!(
        result,
        AppClassification {
            is_electron: true,
            has_cef: false,
            has_chromium_input_surface: true,
        }
    );
}

fn mock_framework_source(
    bundle: &str,
    entries: Vec<&str>,
    identifier: Option<&str>,
) -> MockBundleInfoSource {
    let bundle_path = PathBuf::from(bundle);
    let mut source = MockBundleInfoSource::new();
    source
        .expect_bundle_url()
        .with(eq(42))
        .times(1)
        .return_const(Some(bundle_path.clone()));
    source
        .expect_directory_entries()
        .with(eq(frameworks_path(bundle)))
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
    source
}

fn mock_missing_bundle_source() -> MockBundleInfoSource {
    let mut source = MockBundleInfoSource::new();
    source
        .expect_bundle_url()
        .with(eq(42))
        .times(1)
        .return_const(None);
    source
}

fn mock_unreadable_listing_source(bundle: &str) -> MockBundleInfoSource {
    let mut source = MockBundleInfoSource::new();
    source
        .expect_bundle_url()
        .with(eq(42))
        .times(1)
        .return_const(Some(PathBuf::from(bundle)));
    source
        .expect_directory_entries()
        .with(eq(frameworks_path(bundle)))
        .times(1)
        .return_const(None);
    source
}

#[test]
fn test_chromium_inspect_bundle_frameworks_electron_entry_sets_electron_only() {
    let directory_entries = |_: &Path| Some(vec!["Electron Framework.framework".to_owned()]);
    let bundle_identifier = |_: &Path| Some("com.example.ada".to_owned());

    let info = inspect_bundle_frameworks(
        Some(Path::new("/Applications/Ada.app")),
        true,
        true,
        &directory_entries,
        &bundle_identifier,
    );

    assert_eq!(
        info,
        BundleFrameworkInfo {
            is_electron: true,
            has_cef: false,
            available: true,
            bundle_identifier: Some("com.example.ada".to_owned()),
        }
    );
}

#[test]
fn test_chromium_inspect_bundle_frameworks_cef_entry_sets_cef_only() {
    let directory_entries =
        |_: &Path| Some(vec!["Chromium Embedded Framework.framework".to_owned()]);
    let bundle_identifier = |_: &Path| None;

    let info = inspect_bundle_frameworks(
        Some(Path::new("/Applications/Ada.app")),
        true,
        true,
        &directory_entries,
        &bundle_identifier,
    );

    assert_eq!(
        info,
        BundleFrameworkInfo {
            is_electron: false,
            has_cef: true,
            available: true,
            bundle_identifier: None,
        }
    );
}

#[test]
fn test_chromium_inspect_bundle_frameworks_both_entries_set_both() {
    let directory_entries = |_: &Path| {
        Some(vec![
            "Electron Framework.framework".to_owned(),
            "Chromium Embedded Framework.framework".to_owned(),
        ])
    };
    let bundle_identifier = |_: &Path| None;

    let info = inspect_bundle_frameworks(
        Some(Path::new("/Applications/Ada.app")),
        true,
        true,
        &directory_entries,
        &bundle_identifier,
    );

    assert_eq!(
        info,
        BundleFrameworkInfo {
            is_electron: true,
            has_cef: true,
            available: true,
            bundle_identifier: None,
        }
    );
}

#[test]
fn test_chromium_inspect_bundle_frameworks_empty_listing_is_available() {
    let directory_entries = |_: &Path| Some(Vec::new());
    let bundle_identifier = |_: &Path| None;

    let info = inspect_bundle_frameworks(
        Some(Path::new("/Applications/Ada.app")),
        true,
        true,
        &directory_entries,
        &bundle_identifier,
    );

    assert_eq!(
        info,
        BundleFrameworkInfo {
            is_electron: false,
            has_cef: false,
            available: true,
            bundle_identifier: None,
        }
    );
}

#[test]
fn test_chromium_inspect_bundle_frameworks_missing_url_is_unavailable() {
    let directory_calls = Cell::new(0_usize);
    let identifier_calls = Cell::new(0_usize);
    let directory_entries = |_: &Path| {
        directory_calls.set(directory_calls.get() + 1);
        Some(vec!["Electron Framework.framework".to_owned()])
    };
    let bundle_identifier = |_: &Path| {
        identifier_calls.set(identifier_calls.get() + 1);
        Some("com.example.ada".to_owned())
    };

    let info = inspect_bundle_frameworks(None, true, true, &directory_entries, &bundle_identifier);

    assert_eq!(
        (info, directory_calls.get(), identifier_calls.get()),
        (BundleFrameworkInfo::default(), 0, 0)
    );
}

#[test]
fn test_chromium_inspect_bundle_frameworks_unreadable_listing_is_unavailable() {
    let identifier_calls = Cell::new(0_usize);
    let directory_entries = |_: &Path| None;
    let bundle_identifier = |_: &Path| {
        identifier_calls.set(identifier_calls.get() + 1);
        Some("com.example.ada".to_owned())
    };

    let info = inspect_bundle_frameworks(
        Some(Path::new("/Applications/Ada.app")),
        true,
        true,
        &directory_entries,
        &bundle_identifier,
    );

    assert_eq!(
        (info, identifier_calls.get()),
        (BundleFrameworkInfo::default(), 0)
    );
}

#[test]
fn test_chromium_inspect_bundle_frameworks_inspect_electron_false_skips_electron() {
    let directory_entries = |_: &Path| Some(vec!["Electron Framework.framework".to_owned()]);
    let bundle_identifier = |_: &Path| None;

    let info = inspect_bundle_frameworks(
        Some(Path::new("/Applications/Ada.app")),
        false,
        true,
        &directory_entries,
        &bundle_identifier,
    );

    assert_eq!(
        info,
        BundleFrameworkInfo {
            is_electron: false,
            has_cef: false,
            available: true,
            bundle_identifier: None,
        }
    );
}

#[test]
fn test_chromium_inspect_bundle_frameworks_inspect_cef_false_skips_cef() {
    let directory_entries =
        |_: &Path| Some(vec!["Chromium Embedded Framework.framework".to_owned()]);
    let bundle_identifier = |_: &Path| None;

    let info = inspect_bundle_frameworks(
        Some(Path::new("/Applications/Ada.app")),
        true,
        false,
        &directory_entries,
        &bundle_identifier,
    );

    assert_eq!(
        info,
        BundleFrameworkInfo {
            is_electron: false,
            has_cef: false,
            available: true,
            bundle_identifier: None,
        }
    );
}

#[test]
fn test_chromium_inspect_bundle_frameworks_requires_exact_entry_names() {
    let directory_entries = |_: &Path| {
        Some(vec![
            "Electron Framework.framework.bak".to_owned(),
            "electron framework.framework".to_owned(),
            "Chromium Embedded Framework.framework.old".to_owned(),
            "Chromium Embedded Framework".to_owned(),
        ])
    };
    let bundle_identifier = |_: &Path| None;

    let info = inspect_bundle_frameworks(
        Some(Path::new("/Applications/Ada.app")),
        true,
        true,
        &directory_entries,
        &bundle_identifier,
    );

    assert_eq!(
        info,
        BundleFrameworkInfo {
            is_electron: false,
            has_cef: false,
            available: true,
            bundle_identifier: None,
        }
    );
}

#[test]
fn test_chromium_inspect_bundle_frameworks_reads_contents_frameworks_directory() {
    let directory_paths = RefCell::new(Vec::new());
    let identifier_paths = RefCell::new(Vec::new());
    let directory_entries = |path: &Path| {
        directory_paths.borrow_mut().push(path.to_path_buf());
        Some(Vec::new())
    };
    let bundle_identifier = |path: &Path| {
        identifier_paths.borrow_mut().push(path.to_path_buf());
        None
    };

    let info = inspect_bundle_frameworks(
        Some(Path::new("/Applications/Ada.app")),
        true,
        true,
        &directory_entries,
        &bundle_identifier,
    );

    assert_eq!(
        (
            info.available,
            directory_paths.borrow().clone(),
            identifier_paths.borrow().clone(),
        ),
        (
            true,
            vec![frameworks_path("/Applications/Ada.app")],
            vec![PathBuf::from("/Applications/Ada.app")],
        )
    );
}

#[test]
fn test_chromium_inspect_bundle_frameworks_resolves_bundle_identifier() {
    let directory_entries = |_: &Path| Some(Vec::new());
    let bundle_identifier = |path: &Path| {
        (path == Path::new("/Applications/Ada.app")).then(|| "com.example.ada".to_owned())
    };

    let info = inspect_bundle_frameworks(
        Some(Path::new("/Applications/Ada.app")),
        true,
        true,
        &directory_entries,
        &bundle_identifier,
    );

    assert_eq!(info.bundle_identifier.as_deref(), Some("com.example.ada"));
}

#[test]
fn test_chromium_classify_app_pid_framework_electron_sets_electron_only() {
    let source = mock_framework_source(
        "/Applications/Ada.app",
        vec!["Electron Framework.framework"],
        Some("com.example.ada"),
    );
    let app = label(Some("com.example.ada"), Some("Ada"));

    let result = classify_app_pid(42, Some(&app), &source);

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
fn test_chromium_classify_app_pid_framework_cef_sets_cef_only() {
    let source = mock_framework_source(
        "/Applications/Ada.app",
        vec!["Chromium Embedded Framework.framework"],
        Some("com.example.ada"),
    );
    let app = label(Some("com.example.ada"), Some("Ada"));

    let result = classify_app_pid(42, Some(&app), &source);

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
fn test_chromium_classify_app_pid_framework_both_sets_both() {
    let source = mock_framework_source(
        "/Applications/Ada.app",
        vec![
            "Electron Framework.framework",
            "Chromium Embedded Framework.framework",
        ],
        Some("com.example.ada"),
    );
    let app = label(Some("com.example.ada"), Some("Ada"));

    let result = classify_app_pid(42, Some(&app), &source);

    assert_eq!(
        result,
        AppClassification {
            is_electron: true,
            has_cef: true,
            has_chromium_input_surface: true,
        }
    );
}

#[test]
fn test_chromium_classify_app_pid_framework_neither_ignores_electron_label_markers() {
    let source = mock_framework_source(
        "/Applications/Ada.app",
        Vec::new(),
        Some("com.github.Electron"),
    );
    let app = label(Some("com.github.Electron"), Some("Ada"));

    let result = classify_app_pid(42, Some(&app), &source);

    assert_eq!(result, AppClassification::default());
}

#[test]
fn test_chromium_classify_app_pid_missing_bundle_url_falls_back_to_label_markers() {
    let source = mock_missing_bundle_source();
    let app = label(Some("com.github.Electron"), Some("Ada"));

    let result = classify_app_pid(42, Some(&app), &source);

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
fn test_chromium_classify_app_pid_unreadable_listing_falls_back_to_label_markers() {
    let source = mock_unreadable_listing_source("/Applications/Ada.app");
    let app = label(Some("com.example.cef.App"), None);

    let result = classify_app_pid(42, Some(&app), &source);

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
fn test_chromium_classify_app_pid_framework_keeps_browser_bundle_match() {
    let source = mock_framework_source(
        "/Applications/Google Chrome.app",
        Vec::new(),
        Some("com.google.Chrome"),
    );
    let app = label(Some("com.google.Chrome"), Some("Chrome"));

    let result = classify_app_pid(42, Some(&app), &source);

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
fn test_chromium_classify_app_pid_framework_uses_source_bundle_identifier_for_browser_match() {
    let source = mock_framework_source(
        "/Applications/Google Chrome.app",
        Vec::new(),
        Some("com.google.Chrome"),
    );

    let result = classify_app_pid(42, None, &source);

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
fn test_chromium_classify_app_pid_framework_keeps_browser_display_name_match() {
    let source = mock_framework_source("/Applications/Edge.app", Vec::new(), None);
    let app = label(None, Some("Microsoft Edge"));

    let result = classify_app_pid(42, Some(&app), &source);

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
fn test_chromium_bundle_inspection_classify_uses_closures() {
    let bundle = PathBuf::from("/Applications/Ada.app");
    let directory_entries = |path: &Path| {
        (path == frameworks_path("/Applications/Ada.app"))
            .then(|| vec!["Chromium Embedded Framework.framework".to_owned()])
    };
    let bundle_identifier = |_: &Path| None;
    let inspection = BundleInspection::new(Some(&bundle), &directory_entries, &bundle_identifier);
    let app = label(Some("com.example.ada"), Some("Ada"));

    let result = inspection.classify(Some(&app));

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
fn test_chromium_system_bundle_info_directory_entries_lists_names()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::TempDir::new()?;
    std::fs::write(directory.path().join("Electron Framework.framework"), b"")?;

    let entries = SystemBundleInfo
        .directory_entries(directory.path())
        .ok_or("directory entries are missing")?;

    assert_eq!(entries, vec!["Electron Framework.framework".to_owned()]);
    Ok(())
}

#[test]
fn test_chromium_system_bundle_info_directory_entries_missing_directory_returns_none()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::TempDir::new()?;
    let missing = directory.path().join("Missing.app");

    let entries = SystemBundleInfo.directory_entries(&missing);

    assert_eq!(entries, None);
    Ok(())
}

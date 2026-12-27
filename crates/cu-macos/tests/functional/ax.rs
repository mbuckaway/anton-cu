// SPDX-License-Identifier: LicenseRef-Proprietary

//! `ax04` and `ax05`: attribute semantics and the system reader timeout.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use cu_core::clock::MockClock;
use cu_core::observation::bounds::{CaptureBounds, MAX_NODES};
use cu_core::observation::snapshot::store::ObservedSnapshotStore;
use cu_core::observation::snapshot::{AxNode, AxSnapshot};
use cu_core::platform::{
    AppClassification, AppLabel, CaptureRequest, MockObservationProvider, MockPermissions,
    MockProcessAndWindows, NodeAttrs, NodeRef, ObservationProvider, PermissionStatus,
};
use cu_core::test_platform::TestPlatform;
use cu_core::tools::get_app_state::{Args, Mode, RunContext, run};
use cu_macos::ax::MAX_DEPTH;
use cu_macos::ax::attrs::{AttributeMap, BULK_ATTRIBUTE_NAMES, RawValue};
use cu_macos::ax::chromium::{BundleInspection, ChromiumObservation};
use cu_macos::ax::read::{
    LIVE_PROVIDER_SETS_MESSAGING_TIMEOUT, LiveProvider, MESSAGING_TIMEOUT_SECONDS,
    SYSTEM_READER_SETS_MESSAGING_TIMEOUT, SystemAXReader,
};
use serde_json::Value;

fn ax_fixture(name: &str) -> Result<String, Box<dyn std::error::Error>> {
    let path = format!(
        "{}/../../fixtures/kimicu-0.7.10/ax/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    Ok(std::fs::read_to_string(path)?)
}

fn map(entries: &[(&str, RawValue)]) -> AttributeMap {
    let mut attributes = AttributeMap::new();
    for (name, value) in entries {
        attributes.insert(*name, value.clone());
    }
    attributes
}

fn string(value: &str) -> RawValue {
    RawValue::String(value.to_owned())
}

#[test]
fn ax04_attribute_semantics() {
    // Arrange
    let attributes = map(&[
        ("AXRole", string("AXWindow")),
        ("AXSubrole", string("AXStandardWindow")),
        ("AXTitle", string("Ada")),
        ("AXValue", string("value")),
        ("AXDescription", string("desc")),
        ("AXHelp", string("help")),
        ("AXURL", RawValue::Url("file:///tmp/app".to_owned())),
        ("AXIdentifier", string("main")),
        ("AXEnabled", RawValue::Bool(true)),
        ("AXFocused", RawValue::Bool(false)),
        ("AXPosition", RawValue::Point([1.0, 2.0])),
        ("AXSize", RawValue::Size([3.0, 4.0])),
        ("AXFrame", RawValue::Rect([9.0, 9.0, 9.0, 9.0])),
        ("AXFullScreen", RawValue::Bool(true)),
    ]);
    let bulk_calls = Cell::new(0_usize);
    let action_calls = Cell::new(0_usize);
    let provider = LiveProvider::with_focus(
        |_: &NodeRef| {
            bulk_calls.set(bulk_calls.get() + 1);
            Some(attributes.clone())
        },
        |_: &NodeRef| {
            action_calls.set(action_calls.get() + 1);
            Some(vec!["AXPress".to_owned(), "AXRaise".to_owned()])
        },
        NodeRef::new(7),
    );

    // Act
    let result = provider.read_node_attrs(&NodeRef::new(7));

    // Assert
    assert_eq!(BULK_ATTRIBUTE_NAMES.len(), 14);
    assert_eq!(
        result,
        Ok(NodeAttrs {
            role: Some("AXWindow".to_owned()),
            subrole: Some("AXStandardWindow".to_owned()),
            title: Some("Ada".to_owned()),
            value: Some("value".to_owned()),
            description: Some("desc".to_owned()),
            help: Some("help".to_owned()),
            url: Some("file:///tmp/app".to_owned()),
            identifier: Some("main".to_owned()),
            enabled: Some(true),
            focused: Some(true),
            position: Some([1.0, 2.0]),
            size: Some([3.0, 4.0]),
            actions: vec!["AXPress".to_owned(), "AXRaise".to_owned()],
            fullscreen: Some(true),
        })
    );
    assert_eq!((bulk_calls.get(), action_calls.get()), (1, 1));
}

#[test]
fn ax05_system_reader_timeout() {
    // Arrange
    let events = RefCell::new(Vec::new());
    let timeout = Cell::new(0.0_f32);
    let reader = SystemAXReader::new(
        |_: &u32, seconds: f32| {
            timeout.set(seconds);
            events.borrow_mut().push("timeout");
        },
        |_: &u32, _: &str| {
            events.borrow_mut().push("single");
            (0, Some(string("unexpected")))
        },
        |_: &u32, _: &[String]| {
            events.borrow_mut().push("multi");
            Some(vec![string("AXButton"), string("AXButtonTitle")])
        },
    );
    let attributes = vec!["AXRole".to_owned(), "AXTitle".to_owned()];

    // Act
    let result = reader.read(&7_u32, &attributes);

    // Assert
    assert_eq!(MESSAGING_TIMEOUT_SECONDS.to_bits(), 0x3e4c_cccd);
    assert_eq!(timeout.get(), 0.2_f32);
    assert_eq!(*events.borrow(), vec!["timeout", "multi"]);
    assert_eq!(
        result,
        Some(map(&[
            ("AXRole", string("AXButton")),
            ("AXTitle", string("AXButtonTitle")),
        ]))
    );
}

#[test]
fn test_system_reader_single_failure_returns_type_5_value() {
    // Arrange
    let reader = SystemAXReader::new(
        |_: &u32, _: f32| {},
        |_: &u32, _: &str| (-25_204, None),
        |_: &u32, _: &[String]| None,
    );

    // Act
    let result = reader.read(&7_u32, &["AXRole".to_owned()]);

    // Assert
    assert_eq!(result, Some(map(&[("AXRole", RawValue::AxError(-25_204))])));
}

fn snapshot() -> AxSnapshot {
    AxSnapshot {
        pid: 42,
        app: "com.example.app".to_owned(),
        node_count: 1,
        nodes: vec![AxNode {
            index: 1,
            depth: 0,
            description: "Example window".to_owned(),
        }],
        ..AxSnapshot::default()
    }
}

#[test]
fn ax10_chromium_flags() {
    // Scenario 1: Chromium-like flags are emitted and priming precedes capture.
    let events: Rc<RefCell<Vec<&'static str>>> = Rc::new(RefCell::new(Vec::new()));
    let classify_events = Rc::clone(&events);
    let prime_events = Rc::clone(&events);
    let capture_events = Rc::clone(&events);
    let flags = AppClassification {
        is_electron: true,
        has_cef: true,
        has_chromium_input_surface: false,
    };
    let provider = ChromiumObservation::new(
        move |_: i32| {
            classify_events.borrow_mut().push("classify");
            flags
        },
        move |_: i32| {
            prime_events.borrow_mut().push("prime");
        },
        move |_: &CaptureRequest| {
            capture_events.borrow_mut().push("capture");
            Ok(snapshot())
        },
    );
    let platform = TestPlatform::new();
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &platform,
        provider: &provider,
        permissions: &platform,
        clock: &platform,
        store: &mut store,
        capture: None,
    };
    let chromium = run(
        context,
        Args {
            pid: Some(42),
            mode: Mode::Ax,
            ..Args::default()
        },
    );

    // Scenario 2: a non-Chromium app skips priming.
    let plain_events: Rc<RefCell<Vec<&'static str>>> = Rc::new(RefCell::new(Vec::new()));
    let plain_classify = Rc::clone(&plain_events);
    let plain_prime = Rc::clone(&plain_events);
    let plain_capture = Rc::clone(&plain_events);
    let plain_provider = ChromiumObservation::new(
        move |_: i32| {
            plain_classify.borrow_mut().push("classify");
            AppClassification::default()
        },
        move |_: i32| {
            plain_prime.borrow_mut().push("prime");
        },
        move |_: &CaptureRequest| {
            plain_capture.borrow_mut().push("capture");
            Ok(snapshot())
        },
    );
    let mut plain_store = ObservedSnapshotStore::new();
    let plain_context = RunContext {
        apps: &platform,
        provider: &plain_provider,
        permissions: &platform,
        clock: &platform,
        store: &mut plain_store,
        capture: None,
    };
    let plain = run(
        plain_context,
        Args {
            pid: Some(42),
            mode: Mode::Ax,
            ..Args::default()
        },
    );

    // Scenario 3: mode=image does no AX classification, priming or capture.
    let image_events: Rc<RefCell<Vec<&'static str>>> = Rc::new(RefCell::new(Vec::new()));
    let image_classify = Rc::clone(&image_events);
    let image_prime = Rc::clone(&image_events);
    let image_capture = Rc::clone(&image_events);
    let image_provider = ChromiumObservation::new(
        move |_: i32| {
            image_classify.borrow_mut().push("classify");
            flags
        },
        move |_: i32| {
            image_prime.borrow_mut().push("prime");
        },
        move |_: &CaptureRequest| {
            image_capture.borrow_mut().push("capture");
            Ok(snapshot())
        },
    );
    let mut image_store = ObservedSnapshotStore::new();
    let image_context = RunContext {
        apps: &platform,
        provider: &image_provider,
        permissions: &platform,
        clock: &platform,
        store: &mut image_store,
        capture: None,
    };
    let image = run(
        image_context,
        Args {
            pid: Some(42),
            mode: Mode::Image,
            ..Args::default()
        },
    );

    assert!(chromium.ok);
    assert!(chromium.is_electron);
    assert!(chromium.has_cef);
    assert!(!chromium.has_chromium_input_surface);
    assert_eq!(
        chromium.snapshot_id.as_deref().map(cu_core::uds::is_uuid),
        Some(true)
    );
    assert_eq!(
        events.borrow().clone(),
        vec!["classify", "prime", "capture"]
    );
    assert!(plain.ok);
    assert!(!plain.is_electron);
    assert!(!plain.has_cef);
    assert!(!plain.has_chromium_input_surface);
    assert_eq!(plain_events.borrow().clone(), vec!["classify", "capture"]);
    assert!(image.ok);
    assert_eq!(image.snapshot_id, None);
    assert_eq!(image.tree_text, "");
    assert!(!image.is_electron);
    assert_eq!(image_events.borrow().len(), 0);
}

#[test]
fn ax02_depth_bound() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let fixture = ax_fixture("depth-bound.json")?;
    let bounds = CaptureBounds::default();

    // Act / Assert
    assert!(fixture.contains("\"max_depth\": 63"));
    assert!(fixture.contains("\"max_nodes\": 4000"));
    assert!(fixture.contains("\"depth_start\": 0"));
    assert!(fixture.contains("#0x3f"));
    assert!(fixture.contains("#0xf9f"));
    assert_eq!(MAX_DEPTH, 63);
    assert_eq!(MAX_NODES, 4_000);
    assert_eq!(bounds.max_depth, 63);
    assert_eq!(bounds.max_nodes, 4_000);
    assert!(bounds.depth_allowed(63));
    assert!(!bounds.depth_allowed(64));
    assert!(bounds.node_allowed(3_999));
    assert!(!bounds.node_allowed(4_000));
    Ok(())
}

#[test]
fn ax06_live_provider_timeout() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let fixture = ax_fixture("liveax-timeout.json")?;

    // Act / Assert
    assert!(fixture.contains("\"sets_axui_element_messaging_timeout\": false"));
    assert!(fixture.contains("\"contains_0_2f_immediate\": false"));
    assert!(fixture.contains("\"timeout_call_or_import_references\": []"));
    assert!(fixture.contains("\"sets_axui_element_messaging_timeout\": true"));
    assert!(fixture.contains("\"timeout_seconds\": 0.2"));
    assert!(fixture.contains("\"timeout_float32_hex\": \"0x3e4ccccd\""));
    assert_eq!(MESSAGING_TIMEOUT_SECONDS.to_bits(), 0x3e4c_cccd);
    let live_sets_timeout = !fixture.contains("\"sets_axui_element_messaging_timeout\": false");
    let system_sets_timeout = fixture.contains("\"sets_axui_element_messaging_timeout\": true");
    assert_eq!(LIVE_PROVIDER_SETS_MESSAGING_TIMEOUT, live_sets_timeout);
    assert_eq!(SYSTEM_READER_SETS_MESSAGING_TIMEOUT, system_sets_timeout);
    Ok(())
}

#[test]
fn ax18_image_mode_publish() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let fixture = ax_fixture("image-mode-publish.json")?;
    let apps = {
        let mut apps = MockProcessAndWindows::new();
        apps.expect_windows().times(1).returning(|| Ok(Vec::new()));
        apps.expect_app_label()
            .withf(|pid| *pid == 42)
            .times(1)
            .returning(|_| {
                Some(AppLabel {
                    bundle_id: Some("com.example.ada".to_owned()),
                    name: Some("Ada".to_owned()),
                })
            });
        apps
    };
    let mut provider = MockObservationProvider::new();
    provider
        .expect_classify_app()
        .withf(|pid| *pid == 42)
        .times(0);
    provider
        .expect_acquire_monitor()
        .withf(|pid| *pid == 42)
        .times(0);
    provider
        .expect_capture_snapshot()
        .withf(|request: &CaptureRequest| request.pid == 42)
        .times(0);
    provider
        .expect_readback_capture()
        .withf(|pid, window| *pid == 42 && window.is_none())
        .times(1)
        .returning(|_, _| Ok(()));
    let mut permissions = MockPermissions::new();
    permissions
        .expect_status()
        .times(1)
        .returning(|| PermissionStatus {
            accessibility: true,
            screen_recording: true,
        });
    let clock = MockClock::new();
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &apps,
        provider: &provider,
        permissions: &permissions,
        clock: &clock,
        store: &mut store,
        capture: None,
    };

    // Act
    let result = run(
        context,
        Args {
            pid: Some(42),
            mode: Mode::Image,
            ..Args::default()
        },
    );

    // Assert
    assert!(result.ok);
    assert_eq!(result.snapshot_id, None);
    assert_eq!(result.tree_text, "");
    assert_eq!(store.entry(42), None);
    assert_eq!(store.page_lease(), None);
    assert!(fixture.contains("publish/store step is skipped"));
    assert!(fixture.contains("no cached indexes are registered"));
    assert!(fixture.contains("\"mode_image_leaves_prior_snapshot_or_index_usable\": null"));
    assert!(fixture.contains("\"handler_observed\": false"));
    assert!(fixture.contains("U-25 / ax18"));
    Ok(())
}

#[test]
fn ax10_bundle_frameworks() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let fixture: Value = serde_json::from_str(&ax_fixture("bundle-frameworks.json")?)?;
    let cases = fixture["cases"]
        .as_array()
        .ok_or_else(|| "fixture cases array is missing".to_owned())?;

    // Act
    let outcomes = cases
        .iter()
        .map(bundle_case_outcome)
        .collect::<Result<Vec<_>, _>>()?;

    // Assert
    assert_eq!(
        outcomes
            .iter()
            .map(|(actual, _expected)| *actual)
            .collect::<Vec<_>>(),
        outcomes
            .iter()
            .map(|(_actual, expected)| *expected)
            .collect::<Vec<_>>()
    );
    Ok(())
}

fn bundle_case_outcome(
    case: &Value,
) -> Result<(AppClassification, AppClassification), Box<dyn std::error::Error>> {
    Ok((bundle_case_classification(case), bundle_case_expected(case)))
}

fn bundle_case_classification(case: &Value) -> AppClassification {
    let bundle_url = optional_string(&case["bundle_url"]).map(PathBuf::from);
    let entries = case["directory_entries"].as_array().map(|items| {
        items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect::<Vec<_>>()
    });
    let identifier = optional_string(&case["bundle_identifier"]);
    let directory_entries = |_: &Path| entries.clone();
    let bundle_identifier = |_: &Path| identifier.clone();
    let inspection = BundleInspection::new(
        bundle_url.as_deref(),
        &directory_entries,
        &bundle_identifier,
    );
    let label = AppLabel {
        bundle_id: optional_string(&case["label"]["bundle_id"]),
        name: optional_string(&case["label"]["name"]),
    };
    inspection.classify(Some(&label))
}

fn bundle_case_expected(case: &Value) -> AppClassification {
    let expected = &case["expected"];
    AppClassification {
        is_electron: expected["is_electron"].as_bool().unwrap_or_default(),
        has_cef: expected["has_cef"].as_bool().unwrap_or_default(),
        has_chromium_input_surface: expected["has_chromium_input_surface"]
            .as_bool()
            .unwrap_or_default(),
    }
}

fn optional_string(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

#[test]
fn test_system_reader_multi_failure_drops_the_value() {
    // Arrange
    let single_calls = Cell::new(0_usize);
    let reader = SystemAXReader::new(
        |_: &u32, _: f32| {},
        |_: &u32, _: &str| {
            single_calls.set(single_calls.get() + 1);
            (0, Some(string("unexpected")))
        },
        |_: &u32, _: &[String]| None,
    );

    // Act
    let result = reader.read(&7_u32, &["AXRole".to_owned(), "AXTitle".to_owned()]);

    // Assert
    assert_eq!(result, None);
    assert_eq!(single_calls.get(), 0);
}

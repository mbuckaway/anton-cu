// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the recording filter and surface classifier (RT79).

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

use super::{FilterError, RecordDisposition, RecordFilter};
use crate::record::event::{
    BrowserEvidence, EventApp, EventKind, EventSource, EventSurface, EventWindow, RecordedEvent,
    SuppressionReason, TargetIdentity,
};

type TestError = Box<dyn std::error::Error>;
type TestResult = Result<(), TestError>;

fn fixture(name: &str) -> Result<Value, TestError> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/kimicu-0.7.10/recording")
        .join(name);
    let text = fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn fixture_strings(value: &Value) -> Result<Vec<String>, TestError> {
    value
        .as_array()
        .ok_or_else(|| io::Error::other("fixture value is not an array"))?
        .iter()
        .map(|entry| {
            entry
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| io::Error::other("fixture entry is not a string").into())
        })
        .collect()
}

fn fixture_hex_keys(value: &Value) -> Result<Vec<u8>, TestError> {
    let object = value
        .as_object()
        .ok_or_else(|| io::Error::other("fixture value is not an object"))?;
    let mut raw = object
        .keys()
        .map(|key| {
            key.strip_prefix("0x")
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
                .ok_or_else(|| io::Error::other(format!("fixture key {key} is not hex")))
        })
        .collect::<Result<Vec<u8>, io::Error>>()?;
    raw.sort_unstable();
    Ok(raw)
}

fn owned(slice: &[&str]) -> Vec<String> {
    slice.iter().map(|value| (*value).to_owned()).collect()
}

fn temp_root(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "anton-cu-record-filter-{label}-{}-{serial}",
        std::process::id()
    ))
}

fn app(bundle: &str, name: &str) -> EventApp {
    EventApp {
        bundle_identifier: Some(bundle.to_owned()),
        name: Some(name.to_owned()),
    }
}

fn window(title: Option<&str>, url: Option<&str>) -> EventWindow {
    EventWindow {
        title: title.map(str::to_owned),
        url: url.map(str::to_owned),
    }
}

fn event_with(
    kind: EventKind,
    pid: Option<i32>,
    app: Option<EventApp>,
    window: Option<EventWindow>,
) -> RecordedEvent {
    let mut event = RecordedEvent::new(kind, EventSource::EventTap, 1);
    if let Some(pid) = pid {
        event.target = Some(TargetIdentity {
            pid: Some(pid),
            ..TargetIdentity::default()
        });
    }
    event.app = app;
    event.window = window;
    event
}

fn default_filter() -> RecordFilter {
    RecordFilter {
        excluded_applications: BTreeSet::from(["com.example.excluded".to_owned()]),
        excluded_url_domains: vec!["excluded.example".to_owned(), "example.com".to_owned()],
        blocked_url_domains: vec!["blocked.example".to_owned(), "sub.example.com".to_owned()],
        exclude_private_browsing: true,
        recorder_pid: Some(4242),
    }
}

fn disposition_for_title(
    filter: &RecordFilter,
    browser: &EventApp,
    title: &str,
) -> RecordDisposition {
    filter.disposition_pid_app_window(
        Some(7),
        Some(browser),
        Some(&window(Some(title), Some("https://example.org/"))),
    )
}

fn classify_all_external_browsers(ids: &Value) -> TestResult {
    let bundle_ids = fixture_strings(ids)?;
    assert_eq!(bundle_ids.len(), 24);
    for bundle_id in &bundle_ids {
        let app = EventApp {
            bundle_identifier: Some(bundle_id.clone()),
            name: None,
        };
        assert_eq!(
            EventSurface::classify(Some(&app), Some(&window(Some("Window"), None))),
            EventSurface::WebExternal
        );
    }
    Ok(())
}

fn classify_all_kimi_work(ids: &Value) -> TestResult {
    let bundle_ids = fixture_strings(ids)?;
    assert_eq!(bundle_ids.len(), 2);
    for bundle_id in &bundle_ids {
        let app = EventApp {
            bundle_identifier: Some(bundle_id.clone()),
            name: None,
        };
        let web_page = window(Some("Kimi"), Some("https://kimi.example/chat"));
        assert_eq!(
            EventSurface::classify(Some(&app), Some(&web_page)),
            EventSurface::WebInApp
        );
    }
    Ok(())
}

fn standard_excludes_all_system_applications(ids: &Value) -> TestResult {
    let bundle_ids = fixture_strings(ids)?;
    assert_eq!(bundle_ids.len(), 8);
    let filter = RecordFilter::standard();
    for bundle_id in &bundle_ids {
        assert!(filter.excluded_applications.contains(bundle_id));
    }
    Ok(())
}

#[test]
fn rec06_filter_fields() {
    // Arrange
    let excluded_applications = BTreeSet::from(["com.example.blocked".to_owned()]);
    let excluded_url_domains = vec!["excluded.example".to_owned()];
    let blocked_url_domains = vec!["blocked.example".to_owned()];
    let filter = RecordFilter {
        excluded_applications: excluded_applications.clone(),
        excluded_url_domains: excluded_url_domains.clone(),
        blocked_url_domains: blocked_url_domains.clone(),
        exclude_private_browsing: true,
        recorder_pid: Some(4242),
    };
    let example = app("com.example.app", "Example");
    let main = window(Some("Main"), Some("https://example.org/"));
    let started_event = event_with(
        EventKind::SessionStarted,
        Some(7),
        Some(example.clone()),
        Some(main.clone()),
    );
    let ended_event = event_with(
        EventKind::SessionEnded,
        Some(7),
        Some(example.clone()),
        Some(main.clone()),
    );
    let recordable_event = event_with(EventKind::MouseClick, Some(7), Some(example), Some(main));

    // Act
    let fields = (
        filter.excluded_applications.clone(),
        filter.excluded_url_domains.clone(),
        filter.blocked_url_domains.clone(),
        filter.exclude_private_browsing,
        filter.recorder_pid,
    );
    let started = filter.disposition(&started_event);
    let ended = filter.disposition(&ended_event);
    let recordable = filter.disposition(&recordable_event);

    // Assert
    assert_eq!(
        fields,
        (
            excluded_applications,
            excluded_url_domains,
            blocked_url_domains,
            true,
            Some(4242),
        )
    );
    assert_eq!(started, RecordDisposition::SESSION_BOUNDARY);
    assert_eq!(ended, RecordDisposition::SESSION_BOUNDARY);
    assert!(!started.is_recorded());
    assert!(!ended.is_recorded());
    assert!(recordable.is_recorded());
    assert_eq!(recordable, RecordDisposition::RECORD);
}

#[test]
fn rec07_disposition_order() -> TestResult {
    // Arrange
    let fixture = fixture("disposition-map.json")?;
    let observed = &fixture["observed"];
    let filter = default_filter();
    let excluded_app = app("com.example.excluded", "Excluded");
    let browser = app("com.apple.Safari", "Safari");
    let normal_window = window(Some("Example - Safari"), Some("https://example.org/"));
    let private_window = window(Some("Incognito - New Tab"), Some("https://example.org/"));

    // Act and Assert: the recovered raw constants, case names and reason strings.
    assert_eq!(
        fixture_hex_keys(&observed["return_constants_0x1001f0660_path"])?,
        RecordDisposition::RECOVERED_RAW_VALUES.to_vec()
    );
    assert_eq!(
        fixture_strings(&observed["reflection_case_names"])?,
        owned(&RecordDisposition::REFLECTION_CASE_NAMES)
    );
    let reason_strings = SuppressionReason::ALL
        .iter()
        .map(|reason| reason.as_str().to_owned())
        .collect::<Vec<String>>();
    assert_eq!(
        fixture_strings(&observed["suppression_reason_raw_strings"])?,
        reason_strings
    );

    // Act and Assert: reason() decodes bits 6-7 and the payload bits.
    assert_eq!(
        RecordDisposition::from_raw(0x00).reason(),
        Some(SuppressionReason::ApplicationExcluded)
    );
    assert_eq!(
        RecordDisposition::from_raw(0x01).reason(),
        Some(SuppressionReason::PrivateBrowsingExcluded)
    );
    assert_eq!(
        RecordDisposition::from_raw(0x02).reason(),
        Some(SuppressionReason::UrlExcluded)
    );
    assert_eq!(
        RecordDisposition::from_raw(0x43).reason(),
        Some(SuppressionReason::UrlPolicyBlocked)
    );
    assert_eq!(
        RecordDisposition::from_raw(0x80).reason(),
        Some(SuppressionReason::BrowserCapturePrivatePageExcluded)
    );
    assert_eq!(
        RecordDisposition::from_raw(0xc0).reason(),
        Some(SuppressionReason::BrowserCapturePrivatePageExcluded)
    );
    assert_eq!(RecordDisposition::from_raw(0x3f).reason(), None);
    assert_eq!(RecordDisposition::from_raw(0x7f).reason(), None);
    assert!(!RecordDisposition::from_raw(0x00).is_recorded());
    assert!(!RecordDisposition::from_raw(0x43).is_recorded());
    assert!(RecordDisposition::from_raw(0x80).is_recorded());
    assert_eq!(RecordDisposition::from_raw(0x43).raw(), 0x43);
    assert_eq!(RecordDisposition::SESSION_BOUNDARY.raw(), 0x80);

    // Act and Assert: own pid precedes every app, URL and marker rule.
    assert_eq!(
        filter.disposition_pid_app_window(
            Some(4242),
            Some(&excluded_app),
            Some(&window(
                Some("Incognito"),
                Some("https://blocked.example/x")
            ))
        ),
        RecordDisposition::APPLICATION_EXCLUDED
    );
    assert_eq!(
        filter.disposition_pid_app_window(
            Some(4242),
            Some(&browser),
            Some(&window(
                Some("Incognito"),
                Some("https://blocked.example/x")
            ))
        ),
        RecordDisposition::APPLICATION_EXCLUDED
    );

    // Act and Assert: own pid is exact by pid, not by app name or bundle id.
    let recorder_app = app(RecordFilter::recorder_bundle_id(), "Anton-CU");
    assert_eq!(
        filter.disposition_pid_app_window(Some(7), Some(&recorder_app), Some(&normal_window)),
        RecordDisposition::RECORD
    );
    let no_pid = RecordFilter {
        recorder_pid: None,
        ..filter.clone()
    };
    assert_eq!(
        no_pid.disposition_pid_app_window(Some(4242), Some(&browser), Some(&normal_window)),
        RecordDisposition::RECORD
    );

    // Act and Assert: excluded app precedes the URL and marker rules.
    assert_eq!(
        filter.disposition_pid_app_window(
            Some(7),
            Some(&excluded_app),
            Some(&window(
                Some("Incognito"),
                Some("https://blocked.example/x")
            ))
        ),
        RecordDisposition::APPLICATION_EXCLUDED
    );

    // Act and Assert: excluded URL domain precedes blocked URL domain and marker.
    assert_eq!(
        filter.disposition_pid_app_window(
            Some(7),
            Some(&browser),
            Some(&window(
                Some("Incognito"),
                Some("https://sub.example.com/x")
            ))
        ),
        RecordDisposition::URL_EXCLUDED
    );
    assert_eq!(
        filter.disposition_pid_app_window(
            Some(7),
            Some(&browser),
            Some(&window(
                Some("Example"),
                Some("https://Sub.EXCLUDED.EXAMPLE/x")
            ))
        ),
        RecordDisposition::URL_EXCLUDED
    );

    // Act and Assert: blocked URL domain precedes missing app and marker.
    let blocked_only = RecordFilter {
        excluded_url_domains: Vec::new(),
        ..filter.clone()
    };
    assert_eq!(
        blocked_only.disposition_pid_app_window(
            Some(7),
            None,
            Some(&window(
                Some("Incognito"),
                Some("https://blocked.example/x")
            ))
        ),
        RecordDisposition::URL_POLICY_BLOCKED
    );
    assert_eq!(
        blocked_only.disposition_pid_app_window(
            Some(7),
            Some(&browser),
            Some(&window(
                Some("Normal"),
                Some("https://Sub.BLOCKED.EXAMPLE/x")
            ))
        ),
        RecordDisposition::URL_POLICY_BLOCKED
    );

    // Act and Assert: missing app precedes private browsing and marker rules.
    assert_eq!(
        filter.disposition_pid_app_window(Some(7), None, Some(&private_window)),
        RecordDisposition::RECORD
    );
    let name_only = EventApp {
        bundle_identifier: None,
        name: Some("Safari".to_owned()),
    };
    assert_eq!(
        filter.disposition_pid_app_window(Some(7), Some(&name_only), Some(&private_window)),
        RecordDisposition::RECORD
    );

    // Act and Assert: private browsing off precedes non-browser and marker rules.
    let private_off = RecordFilter {
        exclude_private_browsing: false,
        ..filter.clone()
    };
    assert_eq!(
        private_off.disposition_pid_app_window(Some(7), Some(&browser), Some(&private_window)),
        RecordDisposition::RECORD
    );

    // Act and Assert: non-external-browser precedes the marker rule.
    let other = app("com.example.other", "Other");
    assert_eq!(
        filter.disposition_pid_app_window(Some(7), Some(&other), Some(&private_window)),
        RecordDisposition::RECORD
    );

    // Act and Assert: private-window marker suppresses, missing title and default record.
    assert_eq!(
        filter.disposition_pid_app_window(Some(7), Some(&browser), Some(&private_window)),
        RecordDisposition::PRIVATE_BROWSING_EXCLUDED
    );
    assert_eq!(
        filter.disposition_pid_app_window(Some(7), Some(&browser), None),
        RecordDisposition::RECORD
    );
    assert_eq!(
        filter.disposition_pid_app_window(
            Some(7),
            Some(&browser),
            Some(&window(None, Some("https://example.org/")))
        ),
        RecordDisposition::RECORD
    );
    assert_eq!(
        filter.disposition_pid_app_window(Some(7), Some(&browser), Some(&normal_window)),
        RecordDisposition::RECORD
    );

    // Act and Assert: disposition(for:) reads the target pid and delegates.
    let own_pid_event = event_with(
        EventKind::MouseClick,
        Some(4242),
        Some(browser.clone()),
        Some(private_window.clone()),
    );
    let browser_event = event_with(
        EventKind::MouseClick,
        Some(7),
        Some(browser.clone()),
        Some(private_window.clone()),
    );
    let recorded_event = event_with(
        EventKind::MouseClick,
        Some(7),
        Some(browser),
        Some(normal_window),
    );
    assert_eq!(
        filter.disposition(&own_pid_event),
        RecordDisposition::APPLICATION_EXCLUDED
    );
    assert_eq!(
        filter.disposition(&browser_event),
        RecordDisposition::PRIVATE_BROWSING_EXCLUDED
    );
    assert_eq!(
        filter.disposition(&recorded_event),
        RecordDisposition::RECORD
    );
    Ok(())
}

#[test]
fn rec08_private_browsing_and_surfaces() -> TestResult {
    // Arrange
    let fixture = fixture("filter-defaults.json")?;
    let observed = &fixture["observed"];
    let filter = RecordFilter::standard();
    let safari = app("com.apple.Safari", "Safari");
    let normal_window = window(Some("Normal Title"), Some("https://example.org/"));

    // Act and Assert: the fixture defaults match the recovered preset lists.
    assert_eq!(
        fixture_strings(&observed["private_window_markers"])?,
        owned(RecordFilter::private_window_markers())
    );
    assert_eq!(RecordFilter::private_window_markers().len(), 4);
    assert_eq!(
        fixture_strings(&observed["external_browser_bundle_ids"])?,
        owned(EventSurface::external_browser_bundle_ids())
    );
    assert_eq!(EventSurface::external_browser_bundle_ids().len(), 24);
    assert_eq!(
        fixture_strings(&observed["kimi_work_bundle_ids"])?,
        owned(EventSurface::kimi_work_bundle_ids())
    );
    assert_eq!(
        EventSurface::kimi_work_bundle_ids().len(),
        fixture_strings(&observed["kimi_work_bundle_ids"])?.len()
    );
    assert_eq!(
        EventSurface::kimi_work_bundle_id(),
        observed["kimi_work_bundle_id"]
            .as_str()
            .ok_or_else(|| io::Error::other("fixture lacks kimi_work_bundle_id"))?
    );
    assert_eq!(
        RecordFilter::recorder_bundle_id(),
        "io.github.mbuckaway.anton-cu"
    );
    assert_ne!(
        Some(RecordFilter::recorder_bundle_id()),
        observed["recorder_bundle_id"].as_str()
    );
    assert_eq!(
        fixture_strings(&observed["system_excluded_applications"])?,
        owned(RecordFilter::system_excluded_applications())
    );
    assert_eq!(RecordFilter::system_excluded_applications().len(), 8);
    classify_all_external_browsers(&observed["external_browser_bundle_ids"])?;
    classify_all_kimi_work(&observed["kimi_work_bundle_ids"])?;
    standard_excludes_all_system_applications(&observed["system_excluded_applications"])?;

    // Act and Assert: every English marker suppresses an external browser title.
    assert_eq!(
        disposition_for_title(&filter, &safari, "New INCognito Window"),
        RecordDisposition::PRIVATE_BROWSING_EXCLUDED
    );
    assert_eq!(
        disposition_for_title(&filter, &safari, "InPrivate - Edge"),
        RecordDisposition::PRIVATE_BROWSING_EXCLUDED
    );
    assert_eq!(
        disposition_for_title(&filter, &safari, "Private Browsing - Firefox"),
        RecordDisposition::PRIVATE_BROWSING_EXCLUDED
    );
    assert_eq!(
        disposition_for_title(&filter, &safari, "Private Window - Safari"),
        RecordDisposition::PRIVATE_BROWSING_EXCLUDED
    );

    // Act and Assert: the surface classifier and predicates.
    let kimi_work = app("com.moonshot.kimichat", "Kimi");
    let web_page = window(Some("Kimi"), Some("https://kimi.example/chat"));
    let native_page = window(Some("Kimi"), Some("about:blank"));
    assert_eq!(
        EventSurface::classify(Some(&safari), Some(&web_page)),
        EventSurface::WebExternal
    );
    assert_eq!(
        EventSurface::classify(Some(&safari), Some(&native_page)),
        EventSurface::WebExternal
    );
    assert_eq!(
        EventSurface::classify(Some(&kimi_work), Some(&web_page)),
        EventSurface::WebInApp
    );
    assert_eq!(
        EventSurface::classify(Some(&kimi_work), Some(&native_page)),
        EventSurface::Native
    );
    assert_eq!(
        EventSurface::classify(Some(&kimi_work), None),
        EventSurface::Native
    );
    assert_eq!(
        EventSurface::classify(Some(&app("com.example.other", "Other")), Some(&web_page)),
        EventSurface::Native
    );
    assert_eq!(
        EventSurface::classify(None, Some(&web_page)),
        EventSurface::Native
    );
    assert!(EventSurface::is_kimi_work(Some("com.moonshot.kimichat")));
    assert!(EventSurface::is_kimi_work(Some(
        "com.moonshot.kimichat.beta"
    )));
    assert!(!EventSurface::is_kimi_work(Some("com.example.other")));
    assert!(!EventSurface::is_kimi_work(None));
    assert!(EventSurface::is_http_page_url(Some(
        "https://example.com/path"
    )));
    assert!(EventSurface::is_http_page_url(Some("http://example.com")));
    assert!(EventSurface::is_http_page_url(Some(
        "HTTPS://Example.COM/path"
    )));
    assert!(!EventSurface::is_http_page_url(None));
    assert!(!EventSurface::is_http_page_url(Some("file:///tmp/x")));
    assert!(!EventSurface::is_http_page_url(Some("https://")));
    assert!(!EventSurface::is_http_page_url(Some("example.com")));

    // Act and Assert: OPEN-6 fail-closed with an empty marker list.
    let fail_closed =
        filter.disposition_with_markers(Some(7), Some(&safari), Some(&normal_window), &[]);
    assert!(!fail_closed.is_recorded());
    assert_eq!(fail_closed, RecordDisposition::PRIVATE_BROWSING_EXCLUDED);
    assert_eq!(
        fail_closed.reason(),
        Some(SuppressionReason::PrivateBrowsingExcluded)
    );
    Ok(())
}

#[test]
fn test_filter_standard_uses_system_exclusions_and_private_browsing() {
    // Arrange
    let filter = RecordFilter::standard();

    // Act
    let fields = (
        filter.excluded_applications.len(),
        filter.excluded_url_domains.len(),
        filter.blocked_url_domains.len(),
        filter.exclude_private_browsing,
        filter.recorder_pid,
    );

    // Assert
    assert_eq!(
        fields,
        (
            RecordFilter::system_excluded_applications().len(),
            0,
            0,
            true,
            None,
        )
    );
}

#[test]
fn test_filter_load_reads_local_config_file() -> TestResult {
    // Arrange
    let root = temp_root("load");
    fs::create_dir_all(&root)?;
    let path = root.join("capture-filter.json");
    fs::write(
        &path,
        r#"{
            "excludedApplications": ["com.example.blocked", "com.example.other"],
            "excludedURLDomains": ["excluded.example"],
            "blockedURLDomains": ["blocked.example"],
            "excludePrivateBrowsing": false,
            "recorderPID": 4242,
            "ignoredKey": true
        }"#,
    )?;

    // Act
    let filter = RecordFilter::load(&path)?;

    // Assert
    assert_eq!(
        filter.excluded_applications,
        BTreeSet::from([
            "com.example.blocked".to_owned(),
            "com.example.other".to_owned(),
        ])
    );
    assert_eq!(filter.excluded_url_domains, vec!["excluded.example"]);
    assert_eq!(filter.blocked_url_domains, vec!["blocked.example"]);
    assert!(!filter.exclude_private_browsing);
    assert_eq!(filter.recorder_pid, Some(4242));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_filter_load_empty_config_uses_standard_defaults() -> TestResult {
    // Arrange
    let root = temp_root("load-empty");
    fs::create_dir_all(&root)?;
    let path = root.join("capture-filter.json");
    fs::write(&path, "{}")?;

    // Act
    let filter = RecordFilter::load(&path)?;

    // Assert
    assert_eq!(filter, RecordFilter::standard());
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_filter_load_missing_file_returns_read_failed() {
    // Arrange
    let path = temp_root("load-missing").join("capture-filter.json");

    // Act
    let result = RecordFilter::load(&path);

    // Assert
    assert_eq!(result, Err(FilterError::ReadFailed));
}

#[test]
fn test_filter_load_invalid_json_returns_parse_failed() -> TestResult {
    // Arrange
    let root = temp_root("load-invalid");
    fs::create_dir_all(&root)?;
    let path = root.join("capture-filter.json");
    fs::write(&path, "{not json")?;

    // Act
    let result = RecordFilter::load(&path);

    // Assert
    assert_eq!(result, Err(FilterError::ParseFailed));
    fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn test_filter_default_config_url_uses_state_root() {
    // Arrange
    let expected = Path::new("Library")
        .join("Application Support")
        .join("AntonCU")
        .join("recordings")
        .join("capture-filter.json");

    // Act
    let url = RecordFilter::default_config_url();

    // Assert
    assert!(url.ends_with(&expected));
}

#[test]
fn test_filter_url_domain_requires_dot_boundary() {
    // Arrange
    let filter = default_filter();
    let browser = app("com.apple.Safari", "Safari");
    let window = window(Some("Example"), Some("https://notexcluded.example/x"));

    // Act
    let disposition = filter.disposition_pid_app_window(Some(7), Some(&browser), Some(&window));

    // Assert
    assert_eq!(disposition, RecordDisposition::RECORD);
}

#[test]
fn test_filter_browser_incognito_evidence_suppressed() {
    // Arrange
    let filter = default_filter();
    let browser = app("com.apple.Safari", "Safari");
    let mut event = event_with(
        EventKind::MouseClick,
        Some(7),
        Some(browser),
        Some(window(Some("Normal"), Some("https://example.org/"))),
    );
    event.browser = Some(BrowserEvidence(json!({"incognito": true})));

    // Act
    let disposition = filter.disposition(&event);

    // Assert
    assert_eq!(disposition, RecordDisposition::PRIVATE_BROWSING_EXCLUDED);
}

#[test]
fn test_filter_browser_incognito_respects_exclude_private_browsing() {
    // Arrange
    let filter = RecordFilter {
        exclude_private_browsing: false,
        ..default_filter()
    };
    let browser = app("com.apple.Safari", "Safari");
    let mut event = event_with(
        EventKind::MouseClick,
        Some(7),
        Some(browser),
        Some(window(Some("Normal"), Some("https://example.org/"))),
    );
    event.browser = Some(BrowserEvidence(json!({"incognito": true})));

    // Act
    let disposition = filter.disposition(&event);

    // Assert
    assert_eq!(disposition, RecordDisposition::RECORD);
}

#[test]
fn test_event_surface_is_http_page_url_handles_host_forms() {
    // Act and Assert
    assert!(EventSurface::is_http_page_url(Some("https://example.com")));
    assert!(EventSurface::is_http_page_url(Some(
        "https://user:pass@example.com/path"
    )));
    assert!(EventSurface::is_http_page_url(Some(
        "https://example.com:8443/path"
    )));
    assert!(EventSurface::is_http_page_url(Some(
        "https://[::1]:8080/path"
    )));
    assert!(EventSurface::is_http_page_url(Some(
        "http://example.com?q=1"
    )));
    assert!(!EventSurface::is_http_page_url(Some(
        "https://example.com:/path"
    )));
    assert!(!EventSurface::is_http_page_url(Some(
        "https://example.com:abc/path"
    )));
    assert!(!EventSurface::is_http_page_url(Some("https://:8443/path")));
    assert!(!EventSurface::is_http_page_url(Some("https:///path")));
    assert!(!EventSurface::is_http_page_url(Some("http://")));
}

#[test]
fn test_filter_missing_pid_with_recorder_pid_records() {
    // Arrange
    let filter = default_filter();
    let browser = app("com.apple.Safari", "Safari");
    let window = window(Some("Normal"), Some("https://example.org/"));

    // Act
    let disposition = filter.disposition_pid_app_window(None, Some(&browser), Some(&window));

    // Assert
    assert_eq!(disposition, RecordDisposition::RECORD);
}

#[test]
fn test_filter_error_display_matches_variant() {
    // Act
    let messages = (
        FilterError::ReadFailed.to_string(),
        FilterError::ParseFailed.to_string(),
    );

    // Assert
    assert_eq!(
        messages,
        (
            "the recording filter config could not be read".to_owned(),
            "the recording filter config is not valid JSON".to_owned(),
        )
    );
}

#[test]
fn test_filter_empty_title_records_external_browser() {
    // Arrange
    let filter = default_filter();
    let browser = app("com.apple.Safari", "Safari");
    let window = window(Some(""), Some("https://example.org/"));

    // Act
    let disposition = filter.disposition_pid_app_window(Some(7), Some(&browser), Some(&window));

    // Assert
    assert_eq!(disposition, RecordDisposition::RECORD);
}

#[test]
fn test_filter_window_without_url_records() {
    // Arrange
    let filter = default_filter();
    let browser = app("com.apple.Safari", "Safari");
    let window = window(Some("Normal"), None);

    // Act
    let disposition = filter.disposition_pid_app_window(Some(7), Some(&browser), Some(&window));

    // Assert
    assert_eq!(disposition, RecordDisposition::RECORD);
}

#[test]
fn test_filter_url_without_host_does_not_match_domains() {
    // Arrange
    let filter = default_filter();
    let browser = app("com.apple.Safari", "Safari");
    let window = window(Some("Normal"), Some("not-a-url"));

    // Act
    let disposition = filter.disposition_pid_app_window(Some(7), Some(&browser), Some(&window));

    // Assert
    assert_eq!(disposition, RecordDisposition::RECORD);
}

#[test]
fn test_filter_domain_entry_accepts_url_form() {
    // Arrange
    let filter = RecordFilter {
        excluded_url_domains: vec!["https://Excluded.Example/path".to_owned()],
        ..default_filter()
    };
    let browser = app("com.apple.Safari", "Safari");
    let window = window(Some("Normal"), Some("https://sub.excluded.example/page"));

    // Act
    let disposition = filter.disposition_pid_app_window(Some(7), Some(&browser), Some(&window));

    // Assert
    assert_eq!(disposition, RecordDisposition::URL_EXCLUDED);
}

#[test]
fn test_filter_invalid_url_domain_entry_does_not_match() {
    // Arrange
    let filter = RecordFilter {
        excluded_url_domains: vec!["https://".to_owned()],
        ..default_filter()
    };
    let browser = app("com.apple.Safari", "Safari");
    let window = window(Some("Normal"), Some("https://example.org/"));

    // Act
    let disposition = filter.disposition_pid_app_window(Some(7), Some(&browser), Some(&window));

    // Assert
    assert_eq!(disposition, RecordDisposition::RECORD);
}

#[test]
fn test_filter_empty_domain_entry_does_not_match() {
    // Arrange
    let filter = RecordFilter {
        excluded_url_domains: vec![String::new()],
        blocked_url_domains: vec![".".to_owned()],
        ..default_filter()
    };
    let browser = app("com.apple.Safari", "Safari");
    let window = window(Some("Normal"), Some("https://example.org/"));

    // Act
    let disposition = filter.disposition_pid_app_window(Some(7), Some(&browser), Some(&window));

    // Assert
    assert_eq!(disposition, RecordDisposition::RECORD);
}

#[test]
fn test_filter_disposition_without_target_pid_uses_none() {
    // Arrange
    let filter = default_filter();
    let browser = app("com.apple.Safari", "Safari");
    let event = event_with(
        EventKind::MouseClick,
        None,
        Some(browser),
        Some(window(
            Some("Incognito Window"),
            Some("https://example.org/"),
        )),
    );

    // Act
    let disposition = filter.disposition(&event);

    // Assert
    assert_eq!(disposition, RecordDisposition::PRIVATE_BROWSING_EXCLUDED);
}

#[test]
fn test_filter_browser_incognito_false_records() {
    // Arrange
    let filter = default_filter();
    let browser = app("com.apple.Safari", "Safari");
    let mut event = event_with(
        EventKind::MouseClick,
        Some(7),
        Some(browser),
        Some(window(Some("Normal"), Some("https://example.org/"))),
    );
    event.browser = Some(BrowserEvidence(json!({"incognito": false})));

    // Act
    let disposition = filter.disposition(&event);

    // Assert
    assert_eq!(disposition, RecordDisposition::RECORD);
}

#[test]
fn test_filter_browser_evidence_without_incognito_records() {
    // Arrange
    let filter = default_filter();
    let browser = app("com.apple.Safari", "Safari");
    let mut event = event_with(
        EventKind::MouseClick,
        Some(7),
        Some(browser),
        Some(window(Some("Normal"), Some("https://example.org/"))),
    );
    event.browser = Some(BrowserEvidence(json!({"association": "matched"})));

    // Act
    let disposition = filter.disposition(&event);

    // Assert
    assert_eq!(disposition, RecordDisposition::RECORD);
}

#[test]
fn test_filter_fail_closed_marker_list_suppresses_missing_title() {
    // Arrange
    let filter = RecordFilter::standard();
    let safari = app("com.apple.Safari", "Safari");

    // Act
    let disposition = filter.disposition_with_markers(Some(7), Some(&safari), None, &[]);

    // Assert
    assert_eq!(disposition, RecordDisposition::PRIVATE_BROWSING_EXCLUDED);
}

#[test]
fn test_filter_excluded_domain_navigation_without_window_url_is_suppressed() {
    // Arrange
    let filter = default_filter();
    let browser = app("com.apple.Safari", "Safari");
    let mut event = event_with(EventKind::Navigation, Some(7), Some(browser), None);
    event.url = Some("https://excluded.example/path".to_owned());

    // Act
    let disposition = filter.disposition(&event);

    // Assert
    assert_eq!(disposition, RecordDisposition::URL_EXCLUDED);
}

#[test]
fn test_filter_blocked_domain_navigation_without_window_url_is_suppressed() {
    // Arrange
    let filter = default_filter();
    let browser = app("com.apple.Safari", "Safari");
    let mut event = event_with(
        EventKind::Navigation,
        Some(7),
        Some(browser),
        Some(window(Some("Normal"), None)),
    );
    event.url = Some("https://blocked.example/path".to_owned());

    // Act
    let disposition = filter.disposition(&event);

    // Assert
    assert_eq!(disposition, RecordDisposition::URL_POLICY_BLOCKED);
}

#[test]
fn test_filter_event_url_takes_precedence_over_window_url() {
    // Arrange
    let filter = default_filter();
    let browser = app("com.apple.Safari", "Safari");
    let mut event = event_with(
        EventKind::Navigation,
        Some(7),
        Some(browser),
        Some(window(Some("Normal"), Some("https://example.org/"))),
    );
    event.url = Some("https://excluded.example/path".to_owned());

    // Act
    let disposition = filter.disposition(&event);

    // Assert
    assert_eq!(disposition, RecordDisposition::URL_EXCLUDED);
}

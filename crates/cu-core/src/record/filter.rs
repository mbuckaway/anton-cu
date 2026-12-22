// SPDX-License-Identifier: LicenseRef-Proprietary

//! The recording privacy filter and surface classifier (RT79).
//!
//! [`RecordFilter`] holds the recovered field set and evaluates one event in
//! the recovered order: own pid, excluded application, excluded URL domain,
//! blocked URL domain, missing application, private browsing off,
//! non-external browser, private-window marker, then the default record
//! disposition. The Swift selectors `disposition(for:)` and
//! `disposition(pid:app:window:)` map to [`RecordFilter::disposition`] and
//! [`RecordFilter::disposition_pid_app_window`].
//!
//! [`RecordDisposition`] carries the recovered `[class:2][payload:6]` byte.
//! Its [`RecordDisposition::reason`] method decodes bits 6-7: class 0 or 1
//! returns the payload in bits 0-5, and any other class returns payload tag 4.
//! No ordinal case number is inferred from the raw bytes.
//!
//! The default sets and the private-window marker list come from the U-40
//! fixture (`filter-defaults.json`). The marker check fails closed: an empty
//! marker list suppresses and counts an external browser event (OPEN-6).
//! [`RecordFilter::load`] and [`RecordFilter::default_config_url`] read a
//! local JSON config file only and make no network call.

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::event::{
    EventApp, EventKind, EventSurface, EventWindow, RecordedEvent, SuppressionReason,
};

/// The English private-window title markers recovered from U-40.
const PRIVATE_WINDOW_MARKERS: &[&str] = &[
    "incognito",
    "inprivate",
    "private browsing",
    "private window",
];

/// The 24 external browser bundle IDs recovered from U-40.
const EXTERNAL_BROWSER_BUNDLE_IDS: &[&str] = &[
    "com.google.Chrome",
    "com.google.Chrome.beta",
    "com.google.Chrome.dev",
    "com.google.Chrome.canary",
    "com.google.chrome.for.testing",
    "org.chromium.Chromium",
    "com.apple.Safari",
    "com.apple.SafariTechnologyPreview",
    "com.microsoft.edgemac",
    "com.microsoft.edgemac.Beta",
    "com.microsoft.edgemac.Dev",
    "com.microsoft.edgemac.Canary",
    "com.brave.Browser",
    "com.brave.Browser.beta",
    "com.brave.Browser.nightly",
    "company.thebrowser.Browser",
    "company.thebrowser.dia",
    "org.mozilla.firefox",
    "org.mozilla.firefoxdeveloperedition",
    "org.mozilla.nightly",
    "com.operasoftware.Opera",
    "com.operasoftware.OperaGX",
    "com.vivaldi.Vivaldi",
    "com.duckduckgo.macos.browser",
];

/// The two Kimi Work bundle IDs recovered from U-40.
const KIMI_WORK_BUNDLE_IDS: &[&str] = &["com.moonshot.kimichat", "com.moonshot.kimichat.beta"];

/// The singular Kimi Work bundle ID recovered from U-40.
const KIMI_WORK_BUNDLE_ID: &str = "com.moonshot.kimichat";

/// The target recorder bundle identifier (RD-11, D-11).
const RECORDER_BUNDLE_ID: &str = "io.github.mbuckaway.anton-cu";

/// The eight system-excluded application bundle IDs recovered from U-40.
const SYSTEM_EXCLUDED_APPLICATIONS: &[&str] = &[
    "com.apple.WindowManager",
    "com.apple.controlcenter",
    "com.apple.notificationcenterui",
    "com.apple.LocalAuthentication.UIAgent",
    "com.apple.SecurityAgent",
    "com.apple.loginwindow",
    "com.apple.accessibility.universalAccessAuthWarn",
    "com.apple.UserNotificationCenter",
];

/// The default filter config file name recovered from the 0.7.10 binary.
const DEFAULT_CONFIG_FILE_NAME: &str = "capture-filter.json";

/// Report why a recording filter config could not be loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterError {
    /// The config file could not be read.
    ReadFailed,
    /// The config file is not valid JSON for the filter.
    ParseFailed,
}

impl fmt::Display for FilterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadFailed => {
                formatter.write_str("the recording filter config could not be read")
            }
            Self::ParseFailed => {
                formatter.write_str("the recording filter config is not valid JSON")
            }
        }
    }
}

impl std::error::Error for FilterError {}

/// Hold the filter decision as the recovered `[class:2][payload:6]` byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordDisposition {
    raw: u8,
    recorded: bool,
}

impl RecordDisposition {
    /// The reflection case names recovered from the 0.7.10 binary.
    pub const REFLECTION_CASE_NAMES: [&'static str; 3] = ["record", "suppressed", "dropped"];

    /// The five raw constants returned by the recovered disposition path.
    pub const RECOVERED_RAW_VALUES: [u8; 5] = [0x00, 0x01, 0x02, 0x43, 0x80];

    /// The record disposition (`0x80`, class 2 with no payload).
    pub const RECORD: Self = Self {
        raw: 0x80,
        recorded: true,
    };

    /// The excluded-application suppression (`0x00`, class 0 payload 0).
    pub const APPLICATION_EXCLUDED: Self = Self {
        raw: 0x00,
        recorded: false,
    };

    /// The private-browsing suppression (`0x01`, class 0 payload 1).
    pub const PRIVATE_BROWSING_EXCLUDED: Self = Self {
        raw: 0x01,
        recorded: false,
    };

    /// The excluded-URL suppression (`0x02`, class 0 payload 2).
    pub const URL_EXCLUDED: Self = Self {
        raw: 0x02,
        recorded: false,
    };

    /// The policy-blocked URL suppression (`0x43`, class 1 payload 3).
    pub const URL_POLICY_BLOCKED: Self = Self {
        raw: 0x43,
        recorded: false,
    };

    /// The target suppression for session boundary events.
    ///
    /// The 0.7.10 filter returns the record class for `session.started` and
    /// `session.ended`; the target contract suppresses both boundaries, so
    /// this value keeps the recovered raw byte and marks the event as not
    /// recorded.
    pub const SESSION_BOUNDARY: Self = Self {
        raw: 0x80,
        recorded: false,
    };

    /// Wrap one raw disposition byte.
    ///
    /// Classes 2 and 3 record the event; classes 0 and 1 carry a suppression
    /// reason and do not record it.
    #[must_use]
    pub const fn from_raw(raw: u8) -> Self {
        Self {
            raw,
            recorded: ((raw >> 6) & 0x03) >= 2,
        }
    }

    /// Return the raw disposition byte.
    #[must_use]
    pub const fn raw(self) -> u8 {
        self.raw
    }

    /// Return whether the disposition records the event.
    #[must_use]
    pub const fn is_recorded(self) -> bool {
        self.recorded
    }

    /// Decode the suppression reason from bits 6-7 and the payload bits.
    ///
    /// Class 0 or 1 returns the payload in bits 0-5. Any other class returns
    /// payload tag 4, matching the recovered `RecordDisposition.reason`
    /// getter. A payload tag outside the five recovered reasons returns
    /// `None`.
    #[must_use]
    pub const fn reason(self) -> Option<SuppressionReason> {
        let class = (self.raw >> 6) & 0x03;
        let tag = if class <= 1 { self.raw & 0x3f } else { 4 };
        reason_from_tag(tag)
    }
}

const fn reason_from_tag(tag: u8) -> Option<SuppressionReason> {
    match tag {
        0 => Some(SuppressionReason::ApplicationExcluded),
        1 => Some(SuppressionReason::PrivateBrowsingExcluded),
        2 => Some(SuppressionReason::UrlExcluded),
        3 => Some(SuppressionReason::UrlPolicyBlocked),
        4 => Some(SuppressionReason::BrowserCapturePrivatePageExcluded),
        _ => None,
    }
}

impl EventSurface {
    /// Return the 24 external browser bundle IDs recovered from U-40.
    #[must_use]
    pub const fn external_browser_bundle_ids() -> &'static [&'static str] {
        EXTERNAL_BROWSER_BUNDLE_IDS
    }

    /// Return the two Kimi Work bundle IDs recovered from U-40.
    #[must_use]
    pub const fn kimi_work_bundle_ids() -> &'static [&'static str] {
        KIMI_WORK_BUNDLE_IDS
    }

    /// Return the singular Kimi Work bundle ID recovered from U-40.
    #[must_use]
    pub const fn kimi_work_bundle_id() -> &'static str {
        KIMI_WORK_BUNDLE_ID
    }

    /// Return whether the bundle identifier belongs to Kimi Work.
    #[must_use]
    pub fn is_kimi_work(bundle_identifier: Option<&str>) -> bool {
        bundle_identifier.is_some_and(|bundle_id| KIMI_WORK_BUNDLE_IDS.contains(&bundle_id))
    }

    /// Return whether the URL is an HTTP or HTTPS page with a host.
    #[must_use]
    pub fn is_http_page_url(url: Option<&str>) -> bool {
        let Some(url) = url else {
            return false;
        };
        let Some((scheme, _rest)) = url.split_once("://") else {
            return false;
        };
        let scheme = scheme.to_ascii_lowercase();
        if scheme != "http" && scheme != "https" {
            return false;
        }
        url_host(url).is_some()
    }

    /// Classify the surface of one event.
    ///
    /// An external browser bundle ID is [`EventSurface::WebExternal`]. A Kimi
    /// Work bundle ID with an HTTP or HTTPS page URL is
    /// [`EventSurface::WebInApp`]. Every other event is
    /// [`EventSurface::Native`].
    #[must_use]
    pub fn classify(app: Option<&EventApp>, window: Option<&EventWindow>) -> Self {
        let bundle_id = app.and_then(|app| app.bundle_identifier.as_deref());
        if bundle_id.is_some_and(is_external_browser) {
            return Self::WebExternal;
        }
        let url = window.and_then(|window| window.url.as_deref());
        if Self::is_kimi_work(bundle_id) && Self::is_http_page_url(url) {
            return Self::WebInApp;
        }
        Self::Native
    }
}

fn is_external_browser(bundle_id: &str) -> bool {
    EXTERNAL_BROWSER_BUNDLE_IDS.contains(&bundle_id)
}

/// Hold the recording privacy filter settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordFilter {
    /// Bundle identifiers excluded from recording.
    pub excluded_applications: BTreeSet<String>,
    /// URL domains excluded from recording.
    pub excluded_url_domains: Vec<String>,
    /// URL domains blocked by policy.
    pub blocked_url_domains: Vec<String>,
    /// Whether private browsing windows are excluded.
    pub exclude_private_browsing: bool,
    /// The recorder process id, when known.
    pub recorder_pid: Option<i32>,
}

impl RecordFilter {
    /// Return the eight system-excluded application bundle IDs from U-40.
    #[must_use]
    pub const fn system_excluded_applications() -> &'static [&'static str] {
        SYSTEM_EXCLUDED_APPLICATIONS
    }

    /// Return the recorder bundle identifier recovered from U-40.
    #[must_use]
    pub const fn recorder_bundle_id() -> &'static str {
        RECORDER_BUNDLE_ID
    }

    /// Return the four English private-window markers recovered from U-40.
    #[must_use]
    pub const fn private_window_markers() -> &'static [&'static str] {
        PRIVATE_WINDOW_MARKERS
    }

    /// Return the default local filter config path under the recordings root.
    ///
    /// The 0.7.10 default is the recordings root plus `capture-filter.json`;
    /// D-10 moves the root to `~/Library/Application Support/AntonCU/recordings`.
    #[must_use]
    pub fn default_config_url() -> PathBuf {
        let home = PathBuf::from(crate::config::env_value("HOME").unwrap_or_default());
        home.join("Library")
            .join("Application Support")
            .join("AntonCU")
            .join(crate::record::RECORDINGS_DIR)
            .join(DEFAULT_CONFIG_FILE_NAME)
    }

    /// Return the standard filter preset.
    ///
    /// The preset excludes the eight system applications, keeps the excluded
    /// and blocked URL lists empty, excludes private browsing, and leaves the
    /// recorder pid unset.
    #[must_use]
    pub fn standard() -> Self {
        let excluded_applications = SYSTEM_EXCLUDED_APPLICATIONS
            .iter()
            .map(|bundle_id| (*bundle_id).to_owned())
            .collect();
        Self {
            excluded_applications,
            excluded_url_domains: Vec::new(),
            blocked_url_domains: Vec::new(),
            exclude_private_browsing: true,
            recorder_pid: None,
        }
    }

    /// Load a filter config from a local JSON file.
    ///
    /// Missing fields keep their [`RecordFilter::standard`] value and unknown
    /// fields are ignored. The loader reads the local file only and makes no
    /// network call.
    ///
    /// # Errors
    ///
    /// Return [`FilterError::ReadFailed`] when the file cannot be read and
    /// [`FilterError::ParseFailed`] when the file is not valid JSON.
    pub fn load(from: &Path) -> Result<Self, FilterError> {
        let bytes = fs::read(from).map_err(|_| FilterError::ReadFailed)?;
        let config: FilterConfig =
            serde_json::from_slice(&bytes).map_err(|_| FilterError::ParseFailed)?;
        Ok(config.into_filter())
    }

    /// Decide the disposition of one recorded event.
    ///
    /// Suppress `session.started` and `session.ended`. Otherwise check the
    /// browser evidence `incognito` signal when private browsing is excluded,
    /// then delegate to [`RecordFilter::disposition_pid_app_window`] with the
    /// event target pid, app and window. Resolve the domain from `event.url`
    /// before `window.url` so navigation events are filtered.
    #[must_use]
    pub fn disposition(&self, event: &RecordedEvent) -> RecordDisposition {
        if matches!(
            event.kind,
            EventKind::SessionStarted | EventKind::SessionEnded
        ) {
            return RecordDisposition::SESSION_BOUNDARY;
        }
        if self.exclude_private_browsing && browser_incognito(event) {
            return RecordDisposition::PRIVATE_BROWSING_EXCLUDED;
        }
        let pid = event.target.as_ref().and_then(|target| target.pid);
        let resolved_window = resolved_event_window(event);
        self.disposition_pid_app_window(pid, event.app.as_ref(), resolved_window.as_ref())
    }

    /// Decide the disposition from a pid, application and window.
    ///
    /// This maps the Swift selector `disposition(pid:app:window:)`.
    #[must_use]
    pub fn disposition_pid_app_window(
        &self,
        pid: Option<i32>,
        app: Option<&EventApp>,
        window: Option<&EventWindow>,
    ) -> RecordDisposition {
        self.disposition_with_markers(pid, app, window, Self::private_window_markers())
    }

    fn disposition_with_markers(
        &self,
        pid: Option<i32>,
        app: Option<&EventApp>,
        window: Option<&EventWindow>,
        markers: &[&str],
    ) -> RecordDisposition {
        if self
            .recorder_pid
            .is_some_and(|recorder_pid| Some(recorder_pid) == pid)
        {
            return RecordDisposition::APPLICATION_EXCLUDED;
        }
        let bundle_id = app
            .and_then(|app| app.bundle_identifier.as_deref())
            .unwrap_or("");
        if !bundle_id.is_empty() && self.excluded_applications.contains(bundle_id) {
            return RecordDisposition::APPLICATION_EXCLUDED;
        }
        let url = window.and_then(|window| window.url.as_deref());
        if matches_domain_list(url, &self.excluded_url_domains) {
            return RecordDisposition::URL_EXCLUDED;
        }
        if matches_domain_list(url, &self.blocked_url_domains) {
            return RecordDisposition::URL_POLICY_BLOCKED;
        }
        if bundle_id.is_empty() {
            return RecordDisposition::RECORD;
        }
        if !self.exclude_private_browsing {
            return RecordDisposition::RECORD;
        }
        if !is_external_browser(bundle_id) {
            return RecordDisposition::RECORD;
        }
        if markers.is_empty() {
            return RecordDisposition::PRIVATE_BROWSING_EXCLUDED;
        }
        let Some(title) = window.and_then(|window| window.title.as_deref()) else {
            return RecordDisposition::RECORD;
        };
        if title.is_empty() {
            return RecordDisposition::RECORD;
        }
        let lower_title = title.to_lowercase();
        if markers.iter().any(|marker| lower_title.contains(marker)) {
            return RecordDisposition::PRIVATE_BROWSING_EXCLUDED;
        }
        RecordDisposition::RECORD
    }
}

fn resolved_event_window(event: &RecordedEvent) -> Option<EventWindow> {
    match event.window.as_ref() {
        Some(window) => Some(EventWindow {
            title: window.title.clone(),
            url: event.url.clone().or_else(|| window.url.clone()),
        }),
        None => event.url.clone().map(|url| EventWindow {
            title: None,
            url: Some(url),
        }),
    }
}

fn browser_incognito(event: &RecordedEvent) -> bool {
    let Some(browser) = event.browser.as_ref() else {
        return false;
    };
    browser.0.get("incognito") == Some(&serde_json::Value::Bool(true))
}

fn matches_domain_list(url: Option<&str>, domains: &[String]) -> bool {
    let Some(host) = url.and_then(url_host) else {
        return false;
    };
    domains.iter().any(|domain| domain_matches(&host, domain))
}

fn domain_matches(host: &str, domain: &str) -> bool {
    let normalized_host = normalize_domain(host);
    let normalized_domain = normalize_domain(domain);
    if normalized_domain.is_empty() {
        return false;
    }
    normalized_host == normalized_domain
        || normalized_host.ends_with(&format!(".{normalized_domain}"))
}

fn normalize_domain(input: &str) -> String {
    let lowered = input.trim().to_ascii_lowercase();
    let host = if lowered.contains("://") {
        url_host(&lowered).unwrap_or_default()
    } else {
        lowered
    };
    host.trim_matches('.').to_owned()
}

fn url_host(url: &str) -> Option<String> {
    let (_, rest) = url.split_once("://")?;
    let authority = match rest.split_once(['/', '?', '#']) {
        Some((authority, _remainder)) => authority,
        None => rest,
    };
    let host_port = match authority.rsplit_once('@') {
        Some((_userinfo, host)) => host,
        None => authority,
    };
    let host = strip_port(host_port)?;
    Some(host.to_ascii_lowercase())
}

fn strip_port(authority: &str) -> Option<&str> {
    let Some((host, port)) = authority.rsplit_once(':') else {
        return (!authority.is_empty()).then_some(authority);
    };
    if port.is_empty() || !port.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    (!host.is_empty()).then_some(host)
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct FilterConfig {
    #[serde(rename = "excludedApplications")]
    excluded_applications: Option<Vec<String>>,
    #[serde(rename = "excludedURLDomains")]
    excluded_url_domains: Option<Vec<String>>,
    #[serde(rename = "blockedURLDomains")]
    blocked_url_domains: Option<Vec<String>>,
    #[serde(rename = "excludePrivateBrowsing")]
    exclude_private_browsing: Option<bool>,
    #[serde(rename = "recorderPID")]
    recorder_pid: Option<i32>,
}

impl FilterConfig {
    fn into_filter(self) -> RecordFilter {
        let mut filter = RecordFilter::standard();
        if let Some(applications) = self.excluded_applications {
            filter.excluded_applications = applications.into_iter().collect();
        }
        if let Some(domains) = self.excluded_url_domains {
            filter.excluded_url_domains = domains;
        }
        if let Some(domains) = self.blocked_url_domains {
            filter.blocked_url_domains = domains;
        }
        if let Some(flag) = self.exclude_private_browsing {
            filter.exclude_private_browsing = flag;
        }
        if let Some(pid) = self.recorder_pid {
            filter.recorder_pid = Some(pid);
        }
        filter
    }
}

#[cfg(test)]
mod tests;

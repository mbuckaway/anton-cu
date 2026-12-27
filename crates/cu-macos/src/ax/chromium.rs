// SPDX-License-Identifier: LicenseRef-Proprietary

//! Chromium-family classification and conditional accessibility priming.
//!
//! The provider is generic over three closures so tests and the live platform
//! share the same classification, priming and capture sequence.

use std::path::{Path, PathBuf};

use cu_core::observation::snapshot::AxSnapshot;
use cu_core::platform::{
    AppClassification, AppLabel, AxError, CaptureRequest, NodeAttrs, NodeRef, ObservationProvider,
    PlatformError,
};
use objc2_app_kit::NSRunningApplication;
use objc2_foundation::{NSBundle, NSString};

/// Bundle-id or display-name markers of an Electron application.
///
/// These markers are the fallback used only when the primary
/// `Contents/Frameworks` inspection is unavailable (`RD-37`): the source
/// inspects `Electron Framework.framework` via `AXTree.inspectBundleFrameworks`
/// (`0x100036524`) and `MacCapture.AppFrameworks.inspect` (`0x10010bd90`).
const ELECTRON_MARKERS: &[&str] = &[
    "electron",
    "com.tinyspeck.slackmacgap",
    "com.microsoft.vscode",
    "com.microsoft.teams",
    "com.figma.desktop",
    "md.obsidian",
    "com.discord",
    "notion.id",
];

/// Bundle-id substrings of a Chromium Embedded Framework (CEF) application.
///
/// Fallback markers used only when the primary `Contents/Frameworks` inspection
/// is unavailable (`RD-37`); the source checks
/// `Chromium Embedded Framework.framework` in the bundle's Frameworks directory.
const CEF_BUNDLE_MARKERS: &[&str] = &["chromiumembedded", ".cef."];

/// Exact bundle ids of Chromium-family browsers, recovered from KimiCU 0.7.10
/// `AXTree.isChromiumBrowserBundle` (`0x100045d24`, 7 static strings at
/// `0x1005fc810`).
const CHROMIUM_BUNDLE_MARKERS: &[&str] = &[
    "com.google.chrome",
    "com.microsoft.edgemac",
    "com.brave.browser",
    "com.vivaldi.vivaldi",
    "com.operasoftware.opera",
    "org.chromium.chromium",
    "company.thebrowser.browser",
];

/// Display-name markers of a Chromium-family application.
///
/// Target approximation (`RD-37`): the source `isChromiumBrowserBundle` matches
/// bundle ids only; display-name matching is kept as the documented
/// approximation for labels that omit a bundle id.
const CHROMIUM_NAME_MARKERS: &[&str] = &[
    "chromium",
    "google chrome",
    "microsoft edge",
    "brave browser",
    "vivaldi",
];

/// The exact `Contents/Frameworks` entries that mark Electron and CEF apps.
const ELECTRON_FRAMEWORK_ENTRY: &str = "Electron Framework.framework";
const CEF_FRAMEWORK_ENTRY: &str = "Chromium Embedded Framework.framework";

/// The bundle-relative directory that holds the embedded frameworks.
const FRAMEWORKS_DIRECTORY: &str = "Contents/Frameworks";

/// The result of inspecting one application bundle's embedded frameworks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BundleFrameworkInfo {
    /// True when `Electron Framework.framework` is present.
    pub is_electron: bool,
    /// True when `Chromium Embedded Framework.framework` is present.
    pub has_cef: bool,
    /// True when the bundle URL and a readable `Contents/Frameworks` listing exist.
    pub available: bool,
    /// The bundle identifier resolved from the bundle URL, when available.
    pub bundle_identifier: Option<String>,
}

/// Inspect `<bundle>/Contents/Frameworks` through injected host closures.
///
/// Mirror the recovered source signature
/// `AXTree.inspectBundleFrameworks(_:inspectCEF:inspectElectron:directoryEntries:bundleIdentifier:)`
/// (`0x100036524`; `MacCapture.AppFrameworks.inspect` `0x10010bd90`). The
/// function never touches the file system. A missing bundle URL or unreadable
/// listing returns both flags false with `available` false.
#[must_use]
pub fn inspect_bundle_frameworks(
    bundle_url: Option<&Path>,
    inspect_electron: bool,
    inspect_cef: bool,
    directory_entries: &dyn Fn(&Path) -> Option<Vec<String>>,
    bundle_identifier: &dyn Fn(&Path) -> Option<String>,
) -> BundleFrameworkInfo {
    let Some(bundle_url) = bundle_url else {
        return BundleFrameworkInfo::default();
    };
    let frameworks_directory = bundle_url.join(FRAMEWORKS_DIRECTORY);
    let Some(entries) = directory_entries(&frameworks_directory) else {
        return BundleFrameworkInfo::default();
    };
    BundleFrameworkInfo {
        is_electron: inspect_electron
            && entries
                .iter()
                .any(|entry| entry == ELECTRON_FRAMEWORK_ENTRY),
        has_cef: inspect_cef && entries.iter().any(|entry| entry == CEF_FRAMEWORK_ENTRY),
        available: true,
        bundle_identifier: bundle_identifier(bundle_url),
    }
}

/// Injectable host source for running-app bundle information.
#[cfg_attr(test, mockall::automock)]
pub(crate) trait BundleInfoSource: Send + Sync {
    /// Return the bundle URL for the running process `pid`, when known.
    fn bundle_url(&self, pid: i32) -> Option<PathBuf>;
    /// Return the directory entry names at `path`, or `None` when unreadable.
    fn directory_entries(&self, path: &Path) -> Option<Vec<String>>;
    /// Return the bundle identifier for the bundle at `path`, when known.
    fn bundle_identifier(&self, path: &Path) -> Option<String>;
}

/// The live host bundle-information source over AppKit and the file system.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct SystemBundleInfo;

impl BundleInfoSource for SystemBundleInfo {
    fn bundle_url(&self, pid: i32) -> Option<PathBuf> {
        let application = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
        let url = application.bundleURL()?;
        let path = url.path()?;
        Some(PathBuf::from(path.to_string()))
    }

    fn directory_entries(&self, path: &Path) -> Option<Vec<String>> {
        let entries = std::fs::read_dir(path).ok()?;
        let mut names = Vec::new();
        for entry in entries.flatten() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
        Some(names)
    }

    fn bundle_identifier(&self, path: &Path) -> Option<String> {
        let text = path.to_str()?;
        let bundle = NSBundle::bundleWithPath(&NSString::from_str(text))?;
        bundle.bundleIdentifier().map(|value| value.to_string())
    }
}

/// Injected bundle lookups for one application.
pub struct BundleInspection<'a> {
    bundle_url: Option<&'a Path>,
    directory_entries: &'a dyn Fn(&Path) -> Option<Vec<String>>,
    bundle_identifier: &'a dyn Fn(&Path) -> Option<String>,
}

impl std::fmt::Debug for BundleInspection<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("BundleInspection")
            .field("bundle_url", &self.bundle_url)
            .finish_non_exhaustive()
    }
}

impl<'a> BundleInspection<'a> {
    /// Create the lookup from a bundle URL and its host callbacks.
    #[must_use]
    pub fn new(
        bundle_url: Option<&'a Path>,
        directory_entries: &'a dyn Fn(&Path) -> Option<Vec<String>>,
        bundle_identifier: &'a dyn Fn(&Path) -> Option<String>,
    ) -> Self {
        Self {
            bundle_url,
            directory_entries,
            bundle_identifier,
        }
    }

    /// Inspect the bundle frameworks and classify the application.
    ///
    /// When the listing is available, the framework result is authoritative and
    /// the label markers are not merged with a logical OR. When inspection is
    /// unavailable, fall back to [`classify_app_label`] (`RD-37`).
    #[must_use]
    pub fn classify(&self, label: Option<&AppLabel>) -> AppClassification {
        let info = inspect_bundle_frameworks(
            self.bundle_url,
            true,
            true,
            self.directory_entries,
            self.bundle_identifier,
        );
        if info.available {
            return classification_from_frameworks(&info, label);
        }
        classify_app_label(label)
    }
}

/// Classify the running process `pid` from its label and bundle frameworks.
#[must_use]
pub(crate) fn classify_app_pid(
    pid: i32,
    label: Option<&AppLabel>,
    source: &dyn BundleInfoSource,
) -> AppClassification {
    let bundle_url = source.bundle_url(pid);
    let directory_entries = |path: &Path| source.directory_entries(path);
    let bundle_identifier = |path: &Path| source.bundle_identifier(path);
    let inspection = BundleInspection::new(
        bundle_url.as_deref(),
        &directory_entries,
        &bundle_identifier,
    );
    inspection.classify(label)
}

fn classification_from_frameworks(
    info: &BundleFrameworkInfo,
    label: Option<&AppLabel>,
) -> AppClassification {
    let bundle = label
        .and_then(|label| label.bundle_id.as_deref())
        .or(info.bundle_identifier.as_deref())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let name = label
        .and_then(|label| label.name.as_deref())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let has_chromium_input_surface =
        info.is_electron || info.has_cef || chromium_browser_matches_label(&bundle, &name);
    AppClassification {
        is_electron: info.is_electron,
        has_cef: info.has_cef,
        has_chromium_input_surface,
    }
}

fn chromium_browser_matches_label(bundle: &str, name: &str) -> bool {
    CHROMIUM_BUNDLE_MARKERS
        .iter()
        .any(|marker| browser_bundle_matches(bundle, marker))
        || CHROMIUM_NAME_MARKERS
            .iter()
            .any(|marker| name.contains(marker))
}

/// Classify one application from its recovered bundle id and localized name.
///
/// This is the marker fallback (`RD-37`): the mac platform uses bundle
/// framework inspection first and calls this only when the bundle URL or
/// `Contents/Frameworks` listing is unavailable. The source binary computes
/// `is_electron`, `has_cef` and `has_chromium_input_surface` before
/// snapshotting (`source-inventory.md` Electron/Chromium section). Electron and
/// CEF targets also carry a Chromium input surface; Chromium browsers are
/// detected from their bundle id (exact match or `<bundle>.` sub-bundle prefix,
/// per 0.7.10 `isChromiumBrowserBundle`) or localized name. Unknown or absent
/// labels classify as all-false.
#[must_use]
pub fn classify_app_label(label: Option<&AppLabel>) -> AppClassification {
    let Some(label) = label else {
        return AppClassification::default();
    };
    let bundle = label
        .bundle_id
        .as_deref()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let name = label
        .name
        .as_deref()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let is_electron = ELECTRON_MARKERS
        .iter()
        .any(|marker| bundle.contains(marker) || name.contains(marker));
    let has_cef = CEF_BUNDLE_MARKERS
        .iter()
        .any(|marker| bundle.contains(marker))
        || bundle.split('.').any(|part| part == "cef")
        || name
            .split(|character: char| !character.is_ascii_alphanumeric())
            .any(|word| word == "cef");
    let has_chromium_input_surface =
        is_electron || has_cef || chromium_browser_matches_label(&bundle, &name);
    AppClassification {
        is_electron,
        has_cef,
        has_chromium_input_surface,
    }
}

/// Match the exact browser bundle id or one of its sub-bundles
/// (`<bundle>.` prefix), mirroring 0.7.10 `isChromiumBrowserBundle`.
fn browser_bundle_matches(bundle: &str, marker: &str) -> bool {
    bundle == marker
        || bundle
            .strip_prefix(marker)
            .is_some_and(|rest| rest.starts_with('.'))
}

/// Compose classification, priming and capture over injected callbacks.
pub struct ChromiumObservation<C, P, S> {
    classify: C,
    prime: P,
    capture: S,
}

impl<C, P, S> std::fmt::Debug for ChromiumObservation<C, P, S> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ChromiumObservation")
            .finish_non_exhaustive()
    }
}

impl<C, P, S> ChromiumObservation<C, P, S> {
    /// Create the observation provider from its three callbacks.
    #[must_use]
    pub fn new(classify: C, prime: P, capture: S) -> Self {
        Self {
            classify,
            prime,
            capture,
        }
    }
}

impl<C, P, S> ObservationProvider for ChromiumObservation<C, P, S>
where
    C: Fn(i32) -> AppClassification,
    P: Fn(i32),
    S: Fn(&CaptureRequest) -> Result<AxSnapshot, PlatformError>,
{
    fn read_node_attrs(&self, _node: &NodeRef) -> Result<NodeAttrs, AxError> {
        Ok(NodeAttrs::default())
    }

    fn set_messaging_timeout(&self, _seconds: f32) {}

    fn classify_app(&self, pid: i32) -> AppClassification {
        (self.classify)(pid)
    }

    fn prime_chromium_ax(&self, pid: i32) {
        (self.prime)(pid);
    }

    fn acquire_monitor(&self, _pid: i32) -> Result<(), PlatformError> {
        Ok(())
    }

    fn capture_snapshot(&self, request: &CaptureRequest) -> Result<AxSnapshot, PlatformError> {
        (self.capture)(request)
    }

    fn readback_capture(&self, _pid: i32, _window_id: Option<u32>) -> Result<(), PlatformError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests;

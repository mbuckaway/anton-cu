// SPDX-License-Identifier: LicenseRef-Proprietary

//! Chromium-family classification and conditional accessibility priming.
//!
//! The provider is generic over three closures so tests and the live platform
//! share the same classification, priming and capture sequence.

use cu_core::observation::snapshot::AxSnapshot;
use cu_core::platform::{
    AppClassification, AppLabel, AxError, CaptureRequest, NodeAttrs, NodeRef, ObservationProvider,
    PlatformError,
};

/// Bundle-id or display-name markers of an Electron application.
///
/// Target heuristic OPEN: KimiCU 0.7.10 classifies Electron/CEF by inspecting
/// the app bundle's `Frameworks/` directory for `Electron Framework.framework`
/// and `Chromium Embedded Framework.framework` (`inspectBundleFrameworks`
/// `0x100036524`); the target seam exposes only bundle id and localized name,
/// so this marker list is a documented approximation until framework
/// inspection is wired into the platform layer.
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
/// Target heuristic OPEN, same limitation as [`ELECTRON_MARKERS`]: the source
/// checks `Chromium Embedded Framework.framework` in the bundle's Frameworks
/// directory; the bundle-id/display-name markers are a documented target
/// approximation.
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
/// Target heuristic: the source `isChromiumBrowserBundle` matches bundle ids
/// only; display-name matching is a documented target approximation for
/// labels that omit a bundle id.
const CHROMIUM_NAME_MARKERS: &[&str] = &[
    "chromium",
    "google chrome",
    "microsoft edge",
    "brave browser",
    "vivaldi",
];

/// Classify one application from its recovered bundle id and localized name.
///
/// The source binary computes `is_electron`, `has_cef` and
/// `has_chromium_input_surface` before snapshotting (`source-inventory.md`
/// Electron/Chromium section). Electron and CEF targets also carry a Chromium
/// input surface; Chromium browsers are detected from their bundle id (exact
/// match or `<bundle>.` sub-bundle prefix, per 0.7.10 `isChromiumBrowserBundle`)
/// or localized name. Unknown or absent labels classify as all-false.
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
    let has_chromium_input_surface = is_electron
        || has_cef
        || CHROMIUM_BUNDLE_MARKERS
            .iter()
            .any(|marker| browser_bundle_matches(&bundle, marker))
        || CHROMIUM_NAME_MARKERS
            .iter()
            .any(|marker| name.contains(marker));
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

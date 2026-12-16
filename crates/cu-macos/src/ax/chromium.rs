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
const CEF_BUNDLE_MARKERS: &[&str] = &["chromiumembedded", ".cef."];

/// Bundle-id or display-name markers of a Chromium browser.
const CHROMIUM_BUNDLE_MARKERS: &[&str] = &[
    "com.google.chrome",
    "org.chromium.chromium",
    "com.microsoft.edgemac",
    "com.brave.browser",
    "company.thebrowser.browser",
    "com.vivaldi.vivaldi",
];

/// Display-name markers of a Chromium-family application.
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
/// input surface; Chromium browsers are detected from their bundle id or
/// localized name. Unknown or absent labels classify as all-false.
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
            .any(|marker| bundle.contains(marker))
        || CHROMIUM_NAME_MARKERS
            .iter()
            .any(|marker| name.contains(marker));
    AppClassification {
        is_electron,
        has_cef,
        has_chromium_input_surface,
    }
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

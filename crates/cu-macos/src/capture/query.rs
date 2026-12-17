// SPDX-License-Identifier: LicenseRef-Proprietary

//! Shareable-content query and cache (RE3 RT29).

use cu_core::observation::snapshot::Bounds;
use cu_core::screenshot::CaptureError;

/// One window from `SCShareableContent.windows`.
#[derive(Debug, Clone, PartialEq)]
pub struct ShareableWindow {
    /// The window-server id.
    pub window_id: u32,
    /// The owning process id.
    pub pid: i32,
    /// The owning application bundle id, when present.
    pub bundle_id: Option<String>,
    /// The window frame in screen points.
    pub frame: Bounds,
}

/// One display from `SCShareableContent.displays`.
#[derive(Debug, Clone, PartialEq)]
pub struct ShareableDisplay {
    /// The display id.
    pub display_id: u32,
    /// The display frame in screen points.
    pub frame: Bounds,
    /// The display backing scale factor.
    pub backing_scale: f64,
}

/// The shareable-content snapshot used by one capture.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShareableContent {
    /// The shareable windows.
    pub windows: Vec<ShareableWindow>,
    /// The shareable displays.
    pub displays: Vec<ShareableDisplay>,
}

/// Fetch shareable content with the recovered query booleans:
/// `getShareableContentExcludingDesktopWindows:false onScreenWindowsOnly:true`.
///
/// # Errors
///
/// Return the injected fetch error as a typed message error.
pub fn fetch_shareable_content<T, F>(fetch: F) -> Result<T, CaptureError>
where
    F: FnOnce(bool, bool) -> Result<T, CaptureError>,
{
    fetch(false, true)
}

/// A small cache for the shareable-content snapshot.
#[derive(Debug, Default)]
pub struct ShareableContentCache {
    cached: Option<ShareableContent>,
}

impl ShareableContentCache {
    /// Create an empty cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Return the cached content or fetch it; `refresh` forces a new fetch.
    ///
    /// # Errors
    ///
    /// Return the fetch error when the fetch fails.
    pub fn current<F>(&mut self, refresh: bool, fetch: F) -> Result<&ShareableContent, CaptureError>
    where
        F: FnOnce() -> Result<ShareableContent, CaptureError>,
    {
        if refresh || self.cached.is_none() {
            self.cached = Some(fetch()?);
        }
        self.cached
            .as_ref()
            .ok_or_else(|| CaptureError::Message("shareable content unavailable".to_owned()))
    }
}

#[cfg(test)]
mod tests;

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

/// One window's geometry used to validate a cached shareable-content snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowGeometry {
    /// The window-server id.
    pub window_id: u32,
    /// The window frame in screen points.
    pub frame: Bounds,
}

/// One display's geometry used to validate a cached shareable-content snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayGeometry {
    /// The display id.
    pub display_id: u32,
    /// The display frame in screen points.
    pub frame: Bounds,
}

/// The window and display geometry that validates a cached snapshot.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShareableContentGeometry {
    /// Windows sorted by window id.
    pub windows: Vec<WindowGeometry>,
    /// Displays sorted by display id.
    pub displays: Vec<DisplayGeometry>,
}

impl ShareableContentGeometry {
    /// Build a geometry snapshot sorted by ids so order does not affect equality.
    #[must_use]
    pub fn new(mut windows: Vec<WindowGeometry>, mut displays: Vec<DisplayGeometry>) -> Self {
        windows.sort_by_key(|window| window.window_id);
        displays.sort_by_key(|display| display.display_id);
        Self { windows, displays }
    }

    /// Derive the geometry from a shareable-content snapshot.
    #[must_use]
    pub fn from_content(content: &ShareableContent) -> Self {
        let windows = content
            .windows
            .iter()
            .map(|window| WindowGeometry {
                window_id: window.window_id,
                frame: window.frame,
            })
            .collect();
        let displays = content
            .displays
            .iter()
            .map(|display| DisplayGeometry {
                display_id: display.display_id,
                frame: display.frame,
            })
            .collect();
        Self::new(windows, displays)
    }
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

#[derive(Debug)]
struct CacheEntry<A, B> {
    value: A,
    geometry: Option<B>,
    loaded_at: f64,
}

/// The geometry-validated cache used by the capture path.
///
/// It mirrors `Screenshot.GeometryValidatedCaptureCache`: reuse the cached
/// value while the geometry probe returns the cached geometry and no optional
/// TTL has expired, otherwise reload it.
#[derive(Debug)]
pub(crate) struct GeometryValidatedCache<A, B> {
    cached: Option<CacheEntry<A, B>>,
    ttl: Option<f64>,
}

impl<A, B> Default for GeometryValidatedCache<A, B> {
    fn default() -> Self {
        Self {
            cached: None,
            ttl: None,
        }
    }
}

impl<A, B> GeometryValidatedCache<A, B> {
    /// Create an empty cache with no time expiry.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Set the time-to-live in seconds for cached entries.
    #[must_use]
    pub(crate) fn with_ttl(mut self, ttl: f64) -> Self {
        self.ttl = Some(ttl);
        self
    }

    /// Drop the cached entry.
    pub(crate) fn invalidate(&mut self) {
        self.cached = None;
    }

    /// Return the cached value without geometry validation.
    ///
    /// # Errors
    ///
    /// Return the fetch error when the fetch fails; the previous entry is kept.
    pub(crate) fn current_plain<F>(&mut self, refresh: bool, fetch: F) -> Result<&A, CaptureError>
    where
        F: FnOnce() -> Result<A, CaptureError>,
    {
        let existing = self.cached.take();
        let entry = match existing {
            Some(entry) if !refresh => entry,
            previous => {
                let value = match fetch() {
                    Ok(value) => value,
                    Err(error) => {
                        self.cached = previous;
                        return Err(error);
                    }
                };
                CacheEntry {
                    value,
                    geometry: None,
                    loaded_at: 0.0,
                }
            }
        };
        let entry = self.cached.insert(entry);
        Ok(&entry.value)
    }

    /// Return the cached value while `geometry` matches, otherwise load it.
    ///
    /// # Errors
    ///
    /// Return the load error when a reload fails; the previous entry is kept.
    pub(crate) fn current_validated<G, L>(
        &mut self,
        refresh: bool,
        now: f64,
        geometry: G,
        load: L,
    ) -> Result<&A, CaptureError>
    where
        G: FnOnce() -> Option<B>,
        B: PartialEq,
        L: FnOnce() -> Result<A, CaptureError>,
    {
        let live_geometry = geometry();
        let ttl = self.ttl;
        let existing = self.cached.take();
        let entry = match existing {
            Some(entry)
                if !refresh
                    && !ttl.is_some_and(|ttl| now - entry.loaded_at >= ttl)
                    && entry.geometry.is_some()
                    && entry.geometry.as_ref() == live_geometry.as_ref() =>
            {
                entry
            }
            previous => {
                let value = match load() {
                    Ok(value) => value,
                    Err(error) => {
                        self.cached = previous;
                        return Err(error);
                    }
                };
                CacheEntry {
                    value,
                    geometry: live_geometry,
                    loaded_at: now,
                }
            }
        };
        let entry = self.cached.insert(entry);
        Ok(&entry.value)
    }
}

/// A geometry-validated cache for the shareable-content snapshot.
#[derive(Debug, Default)]
pub struct ShareableContentCache {
    inner: GeometryValidatedCache<ShareableContent, ShareableContentGeometry>,
}

impl ShareableContentCache {
    /// Create an empty cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the time-to-live in seconds for geometry-validated entries.
    #[must_use]
    pub fn with_ttl(mut self, ttl: f64) -> Self {
        self.inner = self.inner.with_ttl(ttl);
        self
    }

    /// Drop the cached content.
    pub fn invalidate(&mut self) {
        self.inner.invalidate();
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
        self.inner.current_plain(refresh, fetch)
    }

    /// Return the cached content while `geometry` matches, otherwise fetch it.
    ///
    /// `refresh` forces a new fetch, and an expired TTL evicts the entry.
    ///
    /// # Errors
    ///
    /// Return the fetch error when a fetch fails; the previous entry is kept.
    pub fn current_geometry<G, F>(
        &mut self,
        refresh: bool,
        now: f64,
        geometry: G,
        fetch: F,
    ) -> Result<&ShareableContent, CaptureError>
    where
        G: FnOnce() -> Option<ShareableContentGeometry>,
        F: FnOnce() -> Result<ShareableContent, CaptureError>,
    {
        self.inner.current_validated(refresh, now, geometry, fetch)
    }
}

#[cfg(test)]
mod tests;

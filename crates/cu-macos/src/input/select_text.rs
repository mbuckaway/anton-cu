// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS `select_text` host over the existing AX reader layer (RE4 RT42).
//!
//! The cached snapshot lookup reads the shared snapshot registry without
//! holding its lock while parsing. The fresh resolve, `AXSelectedTextRange`
//! write and text-match selection are grounded in
//! `docs/re/notes/p4-select-text-helpers.md`; the helper bodies that the PDG
//! marks as unverified keep the existing typed refusal instead of inventing
//! literals. No global post, low-level HID call or cursor warp exists here.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use cu_core::error::ToolFailure;
use cu_core::input::preflight::{
    ActionWindowState, PreflightRequest, prepare_explicit_action_window,
};
use cu_core::input::select_text::{
    CachedNodeLookup, ERROR_NO_CACHED_SNAPSHOT, ElementHandle, SelectTextHost, SelectTextSelection,
};
use cu_core::observation::binding::BindingError;
use cu_core::platform::PlatformError;
use cu_core::tools::select_text::Selection;

use crate::ffi::AxElement;
use crate::input::type_text::string_from_raw;

type CachedNodeFn = dyn Fn(i32, i64) -> CachedNodeLookup + Send + Sync;
type CachedElementFn = dyn Fn(i32, i64) -> Option<ElementHandle> + Send + Sync;
type ResolveFn = dyn Fn(i32, i64) -> Result<ElementHandle, String> + Send + Sync;
type RecordFn = dyn Fn(i32, i64, u8) + Send + Sync;
type SelectFn =
    dyn Fn(i32, ElementHandle, &SelectTextSelection) -> Result<String, PlatformError> + Send + Sync;
type RangeFn = dyn Fn(i32, ElementHandle, i64, i64) -> Result<(), PlatformError> + Send + Sync;

/// Hold the injected callbacks that back [`MacSelectTextHost`].
#[derive(Clone)]
pub(crate) struct SelectTextSeams {
    pub(crate) cached_node: Arc<CachedNodeFn>,
    pub(crate) cached_element: Arc<CachedElementFn>,
    pub(crate) resolve_element: Arc<ResolveFn>,
    pub(crate) record_action: Arc<RecordFn>,
    pub(crate) ax_select_text: Arc<SelectFn>,
    pub(crate) ax_set_selected_text_range: Arc<RangeFn>,
}

/// The macOS host that implements the core `select_text` seam.
#[derive(Clone)]
pub struct MacSelectTextHost {
    seams: SelectTextSeams,
}

impl fmt::Debug for MacSelectTextHost {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MacSelectTextHost")
            .finish_non_exhaustive()
    }
}

impl MacSelectTextHost {
    /// Build the host wired to the live macOS platform seams.
    #[must_use]
    pub fn system() -> Self {
        Self {
            seams: system_seams(),
        }
    }

    #[cfg(test)]
    fn with_seams(seams: SelectTextSeams) -> Self {
        Self { seams }
    }
}

impl SelectTextHost for MacSelectTextHost {
    fn cached_node(&self, pid: i32, index: i64) -> CachedNodeLookup {
        (self.seams.cached_node)(pid, index)
    }

    fn cached_element(&self, pid: i32, index: i64) -> Option<ElementHandle> {
        (self.seams.cached_element)(pid, index)
    }

    fn resolve_element(&self, pid: i32, index: i64) -> Result<ElementHandle, String> {
        (self.seams.resolve_element)(pid, index)
    }

    fn record_action(&self, pid: i32, index: i64, kind: u8) {
        (self.seams.record_action)(pid, index, kind);
    }

    fn ax_select_text(
        &self,
        pid: i32,
        element: ElementHandle,
        selection: &SelectTextSelection,
    ) -> Result<String, PlatformError> {
        (self.seams.ax_select_text)(pid, element, selection)
    }

    fn ax_set_selected_text_range(
        &self,
        pid: i32,
        element: ElementHandle,
        start: i64,
        length: i64,
    ) -> Result<(), PlatformError> {
        (self.seams.ax_set_selected_text_range)(pid, element, start, length)
    }
}

/// Return the cached snapshot count and capture age in seconds for `pid`.
fn cached_snapshot_meta(pid: i32) -> Option<(usize, Option<f64>)> {
    crate::ffi::cached_snapshot_meta(pid).map(|(count, age)| (count, Some(age)))
}

/// Build the stale-index message from byte-verified pieces only.
///
/// The PDG inlines `"index "` and `" nodes"`, but literal A (38 B), the
/// age format (20 B) and literal B (49 B) are pointer/length immediates in
/// the 0.7.10 dump (`p4-select-text-helpers.md` §3). This keeps the existing
/// typed index refusal for the out-of-range branch instead of inventing bytes.
#[must_use]
pub(crate) fn snapshot_index_error_builder(
    index: i64,
    cached_node_count: Option<usize>,
    cache_age_seconds: Option<f64>,
) -> Option<String> {
    let Some(node_count) = cached_node_count else {
        return Some(ERROR_NO_CACHED_SNAPSHOT.to_owned());
    };
    let _ = cache_age_seconds;
    let in_range = index >= 0 && usize::try_from(index).is_ok_and(|position| position < node_count);
    if in_range {
        return None;
    }
    Some(BindingError::IndexOutOfRange { index, node_count }.to_string())
}

/// Run one cached snapshot lookup and build the stale-index message.
#[must_use]
pub(crate) fn snapshot_index_error_with(
    index: i64,
    lookup: impl FnOnce() -> Option<(usize, Option<f64>)>,
) -> Option<String> {
    match lookup() {
        Some((node_count, age)) => snapshot_index_error_builder(index, Some(node_count), age),
        None => snapshot_index_error_builder(index, None, None),
    }
}

/// Return the overlay target point for one indexed action.
///
/// The 0.7.10 body is a stub, so this follows the documented port contract:
/// the centre of a usable live frame, else the centre of cached node geometry,
/// else `None` (`p4-select-text-helpers.md` §4).
#[must_use]
pub(crate) fn preferred_index_target_point(
    node_position: Option<[f64; 2]>,
    node_size: Option<[f64; 2]>,
    live_frame: Option<[f64; 4]>,
) -> Option<(f64, f64)> {
    if let Some([x, y, width, height]) = live_frame {
        if x.is_finite()
            && y.is_finite()
            && width.is_finite()
            && height.is_finite()
            && width > 0.0
            && height > 0.0
        {
            return Some((x + width / 2.0, y + height / 2.0));
        }
    }
    let (position, size) = (node_position?, node_size?);
    if !position.iter().all(|value| value.is_finite())
        || !size.iter().all(|value| value.is_finite())
    {
        return None;
    }
    Some((position[0] + size[0] / 2.0, position[1] + size[1] / 2.0))
}

/// One last-action marker stored per pid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LastActionMarker {
    /// The action kind raw value.
    pub(crate) kind: u8,
    /// The target process id.
    pub(crate) pid: i32,
    /// The marker point.
    pub(crate) point: (f64, f64),
    /// The optional end point.
    pub(crate) end_point: Option<(f64, f64)>,
}

/// Describe one action marker to record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ActionRecord {
    /// The action kind raw value.
    pub(crate) kind: u8,
    /// The target process id.
    pub(crate) pid: i32,
    /// The marker point; `None` skips recording.
    pub(crate) point: Option<(f64, f64)>,
    /// The optional end point.
    pub(crate) end_point: Option<(f64, f64)>,
    /// Whether to notify the overlay with the point.
    pub(crate) show_overlay: bool,
}

/// Store one marker per pid and notify the overlay only when requested.
///
/// A `None` point skips recording and the overlay, matching the callers that
/// skip `recordAction` when `preferredIndexTargetPoint` returns nil.
pub(crate) fn record_action_at_point(
    markers: &mut HashMap<i32, LastActionMarker>,
    record: ActionRecord,
    overlay: impl FnOnce((f64, f64)),
) -> Option<LastActionMarker> {
    let point = record.point?;
    let marker = LastActionMarker {
        kind: record.kind,
        pid: record.pid,
        point,
        end_point: record.end_point,
    };
    markers.insert(record.pid, marker);
    if record.show_overlay {
        overlay(point);
    }
    Some(marker)
}

fn last_action_markers() -> &'static Mutex<HashMap<i32, LastActionMarker>> {
    static MARKERS: OnceLock<Mutex<HashMap<i32, LastActionMarker>>> = OnceLock::new();
    MARKERS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Record one action marker for the cached element at `index`.
pub(crate) fn record_action_for_index(pid: i32, index: i64, kind: u8) {
    let live_frame = crate::ffi::cached_element_handle(pid, index)
        .and_then(crate::ffi::element_by_handle)
        .and_then(|element| crate::ffi::element_frame(&element));
    let point = preferred_index_target_point(None, None, live_frame);
    let mut markers = last_action_markers()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let _ = record_action_at_point(
        &mut markers,
        ActionRecord {
            kind,
            pid,
            point,
            end_point: None,
            show_overlay: true,
        },
        |_point| {
            // Overlay.Controller.shared is a SwiftUI surface that is not part
            // of this crate's notes, so only the marker store is updated.
        },
    );
}

/// Find the UTF-16 selection range for one text match.
///
/// A prefix must sit immediately before the match and a suffix immediately
/// after it. The occurrence ordering and failure text are not recovered
/// (`p4-select-text-helpers.md` §6), so this scans left to right and returns
/// `None` when no occurrence satisfies the optional context.
#[must_use]
pub(crate) fn text_selection_range(
    haystack: &str,
    selection: &SelectTextSelection,
) -> Option<(isize, isize)> {
    let haystack_units: Vec<u16> = haystack.encode_utf16().collect();
    let text_units: Vec<u16> = selection.text.encode_utf16().collect();
    if text_units.is_empty() || haystack_units.len() < text_units.len() {
        return None;
    }
    let prefix_units: Vec<u16> = selection
        .prefix
        .as_deref()
        .map_or_else(Vec::new, |value| value.encode_utf16().collect());
    let suffix_units: Vec<u16> = selection
        .suffix
        .as_deref()
        .map_or_else(Vec::new, |value| value.encode_utf16().collect());
    let last_start = haystack_units.len() - text_units.len();
    let start = (0..=last_start).find(|start| {
        let end = *start + text_units.len();
        if haystack_units.get(*start..end) != Some(text_units.as_slice()) {
            return false;
        }
        let prefix_matches = prefix_units.is_empty()
            || start
                .checked_sub(prefix_units.len())
                .and_then(|prefix_start| haystack_units.get(prefix_start..*start))
                == Some(prefix_units.as_slice());
        let suffix_matches = suffix_units.is_empty()
            || haystack_units.get(end..end.saturating_add(suffix_units.len()))
                == Some(suffix_units.as_slice());
        prefix_matches && suffix_matches
    })?;
    let location = isize::try_from(start).ok()?;
    let length = isize::try_from(text_units.len()).ok()?;
    let range = match selection.selection {
        Selection::Text => (location, length),
        Selection::CursorBefore => (location, 0),
        Selection::CursorAfter => (location.checked_add(length)?, 0),
    };
    Some(range)
}

/// The injected operations for one text-match selection.
pub(crate) struct TextSelectBackend<R, S> {
    /// Read the current element text.
    pub(crate) read_value: R,
    /// Write the selected range.
    pub(crate) set_range: S,
}

/// Select matching text through injected read and range-write callbacks.
///
/// # Errors
///
/// Return [`PlatformError::Unavailable`] when the current text is unreadable
/// or the requested text has no match. The PDG marks the match-failure text
/// as unverified, so no new literal is invented here.
pub(crate) fn select_text_with<R, S>(
    selection: &SelectTextSelection,
    backend: &TextSelectBackend<R, S>,
) -> Result<String, PlatformError>
where
    R: Fn() -> Option<String>,
    S: Fn(isize, isize) -> Result<(), PlatformError>,
{
    let current = (backend.read_value)().ok_or(PlatformError::Unavailable)?;
    let (start, length) =
        text_selection_range(&current, selection).ok_or(PlatformError::Unavailable)?;
    (backend.set_range)(start, length)?;
    Ok(selection.text.clone())
}

/// Convert handler range arguments into `isize` range components.
#[must_use]
pub(crate) fn range_arguments(start: i64, length: i64) -> Option<(isize, isize)> {
    Some((isize::try_from(start).ok()?, isize::try_from(length).ok()?))
}

/// Validate the explicit-action window and snapshot anchor for `select_text`.
///
/// This mirrors the recovery handler order: the window, screenshot and snapshot
/// checks run before the cached lookup, with `needsSnapshot = true` and
/// `needsGeometry = false` (`p4-select-text-helpers.md` §7).
#[must_use]
pub fn prepare_select_text_anchor(
    pid: i32,
    window_id: Option<u32>,
    screenshot_id: Option<&str>,
    state: &(impl ActionWindowState + ?Sized),
) -> Option<ToolFailure> {
    let request = PreflightRequest {
        pid: Some(pid),
        app: None,
        window_id,
        screenshot_id,
        needs_snapshot: true,
        needs_geometry: false,
    };
    prepare_explicit_action_window(pid, &request, state)
}

fn system_cached_node(pid: i32, index: i64) -> CachedNodeLookup {
    let meta = cached_snapshot_meta(pid);
    if meta.is_none() {
        return CachedNodeLookup::MissingSnapshot;
    }
    match snapshot_index_error_with(index, || meta) {
        Some(message) => CachedNodeLookup::IndexError(message),
        None => CachedNodeLookup::Present,
    }
}

fn system_cached_element(pid: i32, index: i64) -> Option<ElementHandle> {
    crate::ffi::cached_element_handle(pid, index).map(ElementHandle)
}

fn system_resolve_element(pid: i32, index: i64) -> Result<ElementHandle, String> {
    if let Some(path) = crate::ffi::cached_node_path(pid, index) {
        let element = crate::ffi::resolve_element(pid, &path)
            .map_err(|_| PlatformError::Unavailable.to_string())?;
        return Ok(ElementHandle(crate::ffi::intern_element(element)));
    }
    // The cached snapshot node paths are not retained in this crate yet.
    crate::ffi::cached_element_handle(pid, index)
        .map(ElementHandle)
        .ok_or_else(|| PlatformError::Unavailable.to_string())
}

fn system_record_action(pid: i32, index: i64, kind: u8) {
    record_action_for_index(pid, index, kind);
}

fn system_ax_select_text(
    _pid: i32,
    element: ElementHandle,
    selection: &SelectTextSelection,
) -> Result<String, PlatformError> {
    let target = crate::ffi::element_by_handle(element.0).ok_or(PlatformError::Unavailable)?;
    let backend = TextSelectBackend {
        read_value: || read_ax_value(&target),
        set_range: |start, length| {
            crate::ffi::set_selected_text_range(&target, start, length).map_err(PlatformError::from)
        },
    };
    select_text_with(selection, &backend)
}

fn read_ax_value(element: &AxElement) -> Option<String> {
    string_from_raw(crate::ffi::copy_attribute_raw(element, "AXValue").1)
}

fn system_ax_set_selected_text_range(
    _pid: i32,
    element: ElementHandle,
    start: i64,
    length: i64,
) -> Result<(), PlatformError> {
    let target = crate::ffi::element_by_handle(element.0).ok_or(PlatformError::Unavailable)?;
    let (location, range_length) =
        range_arguments(start, length).ok_or(PlatformError::Unavailable)?;
    crate::ffi::set_selected_text_range(&target, location, range_length)
        .map_err(PlatformError::from)
}

fn system_seams() -> SelectTextSeams {
    SelectTextSeams {
        cached_node: Arc::new(system_cached_node),
        cached_element: Arc::new(system_cached_element),
        resolve_element: Arc::new(system_resolve_element),
        record_action: Arc::new(system_record_action),
        ax_select_text: Arc::new(system_ax_select_text),
        ax_set_selected_text_range: Arc::new(system_ax_set_selected_text_range),
    }
}

#[cfg(test)]
mod tests;

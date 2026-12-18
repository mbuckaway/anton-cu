// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS `select_text` host over the existing AX reader layer (RE4 RT42).
//!
//! The cached snapshot store, element cache and the `AXAction.selectText`
//! bodies are not decompiled (Gap 43), so those system seams degrade to a
//! typed refusal or an empty lookup instead of inventing a delivery path. No
//! global post, low-level HID call or cursor warp exists here.

use std::fmt;
use std::sync::Arc;

use cu_core::input::select_text::{
    CachedNodeLookup, ElementHandle, SelectTextHost, SelectTextSelection,
};
use cu_core::platform::PlatformError;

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

fn system_seams() -> SelectTextSeams {
    SelectTextSeams {
        cached_node: Arc::new(|_pid, _index| CachedNodeLookup::MissingSnapshot),
        cached_element: Arc::new(|_pid, _index| None),
        resolve_element: Arc::new(|_pid, _index| Err(PlatformError::Unavailable.to_string())),
        record_action: Arc::new(|_pid, _index, _kind| {}),
        ax_select_text: Arc::new(|_pid, _element, _selection| Err(PlatformError::Unavailable)),
        ax_set_selected_text_range: Arc::new(|_pid, _element, _start, _length| {
            Err(PlatformError::Unavailable)
        }),
    }
}

#[cfg(test)]
mod tests;

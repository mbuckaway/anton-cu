// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS `perform_secondary_action` host over the existing AX reader layer
//! (RE4 RT42).
//!
//! The snapshot store, action dispatch, semantic menu path and open-menu
//! probe bodies are not decompiled (Gap 43), so those system seams degrade to
//! a typed refusal or an empty answer instead of inventing a delivery path.
//! No global post, low-level HID call or cursor warp exists here.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use cu_core::error::ToolFailure;
use cu_core::input::secondary_action::{ElementHandle, SecondaryActionHost, TargetLookup};
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;

type LookupFn = dyn Fn(i32, i64) -> TargetLookup + Send + Sync;
type RecordFn = dyn Fn(i32, i64, u8) + Send + Sync;
type ReleaseFn = dyn Fn(i32) + Send + Sync;
type BlockedFn = dyn Fn(i32, i64, ElementHandle) -> Option<bool> + Send + Sync;
type WindowFn = dyn Fn(i32, ElementHandle) -> Option<u32> + Send + Sync;
type InvalidateFn = dyn Fn(i32) + Send + Sync;
type PerformFn = dyn Fn(i32, ElementHandle, &str) -> Result<(), PlatformError> + Send + Sync;
type SemanticFn = dyn Fn(i32, i64, &str, Option<u32>) -> OkResult + Send + Sync;
type ObserveFn = dyn Fn(i32) -> Option<bool> + Send + Sync;
type SleepFn = dyn Fn(Duration) + Send + Sync;

/// Hold the injected callbacks that back [`MacSecondaryActionHost`].
#[derive(Clone)]
pub(crate) struct SecondaryActionSeams {
    pub(crate) lookup_target: Arc<LookupFn>,
    pub(crate) record_action: Arc<RecordFn>,
    pub(crate) release_context_menu: Arc<ReleaseFn>,
    pub(crate) native_sheet_blocked: Arc<BlockedFn>,
    pub(crate) host_window_id: Arc<WindowFn>,
    pub(crate) burst_invalidate: Arc<InvalidateFn>,
    pub(crate) perform_action: Arc<PerformFn>,
    pub(crate) perform_semantic_menu_action: Arc<SemanticFn>,
    pub(crate) observe_open_menu: Arc<ObserveFn>,
    pub(crate) sleep: Arc<SleepFn>,
}

/// The macOS host that implements the core `perform_secondary_action` seam.
#[derive(Clone)]
pub struct MacSecondaryActionHost {
    seams: SecondaryActionSeams,
}

impl fmt::Debug for MacSecondaryActionHost {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MacSecondaryActionHost")
            .finish_non_exhaustive()
    }
}

impl MacSecondaryActionHost {
    /// Build the host wired to the live macOS platform seams.
    #[must_use]
    pub fn system() -> Self {
        Self {
            seams: system_seams(),
        }
    }

    #[cfg(test)]
    fn with_seams(seams: SecondaryActionSeams) -> Self {
        Self { seams }
    }
}

impl SecondaryActionHost for MacSecondaryActionHost {
    fn lookup_target(&self, pid: i32, index: i64) -> TargetLookup {
        (self.seams.lookup_target)(pid, index)
    }

    fn record_action(&self, pid: i32, index: i64, kind: u8) {
        (self.seams.record_action)(pid, index, kind);
    }

    fn release_context_menu(&self, pid: i32) {
        (self.seams.release_context_menu)(pid);
    }

    fn native_sheet_blocked(&self, pid: i32, index: i64, element: ElementHandle) -> Option<bool> {
        (self.seams.native_sheet_blocked)(pid, index, element)
    }

    fn host_window_id(&self, pid: i32, element: ElementHandle) -> Option<u32> {
        (self.seams.host_window_id)(pid, element)
    }

    fn burst_invalidate(&self, pid: i32) {
        (self.seams.burst_invalidate)(pid);
    }

    fn perform_action(
        &self,
        pid: i32,
        element: ElementHandle,
        action: &str,
    ) -> Result<(), PlatformError> {
        (self.seams.perform_action)(pid, element, action)
    }

    fn perform_semantic_menu_action(
        &self,
        pid: i32,
        index: i64,
        action: &str,
        window_id: Option<u32>,
    ) -> OkResult {
        (self.seams.perform_semantic_menu_action)(pid, index, action, window_id)
    }

    fn observe_open_menu(&self, pid: i32) -> Option<bool> {
        (self.seams.observe_open_menu)(pid)
    }

    fn sleep(&self, duration: Duration) {
        (self.seams.sleep)(duration);
    }
}

fn unavailable_result() -> OkResult {
    ToolFailure::preflight(PlatformError::Unavailable.to_string()).into_result()
}

fn system_seams() -> SecondaryActionSeams {
    SecondaryActionSeams {
        lookup_target: Arc::new(|_pid, _index| TargetLookup::MissingSnapshot),
        record_action: Arc::new(|_pid, _index, _kind| {}),
        release_context_menu: Arc::new(|_pid| {}),
        native_sheet_blocked: Arc::new(|_pid, _index, _element| None),
        host_window_id: Arc::new(|_pid, _element| None),
        burst_invalidate: Arc::new(|_pid| {}),
        perform_action: Arc::new(|_pid, _element, _action| Err(PlatformError::Unavailable)),
        perform_semantic_menu_action: Arc::new(|_pid, _index, _action, _window_id| {
            unavailable_result()
        }),
        observe_open_menu: Arc::new(|_pid| None),
        sleep: Arc::new(std::thread::sleep),
    }
}

#[cfg(test)]
mod tests;

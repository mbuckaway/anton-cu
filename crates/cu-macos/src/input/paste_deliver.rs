// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS `paste` host, delivery transaction and clipboard restore
//! (RE4 RT43).
//!
//! `runPreparedPaste` and its delivery layer are not decompiled (Gap 43), so
//! the live host degrades to a typed refusal and the clipboard transaction is
//! exercised through injected seams. The transaction saves the clipboard,
//! writes the normalized payload, posts a pid-scoped paste action and restores
//! the saved clipboard on write and post failure. On a successful post the
//! temporary clipboard is retained and the fixture-pinned unobserved result is
//! returned (`input/paste-delivery.json`, U-32), because paste completion is
//! not observed and the clipboard fingerprint stays unchanged. Empty text is
//! refused before any clipboard or delivery work. No global post, low-level
//! HID call or cursor warp exists here.

use std::fmt;
use std::sync::Arc;

use cu_core::error::ToolFailure;
use cu_core::input::paste::{
    Activation, ERROR_EMPTY_PASTE, ElementHandle, PasteHost, PasteTarget, PendingPasteOperation,
    PreparedPaste, TextRange, WindowInfo, unobserved_delivery,
};
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;

/// Hold the clipboard state saved before one paste transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardState {
    /// The saved plain-text clipboard content, when present.
    pub text: Option<String>,
}

type SaveClipboardFn = dyn Fn() -> Option<ClipboardState> + Send + Sync;
type WriteClipboardFn = dyn Fn(&str, &str) -> Result<(), PlatformError> + Send + Sync;
type RestoreClipboardFn = dyn Fn(&ClipboardState) + Send + Sync;
type PostPasteFn = dyn Fn(i32, u32) -> Result<(), PlatformError> + Send + Sync;

/// Hold the injected callbacks for one clipboard paste transaction.
#[derive(Clone)]
pub(crate) struct PasteDeliverySeams {
    pub(crate) save_clipboard: Arc<SaveClipboardFn>,
    pub(crate) write_clipboard: Arc<WriteClipboardFn>,
    pub(crate) restore_clipboard: Arc<RestoreClipboardFn>,
    pub(crate) post_paste: Arc<PostPasteFn>,
}

type ExplicitWindowFn = dyn Fn(i32, u32) -> Option<WindowInfo> + Send + Sync;
type KeyboardWindowFn = dyn Fn(i32) -> Option<WindowInfo> + Send + Sync;
type PreferredWindowFn = dyn Fn(i32) -> Option<WindowInfo> + Send + Sync;
type ResolveWindowFn = dyn Fn(i32) -> Option<WindowInfo> + Send + Sync;
type GuardFn = dyn Fn(&PasteTarget, &PendingPasteOperation) -> Option<OkResult> + Send + Sync;
type FocusFn = dyn Fn(i32) -> Option<ElementHandle> + Send + Sync;
type NativeFocusFn = dyn Fn(&PasteTarget) -> Option<ElementHandle> + Send + Sync;
type BoundFn = dyn Fn(&PasteTarget) -> bool + Send + Sync;
type PreserveFn = dyn Fn(&PasteTarget) -> Option<OkResult> + Send + Sync;
type HostWindowFn = dyn Fn(ElementHandle) -> Option<u32> + Send + Sync;
type StringFn = dyn Fn(ElementHandle) -> Option<String> + Send + Sync;
type RangeFn = dyn Fn(ElementHandle) -> Option<TextRange> + Send + Sync;
type EqualFn = dyn Fn(ElementHandle, ElementHandle) -> bool + Send + Sync;
type AncestorFn = dyn Fn(ElementHandle, usize) -> bool + Send + Sync;
type CompleteFn = dyn Fn(&PasteTarget) + Send + Sync;
type BeginFn = dyn Fn(&Activation) -> bool + Send + Sync;
type EndFn = dyn Fn(&Activation, bool) + Send + Sync;
type TerminatedFn = dyn Fn(i32) -> bool + Send + Sync;
type FrontmostFn = dyn Fn() -> Option<i32> + Send + Sync;
type RunFn = dyn Fn(&PasteTarget, &PreparedPaste) -> OkResult + Send + Sync;

/// Hold the injected callbacks that back [`MacPasteHost`].
#[derive(Clone)]
pub(crate) struct PasteSeams {
    pub(crate) explicit_action_window: Arc<ExplicitWindowFn>,
    pub(crate) explicit_keyboard_window: Arc<KeyboardWindowFn>,
    pub(crate) preferred_window_from_list: Arc<PreferredWindowFn>,
    pub(crate) resolve_window: Arc<ResolveWindowFn>,
    pub(crate) pending_editor_write_guard: Arc<GuardFn>,
    pub(crate) focused_text_element: Arc<FocusFn>,
    pub(crate) focused_native_text_element: Arc<NativeFocusFn>,
    pub(crate) preparation_is_bound: Arc<BoundFn>,
    pub(crate) preserve_inactive_text_focus: Arc<PreserveFn>,
    pub(crate) host_window_id: Arc<HostWindowFn>,
    pub(crate) string_value: Arc<StringFn>,
    pub(crate) selected_text_range: Arc<RangeFn>,
    pub(crate) element_equal: Arc<EqualFn>,
    pub(crate) web_area_ancestor: Arc<AncestorFn>,
    pub(crate) complete_renderer_preparation: Arc<CompleteFn>,
    pub(crate) begin_activation: Arc<BeginFn>,
    pub(crate) end_activation: Arc<EndFn>,
    pub(crate) app_terminated: Arc<TerminatedFn>,
    pub(crate) frontmost_pid: Arc<FrontmostFn>,
    pub(crate) run_prepared_paste: Arc<RunFn>,
}

/// The macOS host that implements the core `paste` seam.
#[derive(Clone)]
pub struct MacPasteHost {
    seams: PasteSeams,
}

impl fmt::Debug for MacPasteHost {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MacPasteHost")
            .finish_non_exhaustive()
    }
}

impl MacPasteHost {
    /// Build the host wired to the live macOS platform seams.
    #[must_use]
    pub fn system() -> Self {
        Self {
            seams: system_seams(),
        }
    }

    #[cfg(test)]
    fn with_seams(seams: PasteSeams) -> Self {
        Self { seams }
    }
}

impl PasteHost for MacPasteHost {
    fn explicit_action_window(&self, pid: i32, window_id: u32) -> Option<WindowInfo> {
        (self.seams.explicit_action_window)(pid, window_id)
    }

    fn explicit_keyboard_window(&self, pid: i32) -> Option<WindowInfo> {
        (self.seams.explicit_keyboard_window)(pid)
    }

    fn preferred_window_from_list(&self, pid: i32) -> Option<WindowInfo> {
        (self.seams.preferred_window_from_list)(pid)
    }

    fn resolve_window(&self, pid: i32) -> Option<WindowInfo> {
        (self.seams.resolve_window)(pid)
    }

    fn pending_editor_write_guard(
        &self,
        target: &PasteTarget,
        operation: &PendingPasteOperation,
    ) -> Option<OkResult> {
        (self.seams.pending_editor_write_guard)(target, operation)
    }

    fn focused_text_element(&self, pid: i32) -> Option<ElementHandle> {
        (self.seams.focused_text_element)(pid)
    }

    fn focused_native_text_element(&self, target: &PasteTarget) -> Option<ElementHandle> {
        (self.seams.focused_native_text_element)(target)
    }

    fn preparation_is_bound(&self, target: &PasteTarget) -> bool {
        (self.seams.preparation_is_bound)(target)
    }

    fn preserve_inactive_text_focus(&self, target: &PasteTarget) -> Option<OkResult> {
        (self.seams.preserve_inactive_text_focus)(target)
    }

    fn host_window_id(&self, element: ElementHandle) -> Option<u32> {
        (self.seams.host_window_id)(element)
    }

    fn string_value(&self, element: ElementHandle) -> Option<String> {
        (self.seams.string_value)(element)
    }

    fn selected_text_range(&self, element: ElementHandle) -> Option<TextRange> {
        (self.seams.selected_text_range)(element)
    }

    fn element_equal(&self, first: ElementHandle, second: ElementHandle) -> bool {
        (self.seams.element_equal)(first, second)
    }

    fn web_area_ancestor(&self, element: ElementHandle, max_depth: usize) -> bool {
        (self.seams.web_area_ancestor)(element, max_depth)
    }

    fn complete_renderer_preparation(&self, target: &PasteTarget) {
        (self.seams.complete_renderer_preparation)(target);
    }

    fn begin_activation(&self, activation: &Activation) -> bool {
        (self.seams.begin_activation)(activation)
    }

    fn end_activation(&self, activation: &Activation, activated: bool) {
        (self.seams.end_activation)(activation, activated);
    }

    fn app_terminated(&self, pid: i32) -> bool {
        (self.seams.app_terminated)(pid)
    }

    fn frontmost_pid(&self) -> Option<i32> {
        (self.seams.frontmost_pid)()
    }

    fn run_prepared_paste(&self, target: &PasteTarget, prepared: &PreparedPaste) -> OkResult {
        (self.seams.run_prepared_paste)(target, prepared)
    }
}

fn unavailable_result() -> OkResult {
    ToolFailure::preflight(PlatformError::Unavailable.to_string()).into_result()
}

fn failure_result(error: &str) -> OkResult {
    let mut result = OkResult {
        error_code: None,
        recovery: None,
        ax_error: None,
        ok: false,
        error: None,
        editor_write_diagnosis: None,
        selected_text: None,
        occluded: None,
        verified: None,
        verification_required: None,
        effect: None,
        message: None,
        used_backend: None,
        foreground_changed: None,
        user_intervened: None,
        window_id: None,
        window_ready: None,
        reused_existing: None,
    };
    result.error = Some(error.to_owned());
    result
}

/// Deliver one prepared paste with the fixture-pinned clipboard rule.
///
/// Empty text is refused before any clipboard or delivery work. The saved
/// clipboard is restored after a write failure and after a failed pid-scoped
/// post. A successful post retains the temporary clipboard and returns the
/// unobserved delivery result (`input/paste-delivery.json`, U-32).
pub(crate) fn deliver_prepared_paste(
    target: &PasteTarget,
    prepared: &PreparedPaste,
    seams: &PasteDeliverySeams,
) -> OkResult {
    if prepared.text.is_empty() {
        return failure_result(ERROR_EMPTY_PASTE);
    }
    let Some(saved) = (seams.save_clipboard)() else {
        return unavailable_result();
    };
    if let Err(error) = (seams.write_clipboard)(&prepared.text, &prepared.format) {
        (seams.restore_clipboard)(&saved);
        return failure_result(&error.to_string());
    }
    let posted = (seams.post_paste)(target.pid, target.window_id);
    match posted {
        Ok(()) => unobserved_delivery(target.window_id),
        Err(error) => {
            (seams.restore_clipboard)(&saved);
            failure_result(&error.to_string())
        }
    }
}

fn system_delivery_seams() -> PasteDeliverySeams {
    PasteDeliverySeams {
        save_clipboard: Arc::new(|| None),
        write_clipboard: Arc::new(|_text, _format| Err(PlatformError::Unavailable)),
        restore_clipboard: Arc::new(|_state| {}),
        post_paste: Arc::new(system_post_paste),
    }
}

fn system_post_paste(pid: i32, _window_id: u32) -> Result<(), PlatformError> {
    if pid <= 0 {
        return Err(PlatformError::Denied);
    }
    Err(PlatformError::Unavailable)
}

fn system_run_prepared_paste(target: &PasteTarget, prepared: &PreparedPaste) -> OkResult {
    deliver_prepared_paste(target, prepared, &system_delivery_seams())
}

fn system_seams() -> PasteSeams {
    PasteSeams {
        explicit_action_window: Arc::new(|_pid, _window_id| None),
        explicit_keyboard_window: Arc::new(|_pid| None),
        preferred_window_from_list: Arc::new(|_pid| None),
        resolve_window: Arc::new(|_pid| None),
        pending_editor_write_guard: Arc::new(|_target, _operation| Some(unavailable_result())),
        focused_text_element: Arc::new(|_pid| None),
        focused_native_text_element: Arc::new(|_target| None),
        preparation_is_bound: Arc::new(|_target| false),
        preserve_inactive_text_focus: Arc::new(|_target| None),
        host_window_id: Arc::new(|_element| None),
        string_value: Arc::new(|_element| None),
        selected_text_range: Arc::new(|_element| None),
        element_equal: Arc::new(|_first, _second| false),
        web_area_ancestor: Arc::new(|_element, _max_depth| false),
        complete_renderer_preparation: Arc::new(|_target| {}),
        begin_activation: Arc::new(|_activation| false),
        end_activation: Arc::new(|_activation, _activated| {}),
        app_terminated: Arc::new(|_pid| true),
        frontmost_pid: Arc::new(|| None),
        run_prepared_paste: Arc::new(system_run_prepared_paste),
    }
}

#[cfg(test)]
mod tests;

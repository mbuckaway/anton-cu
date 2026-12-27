// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS `paste` host, delivery transaction and clipboard restore
//! (RE4 RT43).
//!
//! The clipboard transaction, synthetic Cmd+V post, focus helpers and pending
//! editor-write guard follow `docs/re/notes/p4-paste-helpers.md` and the U-32
//! fixture (`input/paste-delivery.json`). The transaction saves the clipboard,
//! writes the normalized payload, posts a pid-scoped Cmd+V and restores the
//! saved clipboard when a failure leaves the board unchanged. On a successful
//! post the temporary clipboard is retained and registered for a shutdown
//! restore that skips a board another process changed. Empty text is refused
//! before any clipboard or delivery work. Undecoded failure literals and
//! helper bodies keep a typed refusal instead of inventing bytes. No global
//! post, low-level HID call or cursor warp exists here.

use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use cu_core::input::paste::{
    Activation, ERROR_EMPTY_PASTE, ElementHandle, FORMAT_HTML, FORMAT_MD, FORMAT_TEXT, PasteHost,
    PasteTarget, PendingPasteOperation, PreparedPaste, TextRange, WindowInfo, unobserved_delivery,
};
use cu_core::input::pending_writes::{Entry, Operation, PendingEditorWrites};
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;
use objc2_app_kit::{NSRunningApplication, NSWorkspace};

use crate::ffi::{AxElement, RawAxWindow};
use crate::input::post::{EventSpec, PostError};
use crate::input::set_value::{PendingGuardInputs, pending_editor_write_guard};
use crate::input::type_text::string_from_raw;

/// The per-call AX messaging timeout in seconds.
const AX_TIMEOUT_SECONDS: f32 = 0.2;

/// The `kAXErrorNoValue` code returned when no focused UI element exists.
const K_AX_ERROR_NO_VALUE: i32 = -25212;

/// The exact refusal when the prepared window lost the requested editor.
pub(crate) const ERROR_PREPARED_EDITOR_MISSING: &str =
    "prepared window no longer contains the requested editor; no input attempted";

/// The exact refusal when no live renderer text focus exists.
pub(crate) const ERROR_NO_LIVE_RENDERER_FOCUS: &str =
    "prepared window still has no live renderer text focus; no input attempted";

/// The macOS virtual key code for `v` (Cmd+V).
pub(crate) const PASTE_KEYCODE_V: u16 = 9;

/// The CoreGraphics Command modifier flag.
pub(crate) const PASTE_KEY_FLAGS_CMD: u64 = 0x0010_0000;

/// The text area role accepted as a live renderer focus.
const ROLE_TEXT_AREA: &str = "AXTextArea";

/// The text field role accepted as a native text element.
const ROLE_TEXT_FIELD: &str = "AXTextField";

/// The web area role searched before renderer preparation.
const ROLE_WEB_AREA: &str = "AXWebArea";

/// The native text traversal limit (512 nodes).
const NATIVE_TRAVERSAL_LIMIT: usize = 512;

/// Hold the clipboard state saved before one paste transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardState {
    /// The saved plain-text clipboard content, when present.
    pub text: Option<String>,
    /// The pasteboard change count captured with the save.
    pub generation: i64,
}

type SaveClipboardFn = dyn Fn() -> Option<ClipboardState> + Send + Sync;
type WriteClipboardFn = dyn Fn(&str, &str) -> Result<(), PlatformError> + Send + Sync;
type RestoreClipboardFn = dyn Fn(&ClipboardState) -> Result<(), PlatformError> + Send + Sync;
type PostPasteFn = dyn Fn(i32, u32) -> Result<(), PlatformError> + Send + Sync;
type ClipboardGenerationFn = dyn Fn() -> Option<i64> + Send + Sync;
type RegisterPendingFn = dyn Fn(&ClipboardState, Option<i64>) + Send + Sync;

/// Hold the injected callbacks for one clipboard paste transaction.
#[derive(Clone)]
pub(crate) struct PasteDeliverySeams {
    pub(crate) save_clipboard: Arc<SaveClipboardFn>,
    pub(crate) write_clipboard: Arc<WriteClipboardFn>,
    pub(crate) restore_clipboard: Arc<RestoreClipboardFn>,
    pub(crate) post_paste: Arc<PostPasteFn>,
    pub(crate) clipboard_generation: Arc<ClipboardGenerationFn>,
    pub(crate) register_pending_restore: Arc<RegisterPendingFn>,
}

/// One shutdown restore summary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShutdownSummary {
    /// The number of saved clipboards restored.
    pub restored: usize,
    /// The number of saved clipboards skipped because the board changed.
    pub skipped_changed: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PendingEntry {
    saved: ClipboardState,
    expected_generation: Option<i64>,
}

/// Hold the clipboard snapshots retained for a shutdown restore.
#[derive(Debug, Default)]
pub struct PendingClipboardRestoration {
    entries: Vec<PendingEntry>,
}

impl PendingClipboardRestoration {
    /// Create an empty pending-restoration registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Register one saved clipboard with the generation it expects at shutdown.
    pub fn register(&mut self, saved: ClipboardState, expected_generation: Option<i64>) {
        self.entries.push(PendingEntry {
            saved,
            expected_generation,
        });
    }

    /// Restore every entry whose board generation is still unchanged.
    pub fn restore_all_if_unchanged(
        &mut self,
        current_generation: Option<i64>,
        mut restore: impl FnMut(&ClipboardState),
    ) -> ShutdownSummary {
        let mut summary = ShutdownSummary::default();
        for entry in self.entries.drain(..) {
            if entry.expected_generation == current_generation {
                restore(&entry.saved);
                summary.restored += 1;
            } else {
                summary.skipped_changed += 1;
            }
        }
        summary
    }
}

/// Restore pending saved clipboards through injected generation and restore callbacks.
///
/// Restore each registered snapshot only when the current board generation
/// still equals its expected generation; count a changed board as skipped.
#[must_use]
pub fn restore_pending_clipboard_with(
    registry: &mut PendingClipboardRestoration,
    current_generation: impl FnOnce() -> Option<i64>,
    restore: impl FnMut(&ClipboardState),
) -> ShutdownSummary {
    let generation = current_generation();
    registry.restore_all_if_unchanged(generation, restore)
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
type BeginFn = dyn Fn(&cu_core::input::paste::Activation) -> bool + Send + Sync;
type EndFn = dyn Fn(&cu_core::input::paste::Activation, bool) + Send + Sync;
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

    fn begin_activation(&self, activation: &cu_core::input::paste::Activation) -> bool {
        (self.seams.begin_activation)(activation)
    }

    fn end_activation(&self, activation: &cu_core::input::paste::Activation, activated: bool) {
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
    cu_core::error::ToolFailure::preflight(PlatformError::Unavailable.to_string()).into_result()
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

fn typed_refusal() -> Box<OkResult> {
    Box::new(unavailable_result())
}

/// Deliver one prepared paste with the fixture-pinned clipboard rule.
///
/// Empty text is refused before any clipboard or delivery work. The saved
/// clipboard is restored after a write failure and after a failed pid-scoped
/// post that left the board unchanged. A successful post retains the
/// temporary clipboard, registers the saved snapshot for a shutdown restore
/// and returns the unobserved delivery result (`input/paste-delivery.json`,
/// U-32).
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
        return match (seams.restore_clipboard)(&saved) {
            Ok(()) => failure_result(&error.to_string()),
            Err(restore_error) => failure_result(&restore_error_message(&error, restore_error)),
        };
    }
    let published_generation = (seams.clipboard_generation)();
    match (seams.post_paste)(target.pid, target.window_id) {
        Ok(()) => {
            (seams.register_pending_restore)(&saved, published_generation);
            unobserved_delivery(target.window_id)
        }
        Err(error) => match restore_if_unchanged(&saved, published_generation, seams) {
            Ok(_restored) => failure_result(&error.to_string()),
            Err(restore_error) => failure_result(&restore_error_message(&error, restore_error)),
        },
    }
}

fn restore_error_message(error: &PlatformError, restore_error: PlatformError) -> String {
    format!("{error}; clipboard restore failed: {restore_error}")
}

fn restore_if_unchanged(
    saved: &ClipboardState,
    expected_generation: Option<i64>,
    seams: &PasteDeliverySeams,
) -> Result<bool, PlatformError> {
    let current_generation = (seams.clipboard_generation)();
    if current_generation == expected_generation {
        (seams.restore_clipboard)(saved)?;
        Ok(true)
    } else {
        Ok(false)
    }
}

/// Return the CoreGraphics key-down then key-up specs for Cmd+V (U-32).
#[must_use]
pub(crate) fn paste_key_specs() -> [EventSpec; 2] {
    [
        EventSpec::Key {
            code: PASTE_KEYCODE_V,
            key_down: true,
            flags: PASTE_KEY_FLAGS_CMD,
        },
        EventSpec::Key {
            code: PASTE_KEYCODE_V,
            key_down: false,
            flags: PASTE_KEY_FLAGS_CMD,
        },
    ]
}

/// Post the pid-scoped Cmd+V key-down then key-up through injected post.
///
/// # Errors
///
/// Return [`PlatformError::Denied`] for a non-positive pid, or map a post
/// failure to [`PlatformError::Unavailable`].
pub(crate) fn post_paste_with(
    pid: i32,
    mut post: impl FnMut(i32, &EventSpec) -> Result<(), PostError>,
) -> Result<(), PlatformError> {
    if pid <= 0 {
        return Err(PlatformError::Denied);
    }
    for spec in &paste_key_specs() {
        post(pid, spec).map_err(PlatformError::from)?;
    }
    Ok(())
}

/// Write `text` for one normalized paste format through injected text write.
///
/// The exact pasteboard type per format for `md` and `html` is unrecovered
/// (`p4-paste-helpers.md` §3), so RD-32/D-35 freezes the target contract:
/// `text` writes plain text, while `md`, `html` and unknown formats refuse
/// without touching the board.
///
/// # Errors
///
/// Return [`PlatformError::Unavailable`] for a format without a verified
/// pasteboard type, or propagate the text write callback error.
pub(crate) fn write_clipboard_for_format(
    format: &str,
    text: &str,
    write_text: impl FnOnce(&str) -> Result<i64, PlatformError>,
) -> Result<(), PlatformError> {
    match format {
        FORMAT_TEXT => write_text(text).map(|_generation| ()),
        FORMAT_MD | FORMAT_HTML => Err(PlatformError::Unavailable),
        _ => Err(PlatformError::Unavailable),
    }
}

/// Return the frozen target focus-preparation binding state.
///
/// `pastePreparationIsBound` is unrecovered (RD-32/D-35), so the target
/// reports unbound and keeps the typed focus-preparation refusal.
#[must_use]
pub(crate) fn preparation_is_bound_frozen(_target: &PasteTarget) -> bool {
    false
}

/// Run the frozen target renderer-preparation completion no-op.
///
/// `completeRendererPreparation` is unrecovered (RD-32/D-35), so the target
/// performs no work instead of claiming renderer preparation.
pub(crate) fn complete_renderer_preparation_frozen(_target: &PasteTarget) {}

/// Return the frozen target activation start result.
///
/// `SyntheticActivation.begin` is unrecovered (RD-32/D-35), so the target
/// reports inactive and skips renderer preparation.
#[must_use]
pub(crate) fn begin_activation_frozen(_activation: &Activation) -> bool {
    false
}

/// Run the frozen target activation end no-op.
pub(crate) fn end_activation_frozen(_activation: &Activation, _activated: bool) {}

/// Restore one saved clipboard through injected text-write and clear calls.
///
/// # Errors
///
/// Propagate the callback error for the selected restore operation.
pub(crate) fn restore_clipboard_state_with(
    state: &ClipboardState,
    write_text: impl FnOnce(&str) -> Result<(), PlatformError>,
    clear: impl FnOnce() -> Result<(), PlatformError>,
) -> Result<(), PlatformError> {
    match &state.text {
        Some(text) => write_text(text),
        None => clear(),
    }
}

/// Report the result of one focused UI element read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FocusRead {
    /// A focused UI element was read.
    Element(u64),
    /// The read returned the exact `kAXErrorNoValue` status.
    NoValue,
    /// The read failed with another AX status.
    Error(i32),
}

/// Classify one `(status, element)` pair from the focused UI element read.
#[must_use]
pub(crate) fn classify_focused_read(status: i32, element: Option<u64>) -> FocusRead {
    if status == 0 {
        return match element {
            Some(handle) => FocusRead::Element(handle),
            None => FocusRead::Error(0),
        };
    }
    if status == K_AX_ERROR_NO_VALUE {
        FocusRead::NoValue
    } else {
        FocusRead::Error(status)
    }
}

type NativeFocusReadFn<H> = Box<dyn Fn(i32) -> Option<H>>;
type NativeHandlePredicate<H> = Box<dyn Fn(&H) -> bool>;
type NativeHandleWindowFn<H> = Box<dyn Fn(&H) -> Option<u32>>;
type NativeHandleWindowPredicate<H> = Box<dyn Fn(&H, u32) -> bool>;
type NativeAxWindowFn<H> = Box<dyn Fn(i32, u32) -> Option<H>>;
type NativeTraverseFn<H> = Box<dyn Fn(&H) -> (bool, Vec<H>)>;

/// The injected operations used to find a focused native text element.
pub(crate) struct NativeFocusBackend<H> {
    /// Read the live focused text element for a pid.
    pub(crate) focused_text_element: NativeFocusReadFn<H>,
    /// Check the LiveAXProvider node-attrs validity byte.
    pub(crate) attrs_valid: NativeHandlePredicate<H>,
    /// Read the host window id of an element.
    pub(crate) host_window_id: NativeHandleWindowFn<H>,
    /// Check whether the element is a native text element for the window.
    pub(crate) is_native_text: NativeHandleWindowPredicate<H>,
    /// Find the AX window for `(pid, window_id)`.
    pub(crate) ax_window: NativeAxWindowFn<H>,
    /// Report whether the window has a non-empty `AXSheets` array.
    pub(crate) sheets_non_empty: NativeHandlePredicate<H>,
    /// Traverse the window children, returning `(done, collected)`.
    pub(crate) traverse: NativeTraverseFn<H>,
}

/// Find a focused native text element using the recovered fallback order.
pub(crate) fn focused_native_text_element_with<H: Clone>(
    pid: i32,
    window_id: u32,
    backend: &NativeFocusBackend<H>,
) -> Option<H> {
    if let Some(candidate) = (backend.focused_text_element)(pid) {
        if (backend.attrs_valid)(&candidate)
            && (backend.host_window_id)(&candidate) == Some(window_id)
            && (backend.is_native_text)(&candidate, window_id)
        {
            return Some(candidate);
        }
    }
    let ax_window = (backend.ax_window)(pid, window_id)?;
    if (backend.sheets_non_empty)(&ax_window) {
        return None;
    }
    let (done, elements) = (backend.traverse)(&ax_window);
    if done && elements.len() == 1 {
        elements.into_iter().next()
    } else {
        None
    }
}

/// Traverse a tree up to `limit` nodes and collect native text roles.
#[must_use]
pub(crate) fn traverse_single_text_candidate<H: Clone>(
    root: H,
    limit: usize,
    role_of: impl Fn(&H) -> Option<String>,
    children_of: impl Fn(&H) -> Vec<H>,
) -> (bool, Vec<H>) {
    let mut stack = vec![root];
    let mut visited = 0_usize;
    let mut matches = Vec::new();
    let mut done = true;
    while let Some(node) = stack.pop() {
        if visited >= limit {
            done = false;
            break;
        }
        visited += 1;
        if role_of(&node).is_some_and(|role| is_native_text_role(&role)) {
            matches.push(node.clone());
        }
        stack.extend(children_of(&node));
    }
    (done, matches)
}

fn is_native_text_role(role: &str) -> bool {
    matches!(role, ROLE_TEXT_AREA | ROLE_TEXT_FIELD)
}

/// Hold one editor state entry compared across activation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EditorState {
    /// The element handle.
    pub(crate) element: u64,
    /// The role string.
    pub(crate) role: String,
    /// The value string.
    pub(crate) value: String,
    /// The 64-bit range/selection word.
    pub(crate) selection: u64,
}

impl EditorState {
    fn matches(&self, other: &Self, equal: &EqualRawFn) -> bool {
        equal(self.element, other.element)
            && self.role == other.role
            && self.value == other.value
            && self.selection == other.selection
    }
}

/// Hold one collection attempt with its provider label and collected flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CollectedStates {
    /// The collected editor states, when collection returned a list.
    pub(crate) states: Option<Vec<EditorState>>,
    /// The provider label; `None` defaults to `"unknown"`.
    pub(crate) label: Option<String>,
    /// Whether the collector reported a failed collection.
    pub(crate) flag: bool,
}

/// Hold one activation identity snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ActivationIdentity {
    /// The background owner id, when present.
    pub(crate) background_owner_id: Option<u64>,
    /// The input session id.
    pub(crate) session_id: u64,
    /// The current request context id.
    pub(crate) request_id: u64,
}

impl ActivationIdentity {
    /// Return the focus UUID (`backgroundOwnerID ?? InputSession.id`).
    #[must_use]
    pub(crate) fn focus_uuid(self) -> u64 {
        self.background_owner_id.unwrap_or(self.session_id)
    }
}

/// Hold the inputs of one `withPreservedInactiveTextFocus` call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PreserveRequest {
    /// The target process id.
    pub(crate) pid: i32,
    /// The target window id.
    pub(crate) window_id: u32,
    /// Whether the caller has a bound target.
    pub(crate) has_bound_target: bool,
    /// Whether an `AXWebArea` focused element is accepted.
    pub(crate) allow_pending_web_area: bool,
    /// The requested target element, when known.
    pub(crate) target: Option<u64>,
}

type ReadFocusedUiFn = dyn Fn(i32) -> FocusRead + Send + Sync;
type RoleOfFn = dyn Fn(u64) -> Option<String> + Send + Sync;
type HostWindowRawFn = dyn Fn(u64) -> Option<u32> + Send + Sync;
type AxWindowRawFn = dyn Fn(i32, u32) -> Option<u64> + Send + Sync;
type CollectStatesFn = dyn Fn(i32, u64) -> CollectedStates + Send + Sync;
type FrontmostRawFn = dyn Fn() -> Option<i32> + Send + Sync;
type CursorRawFn = dyn Fn() -> Option<(f64, f64)> + Send + Sync;
type MouseDownFn = dyn Fn() -> bool + Send + Sync;
type ByFFn = dyn Fn(i32, u32) -> bool + Send + Sync;
type IdentityFn = dyn Fn() -> ActivationIdentity + Send + Sync;
type BeginRawFn = dyn Fn(i32, u32, u64, u64, u64) -> bool + Send + Sync;
type EndRawFn = dyn Fn(i32, u32, bool) + Send + Sync;
type PidCallbackFn = dyn Fn(i32) + Send + Sync;
type PidWindowCallbackFn = dyn Fn(i32, u32) + Send + Sync;
type FocusRawFn = dyn Fn(i32) -> Option<u64> + Send + Sync;
type WaitPreparedFn = dyn Fn(i32, u32, &[EditorState]) -> Option<u64> + Send + Sync;
type EqualRawFn = dyn Fn(u64, u64) -> bool + Send + Sync;

/// Hold the injected callbacks for one preserved text-focus preparation.
#[derive(Clone)]
pub(crate) struct PreserveSeams {
    pub(crate) read_focused_ui: Arc<ReadFocusedUiFn>,
    pub(crate) role_of: Arc<RoleOfFn>,
    pub(crate) host_window_id: Arc<HostWindowRawFn>,
    pub(crate) ax_window: Arc<AxWindowRawFn>,
    pub(crate) collect_states: Arc<CollectStatesFn>,
    pub(crate) element_equal: Arc<EqualRawFn>,
    pub(crate) frontmost_pid: Arc<FrontmostRawFn>,
    pub(crate) cursor_point: Arc<CursorRawFn>,
    pub(crate) any_mouse_button_down: Arc<MouseDownFn>,
    pub(crate) by_f: Arc<ByFFn>,
    pub(crate) identity: Arc<IdentityFn>,
    pub(crate) begin_activation: Arc<BeginRawFn>,
    pub(crate) end_activation: Arc<EndRawFn>,
    pub(crate) request_renderer_scope_release: Arc<PidCallbackFn>,
    pub(crate) complete_renderer_preparation: Arc<PidWindowCallbackFn>,
    pub(crate) focused_text_element: Arc<FocusRawFn>,
    pub(crate) wait_for_prepared_focus: Arc<WaitPreparedFn>,
}

/// Preserve an inactive text focus and return the prepared candidate.
///
/// The return is `Ok(Some(candidate))` on success, `Ok(None)` when the helper
/// declines without a failure, or `Err(failure)` carrying the result to return
/// verbatim.
///
/// # Errors
///
/// Return the failure [`OkResult`] for a refused preparation step.
pub(crate) fn with_preserved_inactive_text_focus(
    request: PreserveRequest,
    seams: &PreserveSeams,
) -> Result<Option<u64>, Box<OkResult>> {
    let Some(ax_window) = initial_preserve_window(request, seams)? else {
        return Ok(None);
    };
    let Some(first) = collect_initial_states(request, ax_window, seams)? else {
        return Ok(None);
    };
    if !request.has_bound_target {
        return Err(typed_refusal());
    }
    if !desktop_preconditions_ok(request, seams) {
        return Err(typed_refusal());
    }
    let identity = (seams.identity)();
    let activated = (seams.begin_activation)(
        request.pid,
        request.window_id,
        identity.focus_uuid(),
        identity.request_id,
        identity.session_id,
    );
    if !activated {
        (seams.end_activation)(request.pid, request.window_id, false);
        return Err(typed_refusal());
    }
    (seams.request_renderer_scope_release)(request.pid);
    (seams.complete_renderer_preparation)(request.pid, request.window_id);
    let Some(second) = recollect_matching_states(request, ax_window, &first, seams) else {
        (seams.end_activation)(request.pid, request.window_id, true);
        return Err(typed_refusal());
    };
    let outcome = finish_preserved_focus(request, &second, seams);
    (seams.end_activation)(request.pid, request.window_id, true);
    outcome
}

/// Resolve the initial focused element and the target AX window.
///
/// # Errors
///
/// Return no failure for the declined states; the result is always `Ok` or a
/// later-step failure.
pub(crate) fn initial_preserve_window(
    request: PreserveRequest,
    seams: &PreserveSeams,
) -> Result<Option<u64>, Box<OkResult>> {
    match (seams.read_focused_ui)(request.pid) {
        FocusRead::Element(element) if request.allow_pending_web_area => {
            let accepted = (seams.role_of)(element).as_deref() == Some(ROLE_WEB_AREA)
                && (seams.host_window_id)(element) == Some(request.window_id);
            if !accepted {
                return Ok(None);
            }
        }
        FocusRead::Element(_) => return Ok(None),
        FocusRead::NoValue => {}
        FocusRead::Error(_status) => return Ok(None),
    }
    Ok((seams.ax_window)(request.pid, request.window_id))
}

fn collect_initial_states(
    request: PreserveRequest,
    ax_window: u64,
    seams: &PreserveSeams,
) -> Result<Option<Vec<EditorState>>, Box<OkResult>> {
    let CollectedStates {
        states,
        label: _label,
        flag,
    } = (seams.collect_states)(request.pid, ax_window);
    match states {
        None => {
            if flag {
                // The 55-, 21- and 21-character literals at
                // 0x100620450/0x100620490/0x1006204b0 are undecoded.
                return Err(typed_refusal());
            }
            Ok(None)
        }
        Some(collected) => {
            if collected.is_empty() && !flag {
                return Ok(None);
            }
            if let Some(target) = request.target {
                if !target_present(&collected, target, seams.element_equal.as_ref()) {
                    // The 73-character literal at 0x100620750 is undecoded.
                    return Err(typed_refusal());
                }
            }
            Ok(Some(collected))
        }
    }
}

fn target_present(states: &[EditorState], target: u64, equal: &EqualRawFn) -> bool {
    states.iter().any(|state| equal(state.element, target))
}

fn desktop_preconditions_ok(request: PreserveRequest, seams: &PreserveSeams) -> bool {
    let Some(frontmost) = (seams.frontmost_pid)() else {
        return false;
    };
    if frontmost == request.pid {
        return false;
    }
    if (seams.cursor_point)().is_none() {
        return false;
    }
    if (seams.any_mouse_button_down)() {
        return false;
    }
    (seams.by_f)(request.pid, request.window_id)
}

fn recollect_matching_states(
    request: PreserveRequest,
    ax_window: u64,
    first: &[EditorState],
    seams: &PreserveSeams,
) -> Option<Vec<EditorState>> {
    if !(seams.by_f)(request.pid, request.window_id) {
        return None;
    }
    let second = (seams.collect_states)(request.pid, ax_window).states?;
    if second.len() != first.len() {
        return None;
    }
    let matches = second
        .iter()
        .zip(first.iter())
        .all(|(left, right)| left.matches(right, seams.element_equal.as_ref()));
    matches.then_some(second)
}

fn finish_preserved_focus(
    request: PreserveRequest,
    states: &[EditorState],
    seams: &PreserveSeams,
) -> Result<Option<u64>, Box<OkResult>> {
    if let Some(target) = request.target {
        if !target_present(states, target, seams.element_equal.as_ref()) {
            return Err(Box::new(failure_result(ERROR_PREPARED_EDITOR_MISSING)));
        }
        return Ok(Some(target));
    }
    let candidate = match (seams.focused_text_element)(request.pid) {
        Some(element) => element,
        None => match (seams.wait_for_prepared_focus)(request.pid, request.window_id, states) {
            Some(element) => element,
            // The 83-character literal at 0x1006206a0 is undecoded.
            None => return Err(typed_refusal()),
        },
    };
    let valid = (seams.role_of)(candidate).as_deref() == Some(ROLE_TEXT_AREA)
        && (seams.host_window_id)(candidate) == Some(request.window_id)
        && target_present(states, candidate, seams.element_equal.as_ref());
    if valid {
        Ok(Some(candidate))
    } else {
        Err(Box::new(failure_result(ERROR_NO_LIVE_RENDERER_FOCUS)))
    }
}

/// Return the view of one saved clipboard's text as a pending edit operation.
#[must_use]
pub(crate) fn paste_pending_operation(operation: &PendingPasteOperation) -> Operation {
    Operation::Edit {
        text: operation.text.clone(),
        clear: false,
        format: operation.format.clone(),
    }
}

/// Assess one pending editor write for a paste operation.
///
/// The 0.7.10 guard wording is not recovered, so the existing typed guard
/// refusal is reused (`p4-paste-helpers.md` §6).
pub(crate) fn pending_paste_guard(
    pending: &mut PendingEditorWrites,
    target: &PasteTarget,
    operation: &PendingPasteOperation,
) -> Option<OkResult> {
    let core_operation = paste_pending_operation(operation);
    let replacement_confirms = |_entry: &Entry| false;
    pending_editor_write_guard(
        pending,
        &PendingGuardInputs {
            pid: target.pid,
            scope: None,
            operation: &core_operation,
            replacement_confirms: &replacement_confirms,
        },
    )
}

/// Pick the explicit window record from a parsed AX window list.
#[must_use]
pub(crate) fn explicit_window_from_windows(
    pid: i32,
    window_id: u32,
    windows: &[RawAxWindow],
) -> Option<WindowInfo> {
    windows
        .iter()
        .any(|window| window.window_id == Some(window_id))
        .then_some(WindowInfo { window_id, pid })
}

/// Pick the preferred window record from a parsed AX window list.
#[must_use]
pub(crate) fn preferred_window_from_windows(
    pid: i32,
    windows: &[RawAxWindow],
) -> Option<WindowInfo> {
    crate::input::scroll::window_info_from_windows(pid, windows).map(|window| WindowInfo {
        window_id: window.window_id,
        pid: window.pid,
    })
}

fn system_save_clipboard() -> Option<ClipboardState> {
    let (text, generation) = crate::ffi::clipboard_text_and_generation()?;
    Some(ClipboardState { text, generation })
}

fn system_write_clipboard(text: &str, format: &str) -> Result<(), PlatformError> {
    write_clipboard_for_format(format, text, crate::ffi::clipboard_write_text)
}

fn system_restore_clipboard(state: &ClipboardState) -> Result<(), PlatformError> {
    restore_clipboard_state_with(
        state,
        |text| crate::ffi::clipboard_write_text(text).map(|_generation| ()),
        crate::ffi::clipboard_clear,
    )
}

fn system_clipboard_generation() -> Option<i64> {
    crate::ffi::clipboard_generation()
}

fn pending_restoration() -> &'static Mutex<PendingClipboardRestoration> {
    static PENDING: OnceLock<Mutex<PendingClipboardRestoration>> = OnceLock::new();
    PENDING.get_or_init(|| Mutex::new(PendingClipboardRestoration::new()))
}

fn system_register_pending_restore(saved: &ClipboardState, expected_generation: Option<i64>) {
    pending_restoration()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .register(saved.clone(), expected_generation);
}

/// Restore every pending saved clipboard that is still unchanged at shutdown.
///
/// Return the restored and skipped-change counts. The `cu-service` lifecycle
/// shutdown hook calls this before the runtime socket is removed.
#[must_use]
pub fn restore_pending_clipboard_on_shutdown() -> ShutdownSummary {
    let current_generation = crate::ffi::clipboard_generation();
    let mut registry = pending_restoration()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    restore_pending_clipboard_with(
        &mut registry,
        || current_generation,
        |state| {
            let _ = system_restore_clipboard(state);
        },
    )
}

fn system_pending_writes() -> &'static Mutex<PendingEditorWrites> {
    static PENDING: OnceLock<Mutex<PendingEditorWrites>> = OnceLock::new();
    PENDING.get_or_init(|| Mutex::new(PendingEditorWrites::new()))
}

fn system_pending_guard(
    target: &PasteTarget,
    operation: &PendingPasteOperation,
) -> Option<OkResult> {
    let mut pending = system_pending_writes()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    pending_paste_guard(&mut pending, target, operation)
}

fn system_post_paste(pid: i32, _window_id: u32) -> Result<(), PlatformError> {
    post_paste_with(pid, crate::ffi::deliver_spec)
}

fn system_delivery_seams() -> PasteDeliverySeams {
    PasteDeliverySeams {
        save_clipboard: Arc::new(system_save_clipboard),
        write_clipboard: Arc::new(system_write_clipboard),
        restore_clipboard: Arc::new(system_restore_clipboard),
        post_paste: Arc::new(system_post_paste),
        clipboard_generation: Arc::new(system_clipboard_generation),
        register_pending_restore: Arc::new(system_register_pending_restore),
    }
}

fn system_run_prepared_paste(target: &PasteTarget, prepared: &PreparedPaste) -> OkResult {
    deliver_prepared_paste(target, prepared, &system_delivery_seams())
}

fn role_of_element(element: &AxElement) -> Option<String> {
    string_from_raw(crate::ffi::copy_attribute_raw(element, "AXRole").1)
}

fn handles_equal(first: u64, second: u64) -> bool {
    if first == second {
        return true;
    }
    let (Some(left), Some(right)) = (
        crate::ffi::element_by_handle(first),
        crate::ffi::element_by_handle(second),
    ) else {
        return false;
    };
    crate::ffi::elements_equal(&left, &right)
}

fn system_focused_text_element(pid: i32) -> Option<ElementHandle> {
    crate::ffi::focused_text_element(pid)
        .map(|element| ElementHandle(crate::ffi::intern_element(element)))
}

fn system_focused_native_text_element(target: &PasteTarget) -> Option<ElementHandle> {
    let backend = NativeFocusBackend {
        focused_text_element: Box::new(|pid| {
            crate::ffi::focused_text_element(pid).map(crate::ffi::intern_element)
        }),
        attrs_valid: Box::new(|handle| {
            // The LiveAXProvider validity byte is not surfaced by this crate;
            // accept an element whose role attribute reads successfully.
            crate::ffi::element_by_handle(*handle)
                .and_then(|element| role_of_element(&element))
                .is_some()
        }),
        host_window_id: Box::new(|handle| {
            crate::ffi::element_by_handle(*handle)
                .and_then(|element| crate::ffi::host_window_id(&element))
        }),
        is_native_text: Box::new(|handle, _window_id| {
            // isNativeTextElement is not in the supplied dumps; accept the
            // recovered native text roles.
            crate::ffi::element_by_handle(*handle)
                .and_then(|element| role_of_element(&element))
                .is_some_and(|role| is_native_text_role(&role))
        }),
        ax_window: Box::new(|pid, window_id| {
            if !crate::ffi::running_application_exists(pid) {
                return None;
            }
            crate::ffi::find_window_element(pid, window_id, AX_TIMEOUT_SECONDS)
                .map(crate::ffi::intern_element)
        }),
        sheets_non_empty: Box::new(|handle| {
            crate::ffi::element_by_handle(*handle)
                .and_then(|element| crate::ffi::copy_attribute_elements(&element, "AXSheets").ok())
                .is_some_and(|sheets| !sheets.is_empty())
        }),
        traverse: Box::new(|handle| {
            let Some(element) = crate::ffi::element_by_handle(*handle) else {
                return (false, Vec::new());
            };
            let (done, found) = traverse_single_text_candidate(
                element,
                NATIVE_TRAVERSAL_LIMIT,
                role_of_element,
                |candidate| crate::ffi::copy_children(candidate).unwrap_or_default(),
            );
            (
                done,
                found.into_iter().map(crate::ffi::intern_element).collect(),
            )
        }),
    };
    focused_native_text_element_with(target.pid, target.window_id, &backend).map(ElementHandle)
}

fn system_host_window_id(element: ElementHandle) -> Option<u32> {
    crate::ffi::element_by_handle(element.0).and_then(|target| crate::ffi::host_window_id(&target))
}

fn system_string_value(element: ElementHandle) -> Option<String> {
    let target = crate::ffi::element_by_handle(element.0)?;
    crate::ffi::read_ax_string(&target)
}

fn system_selected_text_range(element: ElementHandle) -> Option<TextRange> {
    let target = crate::ffi::element_by_handle(element.0)?;
    let (location, length) = crate::ffi::copy_selected_text_range(&target)?;
    Some(TextRange { location, length })
}

fn system_web_area_ancestor(element: ElementHandle, max_depth: usize) -> bool {
    crate::ffi::element_by_handle(element.0)
        .and_then(|target| crate::ffi::ancestor_or_self(&target, ROLE_WEB_AREA, max_depth))
        .is_some()
}

fn system_read_focused_ui(pid: i32) -> FocusRead {
    if !crate::ffi::running_application_exists(pid) {
        return FocusRead::Error(0);
    }
    let (status, element) = crate::ffi::copy_focused_ui_element(pid, AX_TIMEOUT_SECONDS);
    classify_focused_read(status, element.map(crate::ffi::intern_element))
}

fn system_preserve_seams() -> PreserveSeams {
    PreserveSeams {
        read_focused_ui: Arc::new(system_read_focused_ui),
        role_of: Arc::new(|handle| {
            crate::ffi::element_by_handle(handle).and_then(|element| role_of_element(&element))
        }),
        host_window_id: Arc::new(|handle| {
            crate::ffi::element_by_handle(handle)
                .and_then(|element| crate::ffi::host_window_id(&element))
        }),
        ax_window: Arc::new(|pid, window_id| {
            if !crate::ffi::running_application_exists(pid) {
                return None;
            }
            crate::ffi::find_window_element(pid, window_id, AX_TIMEOUT_SECONDS)
                .map(crate::ffi::intern_element)
        }),
        collect_states: Arc::new(|_pid, _ax_window| {
            // The EditorState collection closure body is not in the supplied
            // dumps; decline without inventing a collection.
            CollectedStates {
                states: None,
                label: None,
                flag: false,
            }
        }),
        element_equal: Arc::new(handles_equal),
        frontmost_pid: Arc::new(system_frontmost_pid),
        cursor_point: Arc::new(crate::ffi::cursor_point),
        any_mouse_button_down: Arc::new(crate::ffi::any_mouse_button_down),
        by_f: Arc::new(|_pid, _window_id| {
            // The local byF_ helper body is not in the supplied dumps.
            false
        }),
        identity: Arc::new(|| ActivationIdentity {
            background_owner_id: None,
            session_id: 0,
            request_id: 0,
        }),
        begin_activation: Arc::new(|_pid, _window_id, _focus, _request, _session| {
            // SyntheticActivation.begin body is not in the supplied dumps.
            false
        }),
        end_activation: Arc::new(|_pid, _window_id, _activated| {}),
        request_renderer_scope_release: Arc::new(|_pid| {}),
        complete_renderer_preparation: Arc::new(|_pid, _window_id| {}),
        focused_text_element: Arc::new(|pid| {
            crate::ffi::focused_text_element(pid).map(crate::ffi::intern_element)
        }),
        wait_for_prepared_focus: Arc::new(|_pid, _window_id, _states| {
            // waitForPreparedRendererFocus body is not in the supplied dumps.
            None
        }),
    }
}

fn system_preserve_inactive_text_focus(target: &PasteTarget) -> Option<OkResult> {
    let request = PreserveRequest {
        pid: target.pid,
        window_id: target.window_id,
        has_bound_target: true,
        allow_pending_web_area: false,
        target: None,
    };
    match with_preserved_inactive_text_focus(request, &system_preserve_seams()) {
        Ok(_candidate) => None,
        Err(result) => Some(*result),
    }
}

fn system_explicit_action_window(pid: i32, window_id: u32) -> Option<WindowInfo> {
    if !crate::ffi::running_application_exists(pid) {
        return None;
    }
    let windows = crate::ffi::copy_application_windows(pid, AX_TIMEOUT_SECONDS).ok()?;
    explicit_window_from_windows(pid, window_id, &windows)
}

fn system_explicit_keyboard_window(_pid: i32) -> Option<WindowInfo> {
    // explicitKeyboardWindow body is not in the supplied notes.
    None
}

fn system_preferred_window_from_list(pid: i32) -> Option<WindowInfo> {
    if !crate::ffi::running_application_exists(pid) {
        return None;
    }
    let windows = crate::ffi::copy_application_windows(pid, AX_TIMEOUT_SECONDS).ok()?;
    preferred_window_from_windows(pid, &windows)
}

fn system_resolve_window(pid: i32) -> Option<WindowInfo> {
    system_preferred_window_from_list(pid)
}

fn system_app_terminated(pid: i32) -> bool {
    if pid <= 0 {
        return true;
    }
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
        .is_none_or(|application| application.isTerminated())
}

fn system_frontmost_pid() -> Option<i32> {
    NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .map(|application| application.processIdentifier())
}

fn system_seams() -> PasteSeams {
    PasteSeams {
        explicit_action_window: Arc::new(system_explicit_action_window),
        explicit_keyboard_window: Arc::new(system_explicit_keyboard_window),
        preferred_window_from_list: Arc::new(system_preferred_window_from_list),
        resolve_window: Arc::new(system_resolve_window),
        pending_editor_write_guard: Arc::new(system_pending_guard),
        focused_text_element: Arc::new(system_focused_text_element),
        focused_native_text_element: Arc::new(system_focused_native_text_element),
        preparation_is_bound: Arc::new(preparation_is_bound_frozen),
        preserve_inactive_text_focus: Arc::new(system_preserve_inactive_text_focus),
        host_window_id: Arc::new(system_host_window_id),
        string_value: Arc::new(system_string_value),
        selected_text_range: Arc::new(system_selected_text_range),
        element_equal: Arc::new(|first, second| handles_equal(first.0, second.0)),
        web_area_ancestor: Arc::new(system_web_area_ancestor),
        complete_renderer_preparation: Arc::new(complete_renderer_preparation_frozen),
        begin_activation: Arc::new(begin_activation_frozen),
        end_activation: Arc::new(end_activation_frozen),
        app_terminated: Arc::new(system_app_terminated),
        frontmost_pid: Arc::new(system_frontmost_pid),
        run_prepared_paste: Arc::new(system_run_prepared_paste),
    }
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS `perform_secondary_action` host over the existing AX reader layer
//! (RE4 RT42).
//!
//! The cached snapshot lookup, menu-bar target rule, semantic menu delivery
//! and open-menu wait rules follow `docs/re/notes/p4-secondary-action-helpers.md`
//! and the P4 decompiled helpers. The live host binds the safe decision logic
//! to the `ffi` module; tests drive it through injected callbacks without TCC.
//! Undecoded failure literals and helpers keep a typed refusal instead of
//! inventing bytes. No global post, low-level HID call or cursor warp exists
//! here.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use cu_core::error::ToolFailure;
use cu_core::input::pending_writes::{Entry, LaunchDate, Operation, PendingEditorWrites, Scope};
use cu_core::input::secondary_action::{
    CachedTarget, ElementHandle, SecondaryActionHost, TargetLookup,
};
use cu_core::input::verify::unverifiable;
use cu_core::observation::binding::BindingError;
use cu_core::platform::PlatformError;
use cu_core::result::OkResult;

use crate::ax::attrs::RawValue;
use crate::ffi::AxSheetsState;
use crate::input::set_value::{PendingGuardInputs, pending_editor_write_guard};
use crate::input::type_text::string_from_raw;

/// The per-call AX messaging timeout for window lookups (0.2 s).
const AX_TIMEOUT_SECONDS: f32 = 0.2;

/// The exact failure when the cached snapshot target vanished.
pub(crate) const ERROR_MENU_IDENTITY_CHANGED: &str =
    "menu identity changed before delivery; re-observe";

/// The exact failure when a context-menu target is no longer available.
pub(crate) const ERROR_MENU_TARGET_UNAVAILABLE: &str =
    "menu target is no longer available; re-observe";

/// The exact failure when the fresh snapshot no longer matches.
pub(crate) const ERROR_CONTEXT_MENU_CHANGED: &str =
    "context menu changed or closed; re-observe before selecting a command";

/// The exact failure when a menu command is disabled or has no enabled state.
pub(crate) const ERROR_MENU_COMMAND_DISABLED: &str =
    "menu command is disabled or its enabled state is unavailable; no command was delivered";

/// The exact failure when the re-resolved element differs from the target.
pub(crate) const ERROR_MENU_CHANGED_DURING_VALIDATION: &str =
    "menu changed during validation; re-observe";

/// The exact delivery message for the menu-bar semantic branch.
pub(crate) const MENU_ACTION_DELIVERED_MENU_BAR: &str = "menu action delivered; get_app_state will expose this menu's semantic commands even without visible geometry";

/// The exact delivery message for the single-delivery branch.
pub(crate) const MENU_ACTION_DELIVERED_ONCE: &str =
    "menu action delivered once; verify the requested effect before continuing";

/// The confirmed effect label.
pub(crate) const EFFECT_CONFIRMED: &str = "confirmed";

/// The delivery backend label for AX menu commands.
pub(crate) const USED_BACKEND_AX_MENU_COMMAND: &str = "ax_menu_command";

/// The open-menu observation raw value for an observed open menu.
pub(crate) const OPEN_MENU_OBSERVED: u8 = 0;

/// The open-menu observation raw value that is normalized to `OPEN_MENU_UNCONFIRMED`.
pub const OPEN_MENU_LATER_UNCONFIRMED: u8 = 3;

/// The normalized unconfirmed open-menu observation value.
pub const OPEN_MENU_UNCONFIRMED: u8 = 2;

/// The raw open-menu observation value for a snapshot without an open menu.
pub const OPEN_MENU_NOT_OBSERVED_RAW: u8 = 1;

/// The menu-bar role name.
pub(crate) const ROLE_MENU_BAR: &str = "AXMenuBar";

/// The menu-bar item role name.
pub(crate) const ROLE_MENU_BAR_ITEM: &str = "AXMenuBarItem";

/// The menu role name.
pub(crate) const ROLE_MENU: &str = "AXMenu";

/// The menu item role name.
pub(crate) const ROLE_MENU_ITEM: &str = "AXMenuItem";

/// The sleep between open-menu observation polls (0.08 s).
pub const OPEN_MENU_POLL_INTERVAL: Duration = Duration::from_millis(80);

/// The number of sleeps between the five open-menu observation polls.
pub const OPEN_MENU_POLL_SLEEPS: usize = 4;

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

    /// Build the host wired to the live seams and the shared pending-write table.
    #[must_use]
    pub fn system_with_pending(pending: Arc<Mutex<PendingEditorWrites>>) -> Self {
        Self {
            seams: system_seams_with_pending(pending),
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

/// Hold one cached snapshot node used by the menu-target and semantic rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SnapshotNode {
    /// The accessibility role string.
    pub(crate) role: String,
    /// The child-index path of the node.
    pub(crate) path: Vec<i64>,
    /// The `AXEnabled` state, when readable.
    pub(crate) enabled: Option<bool>,
    /// The supported raw accessibility actions.
    pub(crate) actions: Vec<String>,
    /// The host window id of the element, when known.
    pub(crate) host_window_id: Option<u32>,
}

/// Hold the decoded inputs of one semantic menu action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SemanticMenuRequest<'a> {
    /// The resolved target process id.
    pub(crate) pid: i32,
    /// The snapshot index of the target.
    pub(crate) index: i64,
    /// The resolved action selector.
    pub(crate) action: &'a str,
    /// The requested target window, when known.
    pub(crate) window_id: Option<u32>,
}

type IndexErrorFn = dyn Fn(i32, i64) -> Option<String> + Send + Sync;
type SnapshotNodesFn = dyn Fn(i32) -> Option<Vec<SnapshotNode>> + Send + Sync;
type CachedHandleFn = dyn Fn(i32, i64) -> Option<u64> + Send + Sync;
type FreshSnapshotFn = dyn Fn(i32, i64, &SnapshotNode, u64) -> bool + Send + Sync;
type ResolveMatchingFn = dyn Fn(i32, &[i64], u64) -> Result<(), String> + Send + Sync;
type IdentityErrorFn = dyn Fn(&SnapshotNode, u64) -> Option<String> + Send + Sync;
type WindowErrorFn = dyn Fn(i32, Option<u32>, Option<u32>) -> Option<String> + Send + Sync;
type PendingGuardFn = dyn Fn(i32, Option<u32>, &str) -> Option<OkResult> + Send + Sync;
type FocusedElementFn = dyn Fn(i32) -> Option<u64> + Send + Sync;
type ElementEqualFn = dyn Fn(u64, u64) -> bool + Send + Sync;
type SelectionCoversFn = dyn Fn(u64) -> bool + Send + Sync;
type MenuItemShortcutFn = dyn Fn(i32) -> Option<u64> + Send + Sync;
type PerformElementFn = dyn Fn(u64, &str) -> Result<(), PlatformError> + Send + Sync;
type ObserveRawFn = dyn Fn(i32) -> Option<u8> + Send + Sync;
type HandleUpdateFn = dyn Fn(i32, u64) + Send + Sync;
type HandleDeleteFn = dyn Fn(i32) + Send + Sync;

/// Hold the injected callbacks for one semantic menu action.
#[derive(Clone)]
pub(crate) struct SemanticMenuSeams {
    pub(crate) index_error: Arc<IndexErrorFn>,
    pub(crate) snapshot_nodes: Arc<SnapshotNodesFn>,
    pub(crate) cached_handle: Arc<CachedHandleFn>,
    pub(crate) fresh_snapshot: Arc<FreshSnapshotFn>,
    pub(crate) resolve_matching: Arc<ResolveMatchingFn>,
    pub(crate) identity_error: Arc<IdentityErrorFn>,
    pub(crate) window_error: Arc<WindowErrorFn>,
    pub(crate) pending_guard: Arc<PendingGuardFn>,
    pub(crate) focused_text_element: Arc<FocusedElementFn>,
    pub(crate) element_equal: Arc<ElementEqualFn>,
    pub(crate) selection_covers_entire_value: Arc<SelectionCoversFn>,
    pub(crate) menu_item_for_shortcut: Arc<MenuItemShortcutFn>,
    pub(crate) perform_action: Arc<PerformElementFn>,
    pub(crate) observe_open_menu_raw: Arc<ObserveRawFn>,
    pub(crate) update_handle: Arc<HandleUpdateFn>,
    pub(crate) delete_handle: Arc<HandleDeleteFn>,
}

fn node_at(nodes: &[SnapshotNode], index: i64) -> Option<&SnapshotNode> {
    let position = usize::try_from(index).ok()?;
    nodes.get(position)
}

fn is_strict_prefix(prefix: &[i64], target: &[i64]) -> bool {
    prefix.len() < target.len() && target.starts_with(prefix)
}

/// Return whether `index` names a menu-bar item or lies in a menu-bar subtree.
#[must_use]
pub(crate) fn snapshot_index_is_menu_bar_target(nodes: &[SnapshotNode], index: i64) -> bool {
    let Some(target) = node_at(nodes, index) else {
        return false;
    };
    if target.role == ROLE_MENU_BAR_ITEM {
        if let Some((_, parent_path)) = target.path.split_last() {
            let has_bar_parent = nodes
                .iter()
                .any(|node| node.role == ROLE_MENU_BAR && node.path == parent_path);
            if has_bar_parent {
                return true;
            }
        }
    }
    nodes.iter().any(|node| {
        (node.role == ROLE_MENU_BAR || node.role == ROLE_MENU_BAR_ITEM)
            && is_strict_prefix(&node.path, &target.path)
    })
}

/// Return whether `index` is a top-level menu-bar item attached to an `AXMenuBar`.
#[must_use]
pub(crate) fn snapshot_index_is_top_level_menu_bar_item(
    nodes: &[SnapshotNode],
    index: i64,
) -> bool {
    let Some(target) = node_at(nodes, index) else {
        return false;
    };
    if target.role != ROLE_MENU_BAR_ITEM {
        return false;
    }
    let Some((_, parent_path)) = target.path.split_last() else {
        return false;
    };
    nodes
        .iter()
        .any(|node| node.role == ROLE_MENU_BAR && node.path == parent_path)
}

/// Return the position of the deepest captured `AXMenu` ancestor of `index`.
#[must_use]
pub(crate) fn snapshot_context_menu_root(nodes: &[SnapshotNode], index: i64) -> Option<usize> {
    let target = node_at(nodes, index)?;
    if target.role != ROLE_MENU && target.role != ROLE_MENU_ITEM {
        return None;
    }
    if snapshot_index_is_menu_bar_target(nodes, index) {
        return None;
    }
    nodes
        .iter()
        .enumerate()
        .filter(|(_position, node)| {
            node.role == ROLE_MENU && is_strict_prefix(&node.path, &target.path)
        })
        .max_by_key(|(_position, node)| node.path.len())
        .map(|(position, _node)| position)
}

/// Return the cached snapshot node at `index`, if it exists.
#[must_use]
pub(crate) fn cached_node(nodes: &[SnapshotNode], index: i64) -> Option<&SnapshotNode> {
    node_at(nodes, index)
}

/// Return the cached element handle at `index`, if the map holds it.
#[must_use]
pub(crate) fn cached_element(elements: &[(i64, u64)], index: i64) -> Option<u64> {
    if elements.is_empty() {
        return None;
    }
    elements
        .iter()
        .find(|(key, _value)| *key == index)
        .map(|(_key, value)| *value)
}

/// Resolve one cached target through injected snapshot and handle lookups.
#[must_use]
pub(crate) fn lookup_target_with(
    pid: i32,
    index: i64,
    snapshot_nodes: impl FnOnce(i32) -> Option<Vec<SnapshotNode>>,
    element_handle: impl FnOnce(i32, i64) -> Option<u64>,
) -> TargetLookup {
    let Some(nodes) = snapshot_nodes(pid) else {
        return TargetLookup::MissingSnapshot;
    };
    let Some(node) = cached_node(&nodes, index) else {
        return TargetLookup::IndexError(
            BindingError::IndexOutOfRange {
                index,
                node_count: nodes.len(),
            }
            .to_string(),
        );
    };
    let Some(handle) = element_handle(pid, index) else {
        return TargetLookup::MissingHandle;
    };
    TargetLookup::Target(CachedTarget {
        element: ElementHandle(handle),
        actions: node.actions.clone(),
        menu_bar_target: snapshot_index_is_menu_bar_target(&nodes, index),
        context_menu_root: snapshot_context_menu_root(&nodes, index).is_some(),
    })
}

/// Map one raw open-menu observation to the trait result.
#[must_use]
pub(crate) fn classify_open_menu_observation(raw: Option<u8>) -> Option<bool> {
    match raw {
        None => None,
        Some(OPEN_MENU_OBSERVED) => Some(true),
        Some(_) => Some(false),
    }
}

/// Return true when the cached snapshot exposes an open menu for the pid.
///
/// The `observeOpenMenu` classification body is unrecovered (RD-31/D-34); the
/// frozen target predicate reports an open menu when a snapshot node has the
/// `AXMenu` role.
#[must_use]
pub(crate) fn snapshot_exposes_open_menu(nodes: &[SnapshotNode]) -> bool {
    nodes.iter().any(|node| node.role == ROLE_MENU)
}

/// Map a cached snapshot to the raw open-menu observation value.
#[must_use]
pub(crate) fn open_menu_raw_observation(nodes: Option<&[SnapshotNode]>) -> u8 {
    if nodes.is_some_and(snapshot_exposes_open_menu) {
        OPEN_MENU_OBSERVED
    } else {
        OPEN_MENU_NOT_OBSERVED_RAW
    }
}

/// Return true when the target or its host window carries an attached sheet.
///
/// The `NativeSheetContext.inspect` internals are unrecovered (RD-31/D-34);
/// the frozen target predicate checks the target element and its host window
/// for a non-empty `AXSheets` attribute. A missing target, an unavailable host
/// window or an AX error blocks the action (fail closed).
pub(crate) fn native_sheet_blocked_with<H>(
    target: Option<H>,
    host_window_id: impl Fn(&H) -> Option<u32>,
    window_for: impl Fn(u32) -> Option<H>,
    sheets_of: impl Fn(&H) -> AxSheetsState,
) -> bool {
    let Some(target) = target else {
        return true;
    };
    if sheets_state_blocks(sheets_of(&target)) {
        return true;
    }
    let Some(window_id) = host_window_id(&target) else {
        return true;
    };
    let Some(window) = window_for(window_id) else {
        return true;
    };
    sheets_state_blocks(sheets_of(&window))
}

fn sheets_state_blocks(state: AxSheetsState) -> bool {
    !matches!(state, AxSheetsState::Empty)
}

/// Assess the semantic-menu pending-editor-write guard for one target.
///
/// The source operation payload is unrecovered (RD-31/D-34), so the target
/// freezes [`Operation::Other`] and propagates any blocking result verbatim.
pub(crate) fn semantic_pending_guard_with(
    pending: &mut PendingEditorWrites,
    pid: i32,
    window_id: Option<u32>,
    launch_date_bits: u64,
) -> Option<OkResult> {
    let scope = Scope {
        pid,
        launch_date: LaunchDate::from_bits(launch_date_bits),
        window: window_id.map(|id| id.to_string()),
    };
    let operation = Operation::Other;
    let replacement_confirms = |_entry: &Entry| false;
    pending_editor_write_guard(
        pending,
        &PendingGuardInputs {
            pid,
            scope: Some(&scope),
            operation: &operation,
            replacement_confirms: &replacement_confirms,
        },
    )
}

/// Wait for an open menu using the five-poll, four-sleep schedule.
///
/// The initial raw `3` normalizes to `2`; later raw `3` values never overwrite
/// the classification, and any raw observation of `0` returns true at once.
#[must_use]
pub fn wait_for_open_menu_to_appear(
    pid: i32,
    observe: impl Fn(i32) -> Option<u8>,
    mut sleep: impl FnMut(Duration),
) -> bool {
    let mut classification = match observe(pid) {
        Some(OPEN_MENU_OBSERVED) => return true,
        Some(OPEN_MENU_LATER_UNCONFIRMED) | None => OPEN_MENU_UNCONFIRMED,
        Some(value) => value,
    };
    for _ in 0..OPEN_MENU_POLL_SLEEPS {
        sleep(OPEN_MENU_POLL_INTERVAL);
        match observe(pid) {
            Some(OPEN_MENU_OBSERVED) => return true,
            Some(OPEN_MENU_LATER_UNCONFIRMED) | None => {}
            Some(value) => classification = value,
        }
    }
    classification == OPEN_MENU_OBSERVED
}

/// Run one semantic menu action through its injected seams.
#[must_use]
pub(crate) fn perform_semantic_menu_action_with(
    request: &SemanticMenuRequest<'_>,
    seams: &SemanticMenuSeams,
) -> OkResult {
    let result = run_semantic_menu_action(request, seams);
    if !result.ok {
        (seams.delete_handle)(request.pid);
    }
    result
}

fn run_semantic_menu_action(
    request: &SemanticMenuRequest<'_>,
    seams: &SemanticMenuSeams,
) -> OkResult {
    if let Some(result) = (seams.pending_guard)(request.pid, request.window_id, request.action) {
        return result;
    }
    if let Some(message) = (seams.index_error)(request.pid, request.index) {
        return failure_result(&message);
    }
    let Some(nodes) = (seams.snapshot_nodes)(request.pid) else {
        return failure_result(ERROR_MENU_IDENTITY_CHANGED);
    };
    let Some(node) = cached_node(&nodes, request.index).cloned() else {
        return failure_result(ERROR_MENU_IDENTITY_CHANGED);
    };
    let Some(handle) = (seams.cached_handle)(request.pid, request.index) else {
        return failure_result(ERROR_MENU_IDENTITY_CHANGED);
    };
    let menu_bar_target = snapshot_index_is_menu_bar_target(&nodes, request.index);
    if !menu_bar_target && snapshot_context_menu_root(&nodes, request.index).is_some() {
        return failure_result(ERROR_MENU_TARGET_UNAVAILABLE);
    }
    if !(seams.fresh_snapshot)(request.pid, request.index, &node, handle) {
        return failure_result(ERROR_CONTEXT_MENU_CHANGED);
    }
    match validate_menu_target(request, &nodes, &node, handle, seams) {
        Ok(focused) => deliver_semantic_action(request, handle, menu_bar_target, focused, seams),
        Err(result) => *result,
    }
}

fn validate_menu_target(
    request: &SemanticMenuRequest<'_>,
    nodes: &[SnapshotNode],
    node: &SnapshotNode,
    handle: u64,
    seams: &SemanticMenuSeams,
) -> Result<Option<u64>, Box<OkResult>> {
    if let Err(reason) = (seams.resolve_matching)(request.pid, &node.path, handle) {
        return Err(Box::new(failure_result(&format!(
            "menu {reason}; re-observe"
        ))));
    }
    if (seams.identity_error)(node, handle).is_some() {
        // The 22- and 34-character literals at 0x1006217b0/0x1006217d0 are
        // undecoded; keep the typed refusal instead of inventing bytes.
        return Err(Box::new(unavailable_result()));
    }
    if !snapshot_index_is_top_level_menu_bar_item(nodes, request.index)
        && node.enabled != Some(true)
    {
        return Err(Box::new(failure_result(ERROR_MENU_COMMAND_DISABLED)));
    }
    if let Some(error) = (seams.window_error)(request.pid, request.window_id, node.host_window_id) {
        return Err(Box::new(failure_result(&error)));
    }
    if (seams.resolve_matching)(request.pid, &node.path, handle).is_err() {
        return Err(Box::new(failure_result(
            ERROR_MENU_CHANGED_DURING_VALIDATION,
        )));
    }
    Ok((seams.focused_text_element)(request.pid))
}

fn deliver_semantic_action(
    request: &SemanticMenuRequest<'_>,
    handle: u64,
    menu_bar_target: bool,
    pre_focus: Option<u64>,
    seams: &SemanticMenuSeams,
) -> OkResult {
    if let Err(error) = (seams.perform_action)(handle, request.action) {
        return failure_result(&error.to_string());
    }
    (seams.update_handle)(request.pid, handle);
    if menu_bar_target {
        return if (seams.observe_open_menu_raw)(request.pid) == Some(OPEN_MENU_OBSERVED) {
            confirmed_menu_result()
        } else {
            unverifiable_menu_result(MENU_ACTION_DELIVERED_MENU_BAR)
        };
    }
    if shortcut_confirmation(request.pid, handle, pre_focus, seams) {
        confirmed_menu_result()
    } else {
        unverifiable_menu_result(MENU_ACTION_DELIVERED_ONCE)
    }
}

fn shortcut_confirmation(
    pid: i32,
    target: u64,
    pre_focus: Option<u64>,
    seams: &SemanticMenuSeams,
) -> bool {
    let Some(focused) = pre_focus else {
        return false;
    };
    let Some(current) = (seams.focused_text_element)(pid) else {
        return false;
    };
    if !(seams.element_equal)(focused, current) {
        return false;
    }
    if !(seams.selection_covers_entire_value)(current) {
        return false;
    }
    let Some(item) = (seams.menu_item_for_shortcut)(pid) else {
        return false;
    };
    (seams.element_equal)(target, item)
}

/// Return the confirmed semantic menu result.
#[must_use]
pub(crate) fn confirmed_menu_result() -> OkResult {
    let mut result = empty_result(true);
    result.verified = Some(true);
    result.effect = Some(EFFECT_CONFIRMED.to_owned());
    result.used_backend = Some(USED_BACKEND_AX_MENU_COMMAND.to_owned());
    result
}

/// Return the unverifiable semantic menu result carrying `message`.
#[must_use]
pub(crate) fn unverifiable_menu_result(message: &str) -> OkResult {
    let mut result = unverifiable();
    result.message = Some(message.to_owned());
    result.used_backend = Some(USED_BACKEND_AX_MENU_COMMAND.to_owned());
    result
}

fn failure_result(error: &str) -> OkResult {
    let mut result = empty_result(false);
    result.error = Some(error.to_owned());
    result
}

fn unavailable_result() -> OkResult {
    ToolFailure::preflight(PlatformError::Unavailable.to_string()).into_result()
}

fn empty_result(ok: bool) -> OkResult {
    OkResult {
        error_code: None,
        recovery: None,
        ax_error: None,
        ok,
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
    }
}

fn system_snapshot_nodes(pid: i32) -> Option<Vec<SnapshotNode>> {
    let entries = crate::ffi::cached_snapshot_entries(pid)?;
    Some(
        entries
            .into_iter()
            .map(|entry| {
                let element = crate::ffi::element_by_handle(entry.handle);
                let role = element
                    .as_ref()
                    .and_then(|candidate| {
                        string_from_raw(crate::ffi::copy_attribute_raw(candidate, "AXRole").1)
                    })
                    .unwrap_or_default();
                let enabled = element.as_ref().and_then(|candidate| {
                    match crate::ffi::copy_attribute_raw(candidate, "AXEnabled").1 {
                        Some(RawValue::Bool(value)) => Some(value),
                        Some(_) | None => None,
                    }
                });
                let actions = element
                    .as_ref()
                    .and_then(crate::ffi::copy_action_names_raw)
                    .unwrap_or_default();
                let host_window_id = element.as_ref().and_then(crate::ffi::host_window_id);
                SnapshotNode {
                    role,
                    path: entry.path.unwrap_or_default(),
                    enabled,
                    actions,
                    host_window_id,
                }
            })
            .collect(),
    )
}

fn system_index_error(pid: i32, index: i64) -> Option<String> {
    crate::input::select_text::snapshot_index_error_with(index, || {
        crate::ffi::cached_snapshot_meta(pid).map(|(count, age)| (count, Some(age)))
    })
}

fn system_cached_handle(pid: i32, index: i64) -> Option<u64> {
    let entries = crate::ffi::cached_snapshot_entries(pid)?;
    let elements: Vec<(i64, u64)> = entries
        .into_iter()
        .map(|entry| (entry.index, entry.handle))
        .collect();
    cached_element(&elements, index)
}

fn system_lookup_target(pid: i32, index: i64) -> TargetLookup {
    lookup_target_with(pid, index, system_snapshot_nodes, system_cached_handle)
}

fn system_fresh_snapshot(pid: i32, _index: i64, node: &SnapshotNode, handle: u64) -> bool {
    let Some(original) = crate::ffi::element_by_handle(handle) else {
        return false;
    };
    let Ok(resolved) = crate::ffi::resolve_element(pid, &node.path) else {
        return false;
    };
    if !crate::ffi::elements_equal(&original, &resolved) {
        return false;
    }
    if !node.role.is_empty() {
        let role = string_from_raw(crate::ffi::copy_attribute_raw(&resolved, "AXRole").1);
        if role.as_deref() != Some(node.role.as_str()) {
            return false;
        }
    }
    let actions = crate::ffi::copy_action_names_raw(&resolved).unwrap_or_default();
    actions == node.actions
}

fn system_resolve_matching(pid: i32, path: &[i64], handle: u64) -> Result<(), String> {
    let original = crate::ffi::element_by_handle(handle)
        .ok_or_else(|| crate::ffi::FfiError::InvalidHandle.to_string())?;
    let resolved = crate::ffi::resolve_element(pid, path).map_err(|error| error.to_string())?;
    if crate::ffi::elements_equal(&original, &resolved) {
        Ok(())
    } else {
        Err(crate::ffi::FfiError::InvalidHandle.to_string())
    }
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

fn system_perform_action(
    _pid: i32,
    element: ElementHandle,
    action: &str,
) -> Result<(), PlatformError> {
    let target = crate::ffi::element_by_handle(element.0).ok_or(PlatformError::Unavailable)?;
    crate::ffi::perform_action(&target, action).map_err(PlatformError::from)
}

fn system_focused_text_element(pid: i32) -> Option<u64> {
    crate::ffi::focused_text_element(pid).map(crate::ffi::intern_element)
}

fn system_host_window_id(_pid: i32, element: ElementHandle) -> Option<u32> {
    crate::ffi::element_by_handle(element.0).and_then(|target| crate::ffi::host_window_id(&target))
}

fn system_semantic_seams(pending: Arc<Mutex<PendingEditorWrites>>) -> SemanticMenuSeams {
    let pending_guard = Arc::clone(&pending);
    SemanticMenuSeams {
        index_error: Arc::new(system_index_error),
        snapshot_nodes: Arc::new(system_snapshot_nodes),
        cached_handle: Arc::new(crate::ffi::cached_element_handle),
        fresh_snapshot: Arc::new(system_fresh_snapshot),
        resolve_matching: Arc::new(system_resolve_matching),
        identity_error: Arc::new(|_node, _handle| {
            // AXSnapshotLifecycle.identityError and its 22/34-character
            // failure literals are not in the supplied dumps.
            None
        }),
        window_error: Arc::new(|_pid, _requested, _observed| {
            // menuCommandWindowError is not in the supplied dumps; no error
            // literal is invented here.
            None
        }),
        pending_guard: Arc::new(move |pid, window_id, _action| {
            system_semantic_pending_guard(&pending_guard, pid, window_id)
        }),
        focused_text_element: Arc::new(system_focused_text_element),
        element_equal: Arc::new(handles_equal),
        selection_covers_entire_value: Arc::new(|_element| {
            // AXAction.selectionCoversEntireValue is not in the supplied dumps.
            false
        }),
        menu_item_for_shortcut: Arc::new(|_pid| {
            // AXAction.menuItemForShortcut is not in the supplied dumps.
            None
        }),
        perform_action: Arc::new(|element, action| {
            system_perform_action(0, ElementHandle(element), action)
        }),
        observe_open_menu_raw: Arc::new(system_observe_open_menu_raw),
        update_handle: Arc::new(|_pid, _handle| {
            // The pid-keyed live handle map is internal to the snapshot
            // registry in this crate; there is no separate map to update.
        }),
        delete_handle: Arc::new(|_pid| {
            // The pid-keyed live handle map is internal to the snapshot
            // registry in this crate; there is no separate entry to delete.
        }),
    }
}

fn system_perform_semantic_menu_action(
    pending: &Arc<Mutex<PendingEditorWrites>>,
    request: &SemanticMenuRequest<'_>,
) -> OkResult {
    perform_semantic_menu_action_with(request, &system_semantic_seams(Arc::clone(pending)))
}

fn system_semantic_pending_guard(
    pending: &Mutex<PendingEditorWrites>,
    pid: i32,
    window_id: Option<u32>,
) -> Option<OkResult> {
    let launch_date = crate::ffi::running_application_launch_date_bits(pid).unwrap_or(0);
    let mut pending = pending.lock().unwrap_or_else(PoisonError::into_inner);
    semantic_pending_guard_with(&mut pending, pid, window_id, launch_date)
}

fn system_native_sheet_blocked(pid: i32, _index: i64, element: ElementHandle) -> Option<bool> {
    let target = crate::ffi::element_by_handle(element.0);
    let blocked = native_sheet_blocked_with(
        target,
        crate::ffi::host_window_id,
        |window_id| crate::ffi::find_window_element(pid, window_id, AX_TIMEOUT_SECONDS),
        crate::ffi::sheets_state,
    );
    Some(blocked)
}

fn system_observe_open_menu_raw(pid: i32) -> Option<u8> {
    let nodes = system_snapshot_nodes(pid);
    Some(open_menu_raw_observation(nodes.as_deref()))
}

fn system_observe_open_menu(pid: i32) -> Option<bool> {
    classify_open_menu_observation(system_observe_open_menu_raw(pid))
}

fn system_seams() -> SecondaryActionSeams {
    system_seams_with_pending(Arc::new(Mutex::new(PendingEditorWrites::new())))
}

fn system_seams_with_pending(pending: Arc<Mutex<PendingEditorWrites>>) -> SecondaryActionSeams {
    let semantic_pending = pending;
    SecondaryActionSeams {
        lookup_target: Arc::new(system_lookup_target),
        record_action: Arc::new(crate::input::select_text::record_action_for_index),
        release_context_menu: Arc::new(|_pid| {}),
        native_sheet_blocked: Arc::new(system_native_sheet_blocked),
        host_window_id: Arc::new(system_host_window_id),
        burst_invalidate: Arc::new(|_pid| {}),
        perform_action: Arc::new(system_perform_action),
        perform_semantic_menu_action: Arc::new(move |pid, index, action, window_id| {
            let request = SemanticMenuRequest {
                pid,
                index,
                action,
                window_id,
            };
            system_perform_semantic_menu_action(&semantic_pending, &request)
        }),
        observe_open_menu: Arc::new(system_observe_open_menu),
        sleep: Arc::new(std::thread::sleep),
    }
}

#[cfg(test)]
mod tests;

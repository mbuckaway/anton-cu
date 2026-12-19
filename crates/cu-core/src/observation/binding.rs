// SPDX-License-Identifier: LicenseRef-Proprietary

//! Binding refusal before input delivery.
//!
//! This module is the one `cu-core` API that input handlers call before a
//! delivery: it validates the snapshot id, element index, screenshot id,
//! window id, app selector and the 60-second lease age, then delivers the
//! event through the platform [`Input`] trait. A refused binding returns a
//! typed error and makes no delivery call.

use std::fmt;

use crate::observation::page::PageLease;
use crate::observation::snapshot::store::ObservedSnapshotStore;
use crate::observation::snapshot::{AxNode, AxSnapshot};
use crate::platform::{AppId, Input, InputEvent, PlatformError};

/// The byte-exact 120-byte stale or foreign binding error.
pub const STALE_BINDING_ERROR: &str = "snapshot_id is stale or belongs to another observation context — call get_app_state with AX text before using an index";

/// The byte length of [`STALE_BINDING_ERROR`].
pub const STALE_BINDING_ERROR_LEN: usize = 120;

/// Describe one indexed action request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedAction {
    /// The target process id.
    pub pid: i32,
    /// The optional app selector trim-compared against the observation.
    pub app: Option<String>,
    /// The saved snapshot id bound to the index, when supplied.
    pub snapshot_id: Option<String>,
    /// The element index inside the observed snapshot.
    pub index: i64,
    /// The optional screenshot id bound to the action.
    pub screenshot_id: Option<String>,
    /// The optional window id the action targets.
    pub window_id: Option<u32>,
    /// The input event to deliver after the binding check passes.
    pub event: InputEvent,
}

impl IndexedAction {
    /// Borrow the binding fields of this action.
    #[must_use]
    pub fn binding_fields(&self) -> BindingFields<'_> {
        BindingFields {
            pid: self.pid,
            app: self.app.as_deref(),
            snapshot_id: self.snapshot_id.as_deref(),
            index: Some(self.index),
            screenshot_id: self.screenshot_id.as_deref(),
            window_id: self.window_id,
        }
    }
}

/// Hold the binding fields supplied by one input call.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BindingFields<'a> {
    /// The target process id.
    pub pid: i32,
    /// The optional app selector trim-compared against the observation.
    pub app: Option<&'a str>,
    /// The saved snapshot id bound to the index, when supplied.
    pub snapshot_id: Option<&'a str>,
    /// The element index inside the observed snapshot, when supplied.
    pub index: Option<i64>,
    /// The optional screenshot id bound to the action.
    pub screenshot_id: Option<&'a str>,
    /// The optional window id the action targets.
    pub window_id: Option<u32>,
}

impl BindingFields<'_> {
    /// Return true when the call supplies a snapshot or element binding field.
    ///
    /// A lone `window_id` is validated against the live window list instead of
    /// the snapshot store.
    #[must_use]
    pub const fn is_bound(&self) -> bool {
        self.snapshot_id.is_some() || self.index.is_some() || self.screenshot_id.is_some()
    }
}

/// Hold the store, lease and clock inputs for one binding check.
#[derive(Debug, Clone, Copy)]
pub struct BindingContext<'a> {
    /// The observed-snapshot store.
    pub store: &'a ObservedSnapshotStore,
    /// The active page lease, when the action runs against a page.
    pub lease: Option<&'a PageLease>,
    /// The monotonic uptime in seconds for the 60-second age gate.
    pub now: f64,
}

/// Hold the resolved pinned element for a valid binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundTarget {
    /// The target process id.
    pub pid: i32,
    /// The snapshot id held by the store entry.
    pub snapshot_id: Option<String>,
    /// The requested element index.
    pub index: i64,
    /// The resolved pinned node.
    pub node: AxNode,
}

/// Report a binding refusal or a delivery failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindingError {
    /// The snapshot id, pid, app, window or lease binding is stale or foreign.
    Stale,
    /// A supplied screenshot id is empty.
    EmptyScreenshotId,
    /// The requested index is absent from the resolved snapshot.
    IndexOutOfRange {
        /// The requested index.
        index: i64,
        /// The number of saved nodes.
        node_count: usize,
    },
    /// The platform delivery call failed.
    Delivery(PlatformError),
}

impl BindingError {
    /// Return the one stale-or-foreign refusal constructor.
    #[must_use]
    pub const fn stale() -> Self {
        Self::Stale
    }
}

impl fmt::Display for BindingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stale => formatter.write_str(STALE_BINDING_ERROR),
            Self::EmptyScreenshotId => {
                formatter.write_str("screenshot_id must be a non-empty string")
            }
            Self::IndexOutOfRange { index, node_count } => write!(
                formatter,
                "index {index} is out of range for {node_count} saved nodes"
            ),
            Self::Delivery(error) => write!(formatter, "input delivery failed: {error}"),
        }
    }
}

impl std::error::Error for BindingError {}

/// Validate the binding and deliver `action.event` once to the resolved app.
///
/// # Errors
///
/// Return [`BindingError`] before any delivery call when the screenshot id,
/// lease, entry, snapshot id, app selector, window binding or index check
/// fails. Return [`BindingError::Delivery`] when the platform call fails.
pub fn deliver_indexed_action(
    context: &BindingContext<'_>,
    action: &IndexedAction,
    input: &impl Input,
) -> Result<BoundTarget, BindingError> {
    let fields = action.binding_fields();
    let (resolved, snapshot_id) = validate_preamble(context, &fields)?;
    let node = resolve_node(resolved, action.index)?;
    let target = BoundTarget {
        pid: action.pid,
        snapshot_id,
        index: action.index,
        node,
    };
    let app_id = AppId::new(resolved.app.clone());
    input
        .post_event(&app_id, &action.event)
        .map_err(BindingError::Delivery)?;
    Ok(target)
}

/// Validate one input call's binding fields without delivering an event.
///
/// Return `None` when the call supplies no index, or the resolved pinned
/// target when it does.
///
/// # Errors
///
/// Return [`BindingError`] when the screenshot id, lease, entry, snapshot id,
/// app selector, window binding or index check fails.
pub fn validate_binding(
    context: &BindingContext<'_>,
    fields: &BindingFields<'_>,
) -> Result<Option<BoundTarget>, BindingError> {
    let (resolved, snapshot_id) = validate_preamble(context, fields)?;
    let Some(index) = fields.index else {
        return Ok(None);
    };
    let node = resolve_node(resolved, index)?;
    Ok(Some(BoundTarget {
        pid: fields.pid,
        snapshot_id,
        index,
        node,
    }))
}

fn validate_preamble<'a>(
    context: &BindingContext<'a>,
    fields: &BindingFields<'_>,
) -> Result<(&'a AxSnapshot, Option<String>), BindingError> {
    if let Some(screenshot_id) = fields.screenshot_id {
        if screenshot_id.trim().is_empty() {
            return Err(BindingError::EmptyScreenshotId);
        }
    }
    if let Some(lease) = context.lease {
        if lease.is_empty() || !lease.is_active(context.now) || lease.pid != fields.pid {
            return Err(BindingError::stale());
        }
    }
    let store: &'a ObservedSnapshotStore = context.store;
    let entry = store
        .entry_ref(fields.pid)
        .ok_or_else(BindingError::stale)?;
    if let Some(snapshot_id) = fields.snapshot_id {
        if !snapshot_id.is_empty() && entry.id.as_deref() != Some(snapshot_id) {
            return Err(BindingError::stale());
        }
    }
    let snapshot_id = entry.id.clone();
    let resolved = store
        .snapshot_ref(fields.pid)
        .ok_or_else(BindingError::stale)?;
    check_app_selector(resolved, context.lease, fields.app)?;
    if let Some(window_id) = fields.window_id {
        if resolved.primary_window_id != Some(window_id) {
            return Err(BindingError::stale());
        }
    }
    Ok((resolved, snapshot_id))
}

fn resolve_node(snapshot: &AxSnapshot, index: i64) -> Result<AxNode, BindingError> {
    snapshot
        .nodes
        .iter()
        .find(|node| node.index == index)
        .cloned()
        .ok_or(BindingError::IndexOutOfRange {
            index,
            node_count: snapshot.nodes.len(),
        })
}

fn check_app_selector(
    snapshot: &AxSnapshot,
    lease: Option<&PageLease>,
    app: Option<&str>,
) -> Result<(), BindingError> {
    let Some(app) = app else {
        return Ok(());
    };
    if app.is_empty() {
        return Ok(());
    }
    let trimmed = app.trim();
    let snapshot_matches = trimmed == snapshot.app;
    let lease_bundle_matches = lease.is_some_and(|value| value.bundle.as_str() == trimmed);
    let lease_selector_matches =
        lease.and_then(|value| value.app_selector.as_deref()) == Some(trimmed);
    if snapshot_matches || lease_bundle_matches || lease_selector_matches {
        return Ok(());
    }
    Err(BindingError::stale())
}

#[cfg(test)]
mod tests;

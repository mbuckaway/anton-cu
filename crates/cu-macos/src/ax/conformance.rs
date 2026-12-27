// SPDX-License-Identifier: LicenseRef-Proprietary

//! Pure bounds checks for one captured accessibility snapshot.
//!
//! The bounds mirror the observation contract: tree depth <= 63
//! (`cu_core::observation::bounds::MAX_DEPTH`), pagination `offset` 0..=4000
//! and `limit` 1..=1000 with `offset > 0` requiring `snapshot_id`
//! (`cu_core::tools::get_app_state`), serialized `nodes` count <= 4000
//! (`MAX_NODES`), serialized payload <= 8 MiB (`cu_core::uds::frame::MAX_BODY`),
//! and the `nodes` shape pinned by
//! `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json`: `AxSnapshot` is
//! 0x78 bytes with `nodes` at +0x50, and `NodeAttrs` is 0xa0 bytes.

use cu_core::observation::bounds::{MAX_DEPTH, MAX_NODES};
use cu_core::observation::snapshot::{
    AX_SNAPSHOT_SIZE, AxSnapshot, NODE_ATTRS_SIZE, NODES_OFFSET, WindowInfo,
};
use cu_core::tools::get_app_state::{LIMIT_MAX, LIMIT_MIN, OFFSET_MAX, OFFSET_MIN};
use cu_core::uds::frame::MAX_BODY;
use serde_json::{Value, json};

/// The tree-depth bound name.
pub const BOUND_TREE_DEPTH: &str = "tree_depth";
/// The pagination offset bound name.
pub const BOUND_PAGINATION_OFFSET: &str = "pagination_offset";
/// The pagination limit bound name.
pub const BOUND_PAGINATION_LIMIT: &str = "pagination_limit";
/// The pagination snapshot-id bound name.
pub const BOUND_PAGINATION_SNAPSHOT_ID: &str = "pagination_snapshot_id";
/// The serialized nodes bound name.
pub const BOUND_SERIALIZED_NODES: &str = "serialized_nodes";
/// The serialized payload bound name.
pub const BOUND_PAYLOAD_BYTES: &str = "payload_bytes";
/// The nodes shape bound name.
pub const BOUND_NODES_SHAPE: &str = "nodes_shape";

/// Hold the pass/fail record of one conformance bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoundCheck {
    /// The bound name reported in the runner JSON.
    pub bound: &'static str,
    /// Whether the observed value satisfies the bound.
    pub passed: bool,
    /// The observed value: a depth, count, byte length, or argument value.
    pub observed: i64,
    /// The static contract rule the bound enforces.
    pub rule: &'static str,
}

/// Hold the pagination arguments checked against the contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaginationArgs<'a> {
    /// The raw-node offset.
    pub offset: i64,
    /// The page limit.
    pub limit: i64,
    /// The saved snapshot id, when paginating.
    pub snapshot_id: Option<&'a str>,
}

/// Hold the full bounds outcome for one captured snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConformanceReport {
    /// The captured node count.
    pub node_count: usize,
    /// The maximum node depth in the capture.
    pub max_depth: usize,
    /// The compact serialized payload length in bytes.
    pub payload_bytes: usize,
    /// The per-bound records in a fixed order.
    pub checks: Vec<BoundCheck>,
}

impl ConformanceReport {
    /// Return true when every bound passed.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.checks.iter().all(|check| check.passed)
    }

    /// Return the names of every failed bound in order.
    #[must_use]
    pub fn failed_bounds(&self) -> Vec<&'static str> {
        self.checks
            .iter()
            .filter(|check| !check.passed)
            .map(|check| check.bound)
            .collect()
    }
}

/// Return the deepest node depth in `snapshot`, or zero for an empty snapshot.
#[must_use]
pub fn max_depth(snapshot: &AxSnapshot) -> usize {
    snapshot
        .nodes
        .iter()
        .map(|node| node.depth)
        .max()
        .unwrap_or(0)
}

/// Check the tree depth against `MAX_DEPTH` (63).
#[must_use]
pub fn check_tree_depth(snapshot: &AxSnapshot) -> BoundCheck {
    let depth = max_depth(snapshot);
    BoundCheck {
        bound: BOUND_TREE_DEPTH,
        passed: depth <= MAX_DEPTH,
        observed: i64::try_from(depth).unwrap_or(i64::MAX),
        rule: "depth <= 63",
    }
}

/// Check the pagination `offset` against `0..=4000`.
#[must_use]
pub fn check_pagination_offset(offset: i64) -> BoundCheck {
    BoundCheck {
        bound: BOUND_PAGINATION_OFFSET,
        passed: (OFFSET_MIN..=OFFSET_MAX).contains(&offset),
        observed: offset,
        rule: "offset 0..=4000",
    }
}

/// Check the pagination `limit` against `1..=1000`.
#[must_use]
pub fn check_pagination_limit(limit: i64) -> BoundCheck {
    BoundCheck {
        bound: BOUND_PAGINATION_LIMIT,
        passed: (LIMIT_MIN..=LIMIT_MAX).contains(&limit),
        observed: limit,
        rule: "limit 1..=1000",
    }
}

/// Check that a nonzero `offset` carries a non-empty `snapshot_id`.
#[must_use]
pub fn check_pagination_snapshot_id(offset: i64, snapshot_id: Option<&str>) -> BoundCheck {
    let passed = offset <= OFFSET_MIN || snapshot_id.is_some_and(|id| !id.is_empty());
    BoundCheck {
        bound: BOUND_PAGINATION_SNAPSHOT_ID,
        passed,
        observed: offset,
        rule: "offset > 0 requires snapshot_id",
    }
}

/// Serialize one captured snapshot into the conformance payload.
///
/// The payload mirrors the `AxSnapshot` fields and places `nodes` as a JSON
/// array of `{index, depth, description}` objects, matching the fixture-pinned
/// layout (`fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json`).
#[must_use]
pub fn serialize_snapshot(snapshot: &AxSnapshot) -> Value {
    let nodes = snapshot
        .nodes
        .iter()
        .map(|node| {
            json!({
                "index": node.index,
                "depth": node.depth,
                "description": node.description,
            })
        })
        .collect::<Vec<_>>();
    let windows = snapshot
        .windows
        .iter()
        .map(serialize_window)
        .collect::<Vec<_>>();
    json!({
        "pid": snapshot.pid,
        "app": snapshot.app,
        "root_idx": snapshot.root_idx,
        "node_count": snapshot.node_count,
        "truncated": snapshot.truncated,
        "truncation_reasons": snapshot.truncation_reasons.labels(),
        "nodes": nodes,
        "windows": windows,
        "primary_window_id": snapshot.primary_window_id,
        "ax_host_window_id": snapshot.ax_host_window_id,
        "is_electron": snapshot.is_electron,
        "has_cef": snapshot.has_cef,
        "element_count": snapshot.element_count,
    })
}

fn serialize_window(window: &WindowInfo) -> Value {
    let frame = window.frame.map(|frame| {
        json!({
            "x": frame.x,
            "y": frame.y,
            "width": frame.width,
            "height": frame.height,
        })
    });
    json!({
        "window_id": window.window_id,
        "title": window.title,
        "role": window.role.as_str(),
        "frame": frame,
    })
}

/// Check the serialized `nodes` array length against `MAX_NODES` (4000).
#[must_use]
pub fn check_serialized_nodes(payload: &Value) -> BoundCheck {
    let count = payload.get("nodes").and_then(Value::as_array);
    let len = count.map(Vec::len);
    BoundCheck {
        bound: BOUND_SERIALIZED_NODES,
        passed: len.is_some_and(|len| len <= MAX_NODES),
        observed: len.map_or(0, |len| i64::try_from(len).unwrap_or(i64::MAX)),
        rule: "nodes count <= 4000",
    }
}

/// Check the compact serialized payload length against `MAX_BODY` (8 MiB).
#[must_use]
pub fn check_payload_bytes(payload: &Value) -> BoundCheck {
    let bytes = serde_json::to_vec(payload).map_or(usize::MAX, |bytes| bytes.len());
    BoundCheck {
        bound: BOUND_PAYLOAD_BYTES,
        passed: bytes <= MAX_BODY,
        observed: i64::try_from(bytes).unwrap_or(i64::MAX),
        rule: "payload <= 8388608 bytes",
    }
}

/// Check the serialized `nodes` shape and the fixture-pinned layout.
///
/// The layout constants mirror `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json`:
/// `AxSnapshot` is 0x78 bytes with `nodes` at +0x50, and `NodeAttrs` is 0xa0
/// bytes. In the payload, `nodes` is an array of objects that each carry an
/// integer `index`, a non-negative integer `depth`, and a string `description`.
#[must_use]
pub fn check_nodes_shape(payload: &Value) -> BoundCheck {
    let violations = nodes_shape_violations(payload);
    BoundCheck {
        bound: BOUND_NODES_SHAPE,
        passed: violations == 0 && layout_matches_fixture(),
        observed: i64::try_from(violations).unwrap_or(i64::MAX),
        rule: "nodes shape per snapshot-payload-layout.json; violations == 0",
    }
}

fn layout_matches_fixture() -> bool {
    NODES_OFFSET == 0x50 && AX_SNAPSHOT_SIZE == 0x78 && NODE_ATTRS_SIZE == 0xA0
}

fn nodes_shape_violations(payload: &Value) -> usize {
    if payload.as_object().is_none() {
        return 1;
    }
    let Some(nodes) = payload.get("nodes").and_then(Value::as_array) else {
        return 1;
    };
    nodes.iter().filter(|node| !valid_node(node)).count()
}

fn valid_node(node: &Value) -> bool {
    let Some(object) = node.as_object() else {
        return false;
    };
    object.len() == 3
        && object
            .get("index")
            .and_then(Value::as_i64)
            .is_some_and(|index| index >= 0)
        && object.get("depth").and_then(Value::as_u64).is_some()
        && object.get("description").and_then(Value::as_str).is_some()
}

/// Run every conformance bound against one captured snapshot.
#[must_use]
pub fn check_snapshot(snapshot: &AxSnapshot, pagination: PaginationArgs<'_>) -> ConformanceReport {
    let payload = serialize_snapshot(snapshot);
    let payload_bytes = serde_json::to_vec(&payload).map_or(usize::MAX, |bytes| bytes.len());
    let checks = vec![
        check_tree_depth(snapshot),
        check_pagination_offset(pagination.offset),
        check_pagination_limit(pagination.limit),
        check_pagination_snapshot_id(pagination.offset, pagination.snapshot_id),
        check_serialized_nodes(&payload),
        check_payload_bytes(&payload),
        check_nodes_shape(&payload),
    ];
    ConformanceReport {
        node_count: snapshot.nodes.len(),
        max_depth: max_depth(snapshot),
        payload_bytes,
        checks,
    }
}

#[cfg(test)]
mod tests;

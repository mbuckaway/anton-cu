// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the real-AX conformance bounds.

use cu_core::observation::bounds::{MAX_DEPTH, MAX_NODES};
use cu_core::observation::snapshot::{
    AX_SNAPSHOT_SIZE, AxNode, AxSnapshot, Bounds, ENTRY_SIZE, NODE_ATTRS_SIZE, NODES_OFFSET,
    PAGE_LEASE_OFFSET, WindowInfo, WindowRole,
};
use cu_core::observation::truncation::{TruncationReason, TruncationReasons};
use cu_core::tools::get_app_state::{LIMIT_DEFAULT, LIMIT_MAX, LIMIT_MIN, OFFSET_MAX, OFFSET_MIN};
use cu_core::uds::frame::MAX_BODY;
use serde_json::json;

use super::{
    BOUND_NODES_SHAPE, BOUND_PAGINATION_LIMIT, BOUND_PAGINATION_OFFSET,
    BOUND_PAGINATION_SNAPSHOT_ID, BOUND_PAYLOAD_BYTES, BOUND_SERIALIZED_NODES, BOUND_TREE_DEPTH,
    PaginationArgs, check_nodes_shape, check_pagination_limit, check_pagination_offset,
    check_pagination_snapshot_id, check_payload_bytes, check_serialized_nodes, check_snapshot,
    check_tree_depth, max_depth, serialize_snapshot,
};

fn node(index: i64, depth: usize) -> AxNode {
    AxNode {
        index,
        depth,
        description: format!("AXStaticText \"n{index}\""),
    }
}

fn snapshot_with(nodes: Vec<AxNode>) -> AxSnapshot {
    AxSnapshot {
        pid: 42,
        app: "com.example.ax".to_owned(),
        node_count: nodes.len(),
        nodes,
        ..AxSnapshot::default()
    }
}

fn valid_payload() -> serde_json::Value {
    json!({
        "nodes": [
            {"index": 0, "depth": 0, "description": "AXWindow \"Main\""},
            {"index": 1, "depth": 1, "description": "AXButton \"Save\""}
        ]
    })
}

#[test]
fn test_ax_conformance_layout_constants_match_fixture() {
    assert_eq!(NODES_OFFSET, 0x50);
    assert_eq!(AX_SNAPSHOT_SIZE, 0x78);
    assert_eq!(NODE_ATTRS_SIZE, 0xa0);
    assert_eq!(ENTRY_SIZE, 0x98);
    assert_eq!(PAGE_LEASE_OFFSET, 0xa0);
}

#[test]
fn test_ax_conformance_tree_depth_passes_at_limit() {
    let snapshot = snapshot_with(vec![node(0, 0), node(1, MAX_DEPTH)]);

    let check = check_tree_depth(&snapshot);

    assert_eq!(check.bound, BOUND_TREE_DEPTH);
    assert!(check.passed);
    assert_eq!(check.observed, i64::try_from(MAX_DEPTH).unwrap_or(i64::MAX));
    assert_eq!(check.rule, "depth <= 63");
}

#[test]
fn test_ax_conformance_tree_depth_fails_over_limit() {
    let snapshot = snapshot_with(vec![node(0, 0), node(1, MAX_DEPTH + 1)]);

    let check = check_tree_depth(&snapshot);

    assert_eq!(check.bound, BOUND_TREE_DEPTH);
    assert!(!check.passed);
    assert_eq!(
        check.observed,
        i64::try_from(MAX_DEPTH + 1).unwrap_or(i64::MAX)
    );
}

#[test]
fn test_ax_conformance_tree_depth_empty_snapshot_is_zero() {
    let snapshot = snapshot_with(Vec::new());

    let check = check_tree_depth(&snapshot);

    assert!(check.passed);
    assert_eq!((check.observed, max_depth(&snapshot)), (0, 0));
}

#[test]
fn test_ax_conformance_pagination_offset_passes_at_bounds() {
    let low = check_pagination_offset(OFFSET_MIN);
    let high = check_pagination_offset(OFFSET_MAX);

    assert_eq!(low.bound, BOUND_PAGINATION_OFFSET);
    assert!(low.passed);
    assert_eq!((low.observed, low.rule), (0, "offset 0..=4000"));
    assert!(high.passed);
    assert_eq!(high.observed, 4000);
}

#[test]
fn test_ax_conformance_pagination_offset_fails_below_zero() {
    let check = check_pagination_offset(OFFSET_MIN - 1);

    assert!(!check.passed);
    assert_eq!(check.observed, -1);
}

#[test]
fn test_ax_conformance_pagination_offset_fails_above_max() {
    let check = check_pagination_offset(OFFSET_MAX + 1);

    assert!(!check.passed);
    assert_eq!(check.observed, 4001);
}

#[test]
fn test_ax_conformance_pagination_limit_passes_at_bounds() {
    let low = check_pagination_limit(LIMIT_MIN);
    let high = check_pagination_limit(LIMIT_MAX);

    assert_eq!(low.bound, BOUND_PAGINATION_LIMIT);
    assert!(low.passed);
    assert_eq!((low.observed, low.rule), (1, "limit 1..=1000"));
    assert!(high.passed);
    assert_eq!(high.observed, 1000);
}

#[test]
fn test_ax_conformance_pagination_limit_fails_below_min() {
    let check = check_pagination_limit(LIMIT_MIN - 1);

    assert!(!check.passed);
    assert_eq!(check.observed, 0);
}

#[test]
fn test_ax_conformance_pagination_limit_fails_above_max() {
    let check = check_pagination_limit(LIMIT_MAX + 1);

    assert!(!check.passed);
    assert_eq!(check.observed, 1001);
}

#[test]
fn test_ax_conformance_pagination_snapshot_id_passes_without_offset() {
    let check = check_pagination_snapshot_id(OFFSET_MIN, None);

    assert_eq!(check.bound, BOUND_PAGINATION_SNAPSHOT_ID);
    assert!(check.passed);
    assert_eq!(check.observed, 0);
}

#[test]
fn test_ax_conformance_pagination_snapshot_id_passes_with_id() {
    let check = check_pagination_snapshot_id(1, Some("snapshot-id"));

    assert!(check.passed);
    assert_eq!(
        (check.observed, check.rule),
        (1, "offset > 0 requires snapshot_id")
    );
}

#[test]
fn test_ax_conformance_pagination_snapshot_id_fails_without_id() {
    let check = check_pagination_snapshot_id(1, None);

    assert!(!check.passed);
    assert_eq!(check.observed, 1);
}

#[test]
fn test_ax_conformance_pagination_snapshot_id_fails_with_empty_id() {
    let check = check_pagination_snapshot_id(1, Some(""));

    assert!(!check.passed);
}

#[test]
fn test_ax_conformance_serialized_nodes_passes_at_limit() {
    let payload = json!({"nodes": vec![json!({"index": 0}); MAX_NODES]});

    let check = check_serialized_nodes(&payload);

    assert_eq!(check.bound, BOUND_SERIALIZED_NODES);
    assert!(check.passed);
    assert_eq!(check.observed, i64::try_from(MAX_NODES).unwrap_or(i64::MAX));
    assert_eq!(check.rule, "nodes count <= 4000");
}

#[test]
fn test_ax_conformance_serialized_nodes_fails_over_limit() {
    let payload = json!({"nodes": vec![json!({"index": 0}); MAX_NODES + 1]});

    let check = check_serialized_nodes(&payload);

    assert!(!check.passed);
    assert_eq!(
        check.observed,
        i64::try_from(MAX_NODES + 1).unwrap_or(i64::MAX)
    );
}

#[test]
fn test_ax_conformance_serialized_nodes_fails_when_nodes_missing() {
    let payload = json!({"node_count": 0});

    let check = check_serialized_nodes(&payload);

    assert!(!check.passed);
    assert_eq!(check.observed, 0);
}

#[test]
fn test_ax_conformance_payload_bytes_passes_at_limit() {
    let padding = "a".repeat(MAX_BODY - 8);
    let payload = json!({"s": padding});

    let check = check_payload_bytes(&payload);

    assert_eq!(check.bound, BOUND_PAYLOAD_BYTES);
    assert!(check.passed);
    assert_eq!(check.observed, i64::try_from(MAX_BODY).unwrap_or(i64::MAX));
    assert_eq!(check.rule, "payload <= 8388608 bytes");
}

#[test]
fn test_ax_conformance_payload_bytes_fails_over_limit() {
    let padding = "a".repeat(MAX_BODY - 7);
    let payload = json!({"s": padding});

    let check = check_payload_bytes(&payload);

    assert!(!check.passed);
    assert_eq!(
        check.observed,
        i64::try_from(MAX_BODY + 1).unwrap_or(i64::MAX)
    );
}

#[test]
fn test_ax_conformance_nodes_shape_passes_for_serialized_snapshot() {
    let snapshot = snapshot_with(vec![node(0, 0), node(1, 1)]);
    let payload = serialize_snapshot(&snapshot);

    let check = check_nodes_shape(&payload);

    assert_eq!(check.bound, BOUND_NODES_SHAPE);
    assert!(check.passed);
    assert_eq!(check.observed, 0);
}

#[test]
fn test_ax_conformance_nodes_shape_passes_for_minimal_payload() {
    let check = check_nodes_shape(&valid_payload());

    assert!(check.passed);
    assert_eq!(check.observed, 0);
}

#[test]
fn test_ax_conformance_nodes_shape_fails_for_non_object_payload() {
    let check = check_nodes_shape(&json!([]));

    assert!(!check.passed);
    assert_eq!(check.observed, 1);
}

#[test]
fn test_ax_conformance_nodes_shape_fails_for_missing_nodes() {
    let check = check_nodes_shape(&json!({"node_count": 0}));

    assert!(!check.passed);
    assert_eq!(check.observed, 1);
}

#[test]
fn test_ax_conformance_nodes_shape_fails_for_non_array_nodes() {
    let check = check_nodes_shape(&json!({"nodes": "not-an-array"}));

    assert!(!check.passed);
    assert_eq!(check.observed, 1);
}

#[test]
fn test_ax_conformance_nodes_shape_counts_each_bad_node() {
    let payload = json!({
        "nodes": [
            "not-an-object",
            {"index": 0, "depth": 0},
            {"index": -1, "depth": 0, "description": "negative index"},
            {"index": 0, "depth": "deep", "description": "string depth"},
            {"index": 0, "depth": 0, "description": 7},
            {"index": 0, "depth": 0, "description": "extra", "extra": true},
            {"index": 0, "depth": 0, "description": "ok"}
        ]
    });

    let check = check_nodes_shape(&payload);

    assert!(!check.passed);
    assert_eq!(check.observed, 6);
}

#[test]
fn test_ax_conformance_serialize_snapshot_keeps_shape_and_layout() {
    let snapshot = AxSnapshot {
        pid: 42,
        app: "com.example.ax".to_owned(),
        root_idx: 0,
        node_count: 1,
        truncated: true,
        truncation_reasons: {
            let mut reasons = TruncationReasons::new();
            reasons.insert(TruncationReason::NodeCap);
            reasons
        },
        nodes: vec![node(0, 0)],
        windows: vec![
            WindowInfo {
                window_id: 7,
                title: "Main".to_owned(),
                role: WindowRole::Primary,
                frame: Some(Bounds {
                    x: 1.0,
                    y: 2.0,
                    width: 300.0,
                    height: 200.0,
                }),
            },
            WindowInfo {
                window_id: 8,
                title: String::new(),
                role: WindowRole::Other,
                frame: None,
            },
        ],
        primary_window_id: Some(7),
        ax_host_window_id: None,
        elements: Vec::new(),
        is_electron: false,
        has_cef: false,
        element_count: 1,
        active_surface: Default::default(),
        captured_bounds: None,
        screenshot: None,
    };

    let payload = serialize_snapshot(&snapshot);

    assert_eq!(payload["pid"], json!(42));
    assert_eq!(payload["node_count"], json!(1));
    assert_eq!(payload["truncated"], json!(true));
    assert_eq!(payload["truncation_reasons"], json!(["node_cap"]));
    assert_eq!(payload["nodes"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        payload["nodes"][0],
        json!({"index": 0, "depth": 0, "description": "AXStaticText \"n0\""})
    );
    assert_eq!(payload["windows"][0]["role"], json!("primary"));
    assert_eq!(payload["windows"][0]["frame"]["width"], json!(300.0));
    assert_eq!(payload["windows"][1]["role"], json!("other"));
    assert_eq!(payload["windows"][1]["frame"], serde_json::Value::Null);
    assert_eq!(payload["primary_window_id"], json!(7));
    assert_eq!(payload["ax_host_window_id"], serde_json::Value::Null);
    assert_eq!(payload["is_electron"], json!(false));
    assert_eq!(payload["has_cef"], json!(false));
    assert_eq!(payload["element_count"], json!(1));
}

#[test]
fn test_ax_conformance_check_snapshot_passes_in_bound_order() {
    let snapshot = snapshot_with(vec![node(0, 0), node(1, 1), node(2, 2)]);
    let pagination = PaginationArgs {
        offset: OFFSET_MIN,
        limit: LIMIT_DEFAULT,
        snapshot_id: None,
    };
    let payload = serialize_snapshot(&snapshot);
    let payload_bytes = serde_json::to_vec(&payload).map_or(usize::MAX, |bytes| bytes.len());

    let report = check_snapshot(&snapshot, pagination);

    assert!(report.passed());
    assert!(report.failed_bounds().is_empty());
    assert_eq!((report.node_count, report.max_depth), (3, 2));
    assert_eq!(report.payload_bytes, payload_bytes);
    assert_eq!(
        report
            .checks
            .iter()
            .map(|check| check.bound)
            .collect::<Vec<_>>(),
        vec![
            BOUND_TREE_DEPTH,
            BOUND_PAGINATION_OFFSET,
            BOUND_PAGINATION_LIMIT,
            BOUND_PAGINATION_SNAPSHOT_ID,
            BOUND_SERIALIZED_NODES,
            BOUND_PAYLOAD_BYTES,
            BOUND_NODES_SHAPE,
        ]
    );
}

#[test]
fn test_ax_conformance_check_snapshot_names_every_failed_bound() {
    let snapshot = snapshot_with(vec![node(0, MAX_DEPTH + 1)]);
    let pagination = PaginationArgs {
        offset: OFFSET_MAX + 1,
        limit: LIMIT_MIN - 1,
        snapshot_id: None,
    };

    let report = check_snapshot(&snapshot, pagination);

    assert!(!report.passed());
    assert_eq!(
        report.failed_bounds(),
        vec![
            BOUND_TREE_DEPTH,
            BOUND_PAGINATION_OFFSET,
            BOUND_PAGINATION_LIMIT,
            BOUND_PAGINATION_SNAPSHOT_ID,
        ]
    );
}

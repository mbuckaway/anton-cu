// SPDX-License-Identifier: LicenseRef-Proprietary

//! Integration tests for the recovered observation payload layout and bounds.

use std::io;
use std::time::Duration;

use cu_core::observation::bounds::{CaptureBounds, MAX_ATTR_BYTES, MAX_DEPTH, MAX_NODES};
use cu_core::observation::snapshot::{
    ACTION_TARGET_OFFSET, AX_NODE_STRIDE, AX_SNAPSHOT_SIZE, ENTRY_SIZE, NODE_ATTRS_SIZE,
    NODES_OFFSET, PAGE_LEASE_OFFSET, PAGE_LEASE_SIZE,
};
use serde_json::Value;

fn ax_fixture(name: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let path = format!(
        "{}/../../fixtures/kimicu-0.7.10/ax/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn parse_hex(text: &str) -> Result<usize, Box<dyn std::error::Error>> {
    let digits = text
        .trim()
        .strip_prefix("0x")
        .ok_or_else(|| io::Error::other(format!("not a hex offset: {text}")))?;
    Ok(usize::from_str_radix(digits, 16)?)
}

#[test]
fn ax12_snapshot_payload_layout() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let fixture = ax_fixture("snapshot-payload-layout.json")?;
    let observed = &fixture["observed"];
    let nodes_offset = observed["nodes_offset"]
        .as_str()
        .ok_or_else(|| io::Error::other("nodes_offset"))?;
    let node_attrs_size = observed["node_attrs_size"]
        .as_str()
        .ok_or_else(|| io::Error::other("node_attrs_size"))?;
    let page_lease_offset = observed["page_lease_offset"]
        .as_str()
        .ok_or_else(|| io::Error::other("page_lease_offset"))?;
    let action_target_offset = observed["action_target_offset"]
        .as_str()
        .ok_or_else(|| io::Error::other("action_target_offset"))?;
    let getter = observed["nodes_accessor_getter"]
        .as_str()
        .ok_or_else(|| io::Error::other("nodes_accessor_getter"))?;
    let modify = observed["nodes_accessor_modify"]
        .as_str()
        .ok_or_else(|| io::Error::other("nodes_accessor_modify"))?;
    let refcounted = observed["refcounted_fields"]
        .as_array()
        .ok_or_else(|| io::Error::other("refcounted_fields"))?;
    let decision = fixture["decision"]
        .as_str()
        .ok_or_else(|| io::Error::other("decision"))?;

    // Act / Assert
    assert_eq!(parse_hex(nodes_offset)?, 0x50);
    assert_eq!(NODES_OFFSET, 0x50);
    assert_eq!(parse_hex(nodes_offset)?, NODES_OFFSET);
    assert_eq!(parse_hex(node_attrs_size)?, 0xa0);
    assert_eq!(NODE_ATTRS_SIZE, 0xa0);
    assert_eq!(parse_hex(node_attrs_size)?, NODE_ATTRS_SIZE);
    assert_eq!(ENTRY_SIZE, 0x98);
    assert_eq!(parse_hex(action_target_offset)?, 0x10);
    assert_eq!(ACTION_TARGET_OFFSET, 0x10);
    assert_eq!(PAGE_LEASE_OFFSET, 0xa0);
    assert_ne!(PAGE_LEASE_OFFSET, NODES_OFFSET);
    assert_eq!(AX_SNAPSHOT_SIZE, 0x78);
    assert_eq!(AX_NODE_STRIDE, 0xC0);
    assert_eq!(PAGE_LEASE_SIZE, 0x50);
    assert!(page_lease_offset.starts_with("0xa0"));
    assert!(page_lease_offset.contains("distinct field"));
    assert!(getter.contains("#0x50"));
    assert!(modify.contains("#0x50"));
    assert!(decision.contains("Entry remains 0x98"));
    assert!(
        refcounted
            .iter()
            .any(|field| field.as_str() == Some("0x50"))
    );
    Ok(())
}

#[test]
fn test_ax_scaling_bounds_match_the_depth_and_payload_fixtures()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let depth_fixture = ax_fixture("depth-bound.json")?;
    let observed = &depth_fixture["observed"];
    let bounds = CaptureBounds::default();
    let fixture_nodes = observed["max_nodes"]
        .as_u64()
        .ok_or_else(|| io::Error::other("max_nodes"))?;
    let fixture_depth = observed["max_depth"]
        .as_u64()
        .ok_or_else(|| io::Error::other("max_depth"))?;

    // Act / Assert
    assert_eq!(fixture_nodes, 4_000);
    assert_eq!(fixture_depth, 63);
    assert_eq!(MAX_NODES, 4_000);
    assert_eq!(MAX_DEPTH, 63);
    assert_eq!(MAX_ATTR_BYTES, 2_097_152);
    assert_eq!(bounds.max_nodes, 4_000);
    assert_eq!(bounds.max_depth, 63);
    assert_eq!(bounds.max_attr_bytes, 2_097_152);
    assert_eq!(bounds.deadline, Duration::from_secs(5));
    assert!(bounds.node_allowed(3_999));
    assert!(!bounds.node_allowed(4_000));
    assert!(bounds.depth_allowed(63));
    assert!(!bounds.depth_allowed(64));
    assert!(bounds.bytes_allowed(2_097_152));
    assert!(!bounds.bytes_allowed(2_097_153));
    Ok(())
}

#[test]
fn ax28_scaling_4000_boundary_truncates_once_and_renders_reason()
-> Result<(), Box<dyn std::error::Error>> {
    use cu_core::observation::bounds::MAX_NODES;
    use cu_core::observation::render::{RenderOptions, render_app_state};
    use cu_core::observation::snapshot::AxSnapshot;
    use cu_core::observation::truncation::{TruncationReason, TruncationReasons};

    let fixture = ax_fixture("scaling-4000.json")?;
    let observed = &fixture["observed"];
    let max_nodes = observed["max_nodes"]
        .as_u64()
        .ok_or_else(|| io::Error::other("max_nodes"))?;
    let node_count = observed["node_count"]
        .as_u64()
        .ok_or_else(|| io::Error::other("node_count"))?;
    let fixture_reasons: Vec<String> = observed["truncation_reasons"]
        .as_array()
        .ok_or_else(|| io::Error::other("truncation_reasons"))?
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let expected_line = observed["expected_truncated_line"]
        .as_str()
        .ok_or_else(|| io::Error::other("expected_truncated_line"))?;
    let expected_lines = observed["expected_node_line_count"]
        .as_u64()
        .ok_or_else(|| io::Error::other("expected_node_line_count"))?;
    let bounds = CaptureBounds::default();

    let mut reasons = TruncationReasons::new();
    let inserted = reasons.insert(TruncationReason::NodeCap);
    let nodes: Vec<cu_core::observation::snapshot::AxNode> = (0..node_count)
        .map(|index| cu_core::observation::snapshot::AxNode {
            index: i64::try_from(index + 1).unwrap_or(i64::MAX),
            depth: 0,
            description: format!("node {index}"),
        })
        .collect();
    let snapshot = AxSnapshot {
        pid: 42,
        app: "com.example.scaling".to_owned(),
        node_count: nodes.len(),
        nodes,
        truncation_reasons: reasons.clone(),
        ..AxSnapshot::default()
    };

    let rendered = render_app_state(&snapshot, RenderOptions::default());

    assert_eq!(fixture["synthetic"], Value::Bool(true));
    assert_eq!(max_nodes, 4_000);
    assert_eq!(node_count, 4_000);
    assert_eq!(max_nodes as usize, MAX_NODES);
    assert_eq!(expected_lines, 4_000);
    assert_eq!(snapshot.nodes.len(), 4_000);
    assert!(inserted);
    assert_eq!(reasons.len(), 1);
    assert_eq!(reasons.labels(), fixture_reasons);
    assert!(bounds.node_allowed(MAX_NODES - 1));
    assert!(!bounds.node_allowed(MAX_NODES));
    assert!(rendered.contains(expected_line));
    assert!(!rendered.contains("- truncated: false"));
    Ok(())
}

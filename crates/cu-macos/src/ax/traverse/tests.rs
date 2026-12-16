// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the generic accessibility tree walker.

use std::time::Duration;

use cu_core::clock::MockClock;
use cu_core::observation::bounds::MAX_ATTR_BYTES;
use cu_core::platform::{AxError, NodeAttrs};

use super::{describe_node, walk_tree};
use crate::ax::{TraversalBudget, TraversalMode};

fn fixed_clock(now: Duration, calls: usize) -> MockClock {
    let mut clock = MockClock::new();
    clock.expect_now().times(calls).returning(move || now);
    clock
}

fn attrs(role: &str, title: Option<&str>) -> NodeAttrs {
    NodeAttrs {
        role: (!role.is_empty()).then(|| role.to_owned()),
        title: title.map(str::to_owned),
        ..NodeAttrs::default()
    }
}

fn edge(children: &[(u32, Vec<u32>)], id: u32) -> Vec<u32> {
    children
        .iter()
        .find(|(parent, _)| *parent == id)
        .map(|(_, values)| values.clone())
        .unwrap_or_default()
}

fn role_for(id: u32) -> NodeAttrs {
    match id {
        1 => attrs("AXWindow", Some("Main")),
        2 => attrs("AXButton", Some("Save")),
        3 => attrs("AXGroup", None),
        _ => attrs("AXStaticText", Some("Text")),
    }
}

fn chain_child(id: u32) -> Vec<u32> {
    if id < 70 { vec![id + 1] } else { Vec::new() }
}

#[test]
fn test_traverse_walks_depth_first_and_assigns_indices() {
    // Arrange
    let edges = vec![(1, vec![2, 3]), (2, vec![4]), (3, vec![]), (4, vec![])];
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);

    // Act
    let walk = walk_tree(
        &1_u32,
        |id| Ok(role_for(*id)),
        |id| edge(&edges, *id),
        |left, right| left == right,
        &mut budget,
    );

    // Assert
    assert_eq!(
        walk.nodes
            .iter()
            .map(|node| (node.index, node.depth, node.description.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (0, 0, "AXWindow \"Main\""),
            (1, 1, "AXButton \"Save\""),
            (2, 2, "AXStaticText \"Text\""),
            (3, 1, "AXGroup"),
        ]
    );
    assert_eq!(walk.elements, vec![1, 2, 4, 3]);
    assert_eq!(walk.reasons.len(), 0);
    assert_eq!(budget.node_count(), 4);
}

#[test]
fn test_traverse_cycle_guard_skips_an_ancestor_element() {
    // Arrange
    let edges = vec![(1, vec![2]), (2, vec![1])];
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);

    // Act
    let walk = walk_tree(
        &1_u32,
        |id| Ok(role_for(*id)),
        |id| edge(&edges, *id),
        |left, right| left == right,
        &mut budget,
    );

    // Assert
    assert_eq!(walk.elements, vec![1, 2]);
    assert_eq!(walk.nodes.len(), 2);
}

#[test]
fn test_traverse_depth_cap_rejects_the_64th_level() {
    // Arrange
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);

    // Act
    let walk = walk_tree(
        &0_u32,
        |id| Ok(role_for(*id)),
        |id| chain_child(*id),
        |left, right| left == right,
        &mut budget,
    );

    // Assert
    assert_eq!(walk.nodes.len(), 64);
    assert_eq!(walk.reasons.labels(), vec!["depth_cap"]);
}

#[test]
fn test_traverse_cancelled_walk_returns_no_nodes() {
    // Arrange
    let edges = vec![(1, vec![2])];
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || true;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);

    // Act
    let walk = walk_tree(
        &1_u32,
        |id| Ok(role_for(*id)),
        |id| edge(&edges, *id),
        |left, right| left == right,
        &mut budget,
    );

    // Assert
    assert_eq!(walk.nodes.len(), 0);
    assert_eq!(walk.elements.len(), 0);
    assert_eq!(walk.reasons.labels(), vec!["request_cancelled"]);
}

#[test]
fn test_traverse_byte_cap_rejects_an_over_cap_node_in_standard_mode() {
    // Arrange
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);
    let oversized = NodeAttrs {
        value: Some("a".repeat(MAX_ATTR_BYTES + 1)),
        ..NodeAttrs::default()
    };

    // Act
    let walk = walk_tree(
        &1_u32,
        |_| Ok(oversized.clone()),
        |_| Vec::new(),
        |left, right| left == right,
        &mut budget,
    );

    // Assert
    assert_eq!(walk.nodes.len(), 0);
    assert_eq!(walk.reasons.labels(), vec!["byte_cap"]);
}

#[test]
fn test_traverse_attribute_error_falls_back_to_default_attrs() {
    // Arrange
    let clock = fixed_clock(Duration::ZERO, 1);
    let cancelled = || false;
    let mut budget = TraversalBudget::new(&clock, TraversalMode::Standard, &cancelled);

    // Act
    let walk = walk_tree(
        &1_u32,
        |_| Err(AxError::MultiAttribute),
        |_| Vec::new(),
        |left, right| left == right,
        &mut budget,
    );

    // Assert
    assert_eq!(walk.nodes.len(), 1);
    assert_eq!(walk.nodes[0].description, "AXUnknown");
}

#[test]
fn test_traverse_describe_node_prefers_title_then_description_then_value() {
    let titled = NodeAttrs {
        role: Some("AXButton".to_owned()),
        title: Some("Save".to_owned()),
        description: Some("ignored".to_owned()),
        ..NodeAttrs::default()
    };
    let described = NodeAttrs {
        role: Some("AXButton".to_owned()),
        description: Some("Saves".to_owned()),
        value: Some("ignored".to_owned()),
        ..NodeAttrs::default()
    };
    let valued = NodeAttrs {
        role: Some("AXStaticText".to_owned()),
        value: Some("hello".to_owned()),
        ..NodeAttrs::default()
    };
    let bare = NodeAttrs {
        role: Some("AXGroup".to_owned()),
        ..NodeAttrs::default()
    };
    let unknown = NodeAttrs::default();

    assert_eq!(
        (
            describe_node(&titled),
            describe_node(&described),
            describe_node(&valued),
            describe_node(&bare),
            describe_node(&unknown),
        ),
        (
            "AXButton \"Save\"".to_owned(),
            "AXButton \"Saves\"".to_owned(),
            "AXStaticText \"hello\"".to_owned(),
            "AXGroup".to_owned(),
            "AXUnknown".to_owned(),
        )
    );
}

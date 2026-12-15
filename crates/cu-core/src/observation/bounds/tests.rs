// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the capture-bound constant set.

use std::time::Duration;

use super::{CaptureBounds, MAX_ATTR_BYTES, MAX_DEPTH, MAX_NODES, TRAVERSAL_DEADLINE};

#[test]
fn test_bounds_constants_match_the_recovered_limits() {
    assert_eq!(
        (MAX_NODES, MAX_DEPTH, MAX_ATTR_BYTES, TRAVERSAL_DEADLINE),
        (4_000, 63, 2_097_152, Duration::from_secs(5))
    );
}

#[test]
fn test_bounds_default_matches_the_constants() {
    assert_eq!(
        CaptureBounds::default(),
        CaptureBounds {
            max_nodes: MAX_NODES,
            max_depth: MAX_DEPTH,
            max_attr_bytes: MAX_ATTR_BYTES,
            deadline: TRAVERSAL_DEADLINE,
        }
    );
}

#[test]
fn test_bounds_node_allowed_boundary() {
    let bounds = CaptureBounds::default();

    assert_eq!(
        (
            bounds.node_allowed(0),
            bounds.node_allowed(3_999),
            bounds.node_allowed(4_000),
            bounds.node_allowed(4_001),
        ),
        (true, true, false, false)
    );
}

#[test]
fn test_bounds_depth_allowed_boundary() {
    let bounds = CaptureBounds::default();

    assert_eq!(
        (
            bounds.depth_allowed(0),
            bounds.depth_allowed(63),
            bounds.depth_allowed(64),
        ),
        (true, true, false)
    );
}

#[test]
fn test_bounds_bytes_allowed_boundary() {
    let bounds = CaptureBounds::default();

    assert_eq!(
        (
            bounds.bytes_allowed(0),
            bounds.bytes_allowed(MAX_ATTR_BYTES),
            bounds.bytes_allowed(MAX_ATTR_BYTES + 1),
        ),
        (true, true, false)
    );
}

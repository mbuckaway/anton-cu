// SPDX-License-Identifier: LicenseRef-Proprietary

//! The single capture-bound constant set for accessibility traversal.
//!
//! The counts come from `fixtures/kimicu-0.7.10/ax/depth-bound.json` and
//! `docs/source-inventory.md`: 4,000 nodes, depth 63 (`RD-5`), 2,097,152 UTF-8
//! attribute bytes, and a 5 s monotonic deadline.

use std::time::Duration;

/// The maximum number of accessibility nodes in one snapshot.
pub const MAX_NODES: usize = 4_000;

/// The maximum accessibility traversal depth (`RD-5`).
pub const MAX_DEPTH: usize = 63;

/// The maximum accepted attribute text in UTF-8 bytes.
pub const MAX_ATTR_BYTES: usize = 2_097_152;

/// The traversal deadline measured on the monotonic clock.
pub const TRAVERSAL_DEADLINE: Duration = Duration::from_secs(5);

/// Hold the capture bounds in one value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureBounds {
    /// The maximum number of nodes.
    pub max_nodes: usize,
    /// The maximum traversal depth.
    pub max_depth: usize,
    /// The maximum accepted attribute text in UTF-8 bytes.
    pub max_attr_bytes: usize,
    /// The traversal deadline.
    pub deadline: Duration,
}

impl CaptureBounds {
    /// Return the default capture bounds.
    pub const DEFAULT: Self = Self {
        max_nodes: MAX_NODES,
        max_depth: MAX_DEPTH,
        max_attr_bytes: MAX_ATTR_BYTES,
        deadline: TRAVERSAL_DEADLINE,
    };

    /// Return true when the current node count can accept one more node.
    #[must_use]
    pub const fn node_allowed(&self, nodes: usize) -> bool {
        nodes < self.max_nodes
    }

    /// Return true when `depth` is within the depth bound.
    #[must_use]
    pub const fn depth_allowed(&self, depth: usize) -> bool {
        depth <= self.max_depth
    }

    /// Return true when `bytes` is within the attribute byte bound.
    #[must_use]
    pub const fn bytes_allowed(&self, bytes: usize) -> bool {
        bytes <= self.max_attr_bytes
    }
}

impl Default for CaptureBounds {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests;

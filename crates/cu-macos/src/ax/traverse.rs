// SPDX-License-Identifier: LicenseRef-Proprietary

//! The generic accessibility tree walker over injected node callbacks.
//!
//! The walker is platform-neutral: it reads attributes and children through
//! callbacks, enforces the shared [`TraversalBudget`], and returns nodes,
//! element handles and truncation reasons. Live capture wires the callbacks to
//! the FFI module; unit tests inject in-memory trees.

use cu_core::observation::snapshot::AxNode;
use cu_core::observation::truncation::TruncationReasons;
use cu_core::platform::{AxError, NodeAttrs};

use super::TraversalBudget;

/// Hold the result of one accessibility tree walk.
pub(crate) struct TreeWalk<H> {
    /// The captured nodes in depth-first order.
    pub(crate) nodes: Vec<AxNode>,
    /// The element handles aligned with `nodes`.
    pub(crate) elements: Vec<H>,
    /// The lossy truncation reasons in insertion order.
    pub(crate) reasons: TruncationReasons,
}

struct Walker<'a, 'b, H, R, C, S> {
    read_attrs: &'a mut R,
    read_children: &'a mut C,
    same_element: &'a S,
    budget: &'a mut TraversalBudget<'b>,
    ancestors: Vec<H>,
    walk: TreeWalk<H>,
}

impl<H, R, C, S> Walker<'_, '_, H, R, C, S>
where
    H: Clone,
    R: FnMut(&H) -> Result<NodeAttrs, AxError>,
    C: FnMut(&H) -> Vec<H>,
    S: Fn(&H, &H) -> bool,
{
    fn visit(&mut self, element: H, depth: usize) {
        if self
            .ancestors
            .iter()
            .any(|ancestor| (self.same_element)(ancestor, &element))
        {
            return;
        }
        if !self.budget.check_depth(depth, &mut self.walk.reasons) {
            return;
        }
        if !self.budget.visit(&mut self.walk.reasons) {
            return;
        }
        let attrs = (self.read_attrs)(&element).unwrap_or_default();
        if !self.budget.accept(&attrs, &mut self.walk.reasons) {
            return;
        }
        let index = i64::try_from(self.walk.nodes.len()).unwrap_or(i64::MAX);
        self.walk.nodes.push(AxNode {
            index,
            depth,
            description: describe_node(&attrs),
        });
        self.walk.elements.push(element.clone());
        let children = (self.read_children)(&element);
        self.ancestors.push(element);
        for child in children {
            self.visit(child, depth + 1);
        }
        self.ancestors.pop();
    }
}

/// Walk the tree rooted at `root` with depth-first pre-order traversal.
pub(crate) fn walk_tree<H: Clone>(
    root: &H,
    mut read_attrs: impl FnMut(&H) -> Result<NodeAttrs, AxError>,
    mut read_children: impl FnMut(&H) -> Vec<H>,
    same_element: impl Fn(&H, &H) -> bool,
    budget: &mut TraversalBudget<'_>,
) -> TreeWalk<H> {
    let mut walker = Walker {
        read_attrs: &mut read_attrs,
        read_children: &mut read_children,
        same_element: &same_element,
        budget,
        ancestors: Vec::new(),
        walk: TreeWalk {
            nodes: Vec::new(),
            elements: Vec::new(),
            reasons: TruncationReasons::new(),
        },
    };
    walker.visit(root.clone(), 0);
    walker.walk
}

/// Build the rendered node description from the recovered attributes.
///
/// `RD-42` freezes this documented target heuristic: the exact
/// `AXTree.AxSnapshot.describe` output format in 0.7.10 (`0x100066604`) is
/// unrecovered, and fixture `ax/render-node-page.json` records `describe()` as
/// out of scope. The first non-empty of `title`, `description` and `value`
/// renders as `ROLE "<text>"`, otherwise `ROLE`; an absent or empty role falls
/// back to `AXUnknown`.
#[must_use]
pub(crate) fn describe_node(attrs: &NodeAttrs) -> String {
    let role = attrs
        .role
        .as_deref()
        .filter(|value| !value.is_empty())
        .unwrap_or("AXUnknown");
    let label = [
        attrs.title.as_deref(),
        attrs.description.as_deref(),
        attrs.value.as_deref(),
    ]
    .into_iter()
    .flatten()
    .find(|value| !value.is_empty());
    match label {
        Some(text) => format!("{role} \"{text}\""),
        None => role.to_owned(),
    }
}

#[cfg(test)]
mod tests;

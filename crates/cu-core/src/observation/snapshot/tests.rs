// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the snapshot payload model and its recovered layout constants.

use super::{
    ACTION_TARGET_OFFSET, AX_NODE_STRIDE, AX_SNAPSHOT_SIZE, ActiveSurfaceMetadata, AxNode,
    AxSnapshot, Bounds, ENTRY_SIZE, NODE_ATTRS_SIZE, NODES_OFFSET, PAGE_LEASE_OFFSET,
    PAGE_LEASE_SIZE, ScreenshotDimensions, WindowInfo, WindowRole,
};

#[test]
fn test_snapshot_layout_constants_match_the_committed_fixture() {
    assert_eq!(
        (
            AX_SNAPSHOT_SIZE,
            NODES_OFFSET,
            NODE_ATTRS_SIZE,
            ENTRY_SIZE,
            AX_NODE_STRIDE,
            ACTION_TARGET_OFFSET,
            PAGE_LEASE_OFFSET,
            PAGE_LEASE_SIZE,
        ),
        (0x78, 0x50, 0xA0, 0x98, 0xC0, 0x10, 0xA0, 0x50)
    );
}

#[test]
fn test_snapshot_default_is_empty_and_decoupled_from_the_page_lease() {
    let snapshot = AxSnapshot::default();

    assert_eq!(
        (
            snapshot.pid,
            snapshot.app.as_str(),
            snapshot.root_idx,
            snapshot.node_count,
            snapshot.truncated,
            snapshot.nodes.len(),
            snapshot.windows.len(),
            snapshot.primary_window_id,
            snapshot.ax_host_window_id,
            snapshot.elements.len(),
        ),
        (0, "", 0, 0, false, 0, 0, None, None, 0)
    );
    assert_eq!(
        (
            snapshot.is_electron,
            snapshot.has_cef,
            snapshot.element_count,
            snapshot.captured_bounds,
            snapshot.screenshot,
        ),
        (false, false, 0, None, None)
    );
    assert_eq!(snapshot.active_surface, ActiveSurfaceMetadata::default());
    assert_eq!(PAGE_LEASE_OFFSET, 0xA0);
}

#[test]
fn test_snapshot_model_types_are_constructible() {
    let node = AxNode {
        index: 3,
        depth: 1,
        description: "AXButton Save".to_owned(),
    };
    let window = WindowInfo {
        window_id: 9,
        title: "Main".to_owned(),
        role: WindowRole::Primary,
        frame: Some(Bounds {
            x: 1.0,
            y: 2.0,
            width: 3.0,
            height: 4.0,
        }),
    };
    let screenshot = ScreenshotDimensions {
        width: 10,
        height: 20,
    };
    assert_eq!((node.index, node.depth), (3, 1));
    assert_eq!((window.window_id, window.role), (9, WindowRole::Primary));
    assert_eq!((screenshot.width, screenshot.height), (10, 20));
}

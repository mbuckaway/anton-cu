// SPDX-License-Identifier: LicenseRef-Proprietary

//! Prove that the core crate keeps the one-way dependency graph and the input
//! delivery static-scan contract.

use std::path::{Path, PathBuf};

#[test]
fn test_dependency_graph_core_has_no_macos_dependency() {
    // Arrange
    let manifest = include_str!("../Cargo.toml");

    // Act
    let depends_on_macos = manifest.contains("cu-macos");

    // Assert
    assert!(
        !depends_on_macos,
        "cu-core must never depend on cu-macos; the platform crate depends on it"
    );
}

fn collect_rust_sources(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rust_sources(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            out.push(path);
        }
    }
}

fn source_corpus() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let crates = root.join("crates");
    let mut files = Vec::new();
    collect_rust_sources(&crates, &mut files);
    files
        .iter()
        .filter_map(|path| std::fs::read_to_string(path).ok())
        .collect()
}

#[test]
fn test_static_scan_forbids_global_post_warp_hid_and_hotkey() {
    // Arrange: split the needles so this test source does not contain them.
    let global_post = format!("{}{}", "CGEvent", "Post(");
    let warp = format!("{}{}", "CGWarp", "MouseCursorPosition");
    let hid = format!("{}{}", "IO", "HID");
    let hotkey = format!("{}{}", "Register", "EventHotKey");
    let pid_post = format!("{}{}", "CGEvent", "PostToPid");
    let corpus = source_corpus();

    // Act
    let global_posts: Vec<bool> = corpus
        .iter()
        .map(|text| text.contains(&global_post))
        .collect();
    let warps: Vec<bool> = corpus.iter().map(|text| text.contains(&warp)).collect();
    let hids: Vec<bool> = corpus.iter().map(|text| text.contains(&hid)).collect();
    let hotkeys: Vec<bool> = corpus.iter().map(|text| text.contains(&hotkey)).collect();
    let pid_posts = corpus
        .iter()
        .filter(|text| text.contains(&pid_post))
        .count();

    // Assert
    assert!(!corpus.is_empty());
    assert!(!global_posts.contains(&true), "global post found in crates");
    assert!(!warps.contains(&true), "cursor warp found in crates");
    assert!(
        !hids.contains(&true),
        "low-level HID symbol found in crates"
    );
    assert!(!hotkeys.contains(&true), "global hotkey found in crates");
    assert!(pid_posts > 0, "pid-scoped post missing from crates");
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Prove that the core crate keeps the one-way dependency graph.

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

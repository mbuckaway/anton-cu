// SPDX-License-Identifier: LicenseRef-Proprietary

//! `in18`: `debug_tap` availability behind the `debug-tap` feature.

use cu_core::tools::{all_schemas, debug_tap, registry, schema_for};

#[test]
fn in18_debug_tap_availability() {
    // Arrange
    let schema = schema_for("debug_tap");
    let catalog = all_schemas();
    let active = registry::active_methods();
    let with_feature = registry::methods(true);

    // Act / Assert
    let enabled = cfg!(feature = "debug-tap");
    assert_eq!(debug_tap::available(), enabled);
    if enabled {
        assert!(active.contains(&"debug_tap"));
        assert_eq!(active.len(), 21);
    } else {
        assert!(!active.contains(&"debug_tap"));
        assert_eq!(active.len(), 20);
    }
    assert!(with_feature.contains(&"debug_tap"));
    assert_eq!(with_feature.len(), 21);
    assert_eq!(schema, Some(debug_tap::schema()));
    assert_eq!(catalog.len(), 21);
    assert_eq!(registry::TAG_ORDER.len(), 21);
    assert_eq!(
        registry::resolve("debug_tap"),
        Ok(registry::ToolTag::DebugTap)
    );
}

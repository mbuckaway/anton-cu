// SPDX-License-Identifier: LicenseRef-Proprietary

//! `in01`: pid-scoped input delivery; `in18`: `debug_tap` availability.

use cu_core::platform::{EventBoundary, InputEvent, PlatformError, post_event_to_pid};
use cu_core::tools::{all_schemas, debug_tap, registry, schema_for};
use mockall::predicate::eq;

/// The target pid for the pid-scoped post test.
const TARGET_PID: i32 = 4242;

mod post_spy {
    use super::{EventBoundary, InputEvent, PlatformError};

    mockall::mock! {
        pub Boundary {}
        impl EventBoundary for Boundary {
            fn post_to_pid(&self, pid: i32, event: &InputEvent) -> Result<(), PlatformError>;
            fn post_global(&self, event: &InputEvent) -> Result<(), PlatformError>;
        }
    }
}

use post_spy::MockBoundary;

#[test]
fn in01_post_to_pid_only() {
    // Arrange
    let event = InputEvent::Key { code: 0 };
    let mut boundary = MockBoundary::new();
    boundary
        .expect_post_to_pid()
        .with(eq(TARGET_PID), eq(event))
        .times(1)
        .returning(|_, _| Ok(()));
    boundary
        .expect_post_global()
        .with(eq(event))
        .times(0)
        .returning(|_| Err(PlatformError::Denied));

    // Act
    let result = post_event_to_pid(&boundary, TARGET_PID, &event);

    // Assert
    assert_eq!(result, Ok(()));
}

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

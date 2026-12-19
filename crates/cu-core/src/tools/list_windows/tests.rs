// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `list_windows` scope, filter, sort and supplement rules.

use std::cmp::Ordering;
use std::time::Duration;

use serde_json::{Map, json};

use crate::platform::{
    AppEntry, AppLabel, MockProcessAndWindows, PlatformError, PlatformWindow, SupplementalWindow,
    WindowBounds,
};

use super::{
    Args, ERROR_EMPTY_APP_FILTER, ERROR_INVALID_ARGS, ERROR_NO_TARGET_APP, ListWindowsError,
    Result as ListResult, WindowEntry, from_arguments, run,
};

fn bounds(width: f64, height: f64) -> WindowBounds {
    WindowBounds {
        x: 0.0,
        y: 0.0,
        width,
        height,
    }
}

fn window(
    window_id: u32,
    pid: i32,
    layer: i32,
    width: f64,
    height: f64,
    title: &str,
) -> PlatformWindow {
    PlatformWindow {
        window_id,
        pid,
        layer,
        bounds: bounds(width, height),
        title: title.to_owned(),
    }
}

fn supplemental(
    window_id: u32,
    subrole: &str,
    title: &str,
    width: f64,
    height: f64,
) -> SupplementalWindow {
    SupplementalWindow {
        window_id,
        subrole: subrole.to_owned(),
        title: title.to_owned(),
        bounds: bounds(width, height),
    }
}

fn label(bundle_id: &str, name: &str) -> AppLabel {
    AppLabel {
        bundle_id: Some(bundle_id.to_owned()),
        name: Some(name.to_owned()),
    }
}

fn window_entry(app: &str, pid: i32, window_id: u32, title: Option<&str>) -> WindowEntry {
    WindowEntry {
        app: app.to_owned(),
        pid,
        window_id,
        title: title.map(str::to_owned),
    }
}

#[test]
fn test_list_windows_from_arguments_accepts_pid_and_app() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let mut arguments = Map::new();
    arguments.insert("pid".to_owned(), json!(42));
    arguments.insert("app".to_owned(), json!("Ada"));
    arguments.insert("mode".to_owned(), json!("ax"));

    // Act
    let args = from_arguments(&arguments).map_err(std::io::Error::other)?;

    // Assert
    assert_eq!(
        args,
        Args {
            app: Some("Ada".to_owned()),
            pid: Some(42),
        }
    );
    Ok(())
}

#[test]
fn test_list_windows_from_arguments_rejects_bad_types_with_the_pinned_error() {
    // Arrange
    let mut arguments = Map::new();
    arguments.insert("pid".to_owned(), json!("not-a-number"));

    // Act
    let result = from_arguments(&arguments);

    // Assert
    assert_eq!(result, Err(ListWindowsError::InvalidArguments));
    assert_eq!(ERROR_INVALID_ARGS, "invalid window listing arguments");
    assert_eq!(ERROR_INVALID_ARGS.len(), 32);
}

#[test]
fn test_list_windows_empty_trimmed_app_filter_returns_empty_app_filter() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(0);
    apps.expect_list_apps().times(0);
    let args = Args {
        app: Some(" \n\t ".to_owned()),
        pid: None,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(result, ListResult::failure(ERROR_EMPTY_APP_FILTER));
    assert_eq!(ERROR_EMPTY_APP_FILTER, "empty app filter");
    assert_eq!(ERROR_EMPTY_APP_FILTER.len(), 16);
}

#[test]
fn test_list_windows_explicit_pid_wins_over_app_and_supplements() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps().times(0);
    apps.expect_launch_app().times(0);
    apps.expect_windows().times(1).returning(|| {
        Ok(vec![
            window(1, 42, 0, 200.0, 100.0, "Main"),
            window(2, 7, 0, 300.0, 300.0, "Other"),
        ])
    });
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(2)
        .returning(|_| Some(label("com.example.ada", "Ada")));
    apps.expect_supplemental_windows()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(0.2_f32))
        .times(1)
        .returning(|_, _| {
            Ok(vec![supplemental(
                8,
                "AXStandardWindow",
                "Extra",
                50.0,
                40.0,
            )])
        });
    let args = Args {
        app: Some("ignored".to_owned()),
        pid: Some(42),
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(
        result,
        ListResult::success(vec![
            window_entry("com.example.ada", 42, 1, Some("Main")),
            window_entry("com.example.ada", 42, 8, Some("Extra")),
        ])
    );
}

#[test]
fn test_list_windows_absent_pid_and_app_lists_every_window() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps().times(0);
    apps.expect_supplemental_windows().times(0);
    apps.expect_windows().times(1).returning(|| {
        Ok(vec![
            window(1, 42, 0, 10.0, 10.0, "Ada"),
            window(2, 7, 0, 20.0, 20.0, "Bee"),
        ])
    });
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Some(label("com.example.ada", "Ada")));
    apps.expect_app_label()
        .with(mockall::predicate::eq(7))
        .times(1)
        .returning(|_| Some(label("com.example.bee", "Bee")));

    // Act
    let result = run(&apps, &Args::default());

    // Assert
    assert_eq!(
        result,
        ListResult::success(vec![
            window_entry("com.example.bee", 7, 2, Some("Bee")),
            window_entry("com.example.ada", 42, 1, Some("Ada")),
        ])
    );
}

#[test]
fn test_list_windows_app_filter_prefers_bundle_match_and_does_not_launch() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| {
            Ok(vec![
                AppEntry::new("Ada", "com.example.other", 11),
                AppEntry::new("Target", "com.example.target", 12),
            ])
        });
    apps.expect_launch_app().times(0);
    apps.expect_supplemental_windows().times(0);
    apps.expect_windows().times(1).returning(|| {
        Ok(vec![
            window(1, 11, 0, 10.0, 10.0, "Other"),
            window(2, 12, 0, 20.0, 20.0, "Target"),
        ])
    });
    apps.expect_app_label()
        .with(mockall::predicate::eq(12))
        .times(1)
        .returning(|_| Some(label("com.example.target", "Target")));
    let args = Args {
        app: Some("  com.example.target  ".to_owned()),
        pid: None,
    };

    // Act
    let result = run(&apps, &args);

    // Assert
    assert_eq!(
        result,
        ListResult::success(vec![window_entry(
            "com.example.target",
            12,
            2,
            Some("Target")
        )])
    );
}

#[test]
fn test_list_windows_app_filter_falls_back_to_localized_name() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Ada", "com.example.ada", 42)]));
    apps.expect_launch_app().times(0);
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(1, 42, 0, 10.0, 10.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Some(label("com.example.ada", "Ada")));
    apps.expect_supplemental_windows().times(0);

    // Act
    let result = run(
        &apps,
        &Args {
            app: Some("Ada".to_owned()),
            pid: None,
        },
    );

    // Assert
    assert_eq!(
        result,
        ListResult::success(vec![window_entry("com.example.ada", 42, 1, Some("Main"))])
    );
}

#[test]
fn test_list_windows_unresolved_app_launches_once_then_returns_no_target_app() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Ok(Vec::new()));
    apps.expect_launch_app()
        .with(
            mockall::predicate::eq("Ghost"),
            mockall::predicate::eq(Duration::from_secs(2)),
        )
        .times(1)
        .returning(|_, _| Ok(None));
    apps.expect_windows().times(0);

    // Act
    let result = run(
        &apps,
        &Args {
            app: Some(" Ghost ".to_owned()),
            pid: None,
        },
    );

    // Assert
    assert_eq!(result, ListResult::failure(ERROR_NO_TARGET_APP));
    assert_eq!(ERROR_NO_TARGET_APP, "no target app");
}

#[test]
fn test_list_windows_filters_layer_and_extents_stably_sorts_area_and_name_ties() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(1).returning(|| {
        Ok(vec![
            window(1, 42, 0, 100.0, 100.0, "zeta"),
            window(2, 42, 0, 50.0, 100.0, "beta"),
            window(3, 42, 0, 50.0, 100.0, "alpha"),
            window(4, 42, 1, 500.0, 500.0, "aux"),
            window(5, 42, 0, 1.0, 50.0, "unit-width"),
            window(6, 42, 0, 0.5, 50.0, "sub-width"),
            window(7, 42, 0, 100.0, 99.995, "  "),
            window(8, 42, 0, 50.0, 100.0, "alpha"),
            window(9, 99, 0, 500.0, 500.0, "gone"),
            window(10, 42, 0, 20.0, 20.0, ""),
        ])
    });
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(6)
        .returning(|_| Some(label("com.example.ada", "Ada")));
    apps.expect_app_label()
        .with(mockall::predicate::eq(99))
        .times(1)
        .returning(|_| None);
    apps.expect_supplemental_windows().times(0);

    // Act
    let result = run(&apps, &Args::default());

    // Assert
    assert_eq!(
        result,
        ListResult::success(vec![
            window_entry("com.example.ada", 42, 7, Some("  ")),
            window_entry("com.example.ada", 42, 1, Some("zeta")),
            window_entry("com.example.ada", 42, 3, Some("alpha")),
            window_entry("com.example.ada", 42, 8, Some("alpha")),
            window_entry("com.example.ada", 42, 2, Some("beta")),
            window_entry("com.example.ada", 42, 10, None),
        ])
    );
}

#[test]
fn test_list_windows_supplement_requires_standard_nonempty_nonduplicate_extents() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(2)
        .returning(|_| Some(label("com.example.ada", "Ada")));
    apps.expect_supplemental_windows()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(0.2_f32))
        .times(1)
        .returning(|_, _| {
            Ok(vec![
                supplemental(8, "AXStandardWindow", "Extra", 50.0, 40.0),
                supplemental(9, "AXFloatingWindow", "Floating", 50.0, 40.0),
                supplemental(10, "AXStandardWindow", "", 50.0, 40.0),
                supplemental(7, "AXStandardWindow", "Duplicate", 50.0, 40.0),
                supplemental(11, "AXStandardWindow", "Small", 1.0, 40.0),
                supplemental(0, "AXStandardWindow", "Zero", 50.0, 40.0),
            ])
        });

    // Act
    let result = run(
        &apps,
        &Args {
            app: None,
            pid: Some(42),
        },
    );

    // Assert
    assert_eq!(
        result,
        ListResult::success(vec![
            window_entry("com.example.ada", 42, 7, Some("Main")),
            window_entry("com.example.ada", 42, 8, Some("Extra")),
        ])
    );
}

#[test]
fn test_list_windows_platform_error_returns_failure_envelope() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Err(PlatformError::Unavailable));

    // Act
    let result = run(&apps, &Args::default());

    // Assert
    assert_eq!(result, ListResult::failure("platform service unavailable"));
}

#[test]
fn test_list_windows_result_into_value_keeps_error_null_on_success() {
    // Arrange
    let success = ListResult::success(vec![window_entry("com.example.ada", 42, 1, None)]);
    let failure = ListResult::failure("no target app");

    // Act
    let success_value = success.into_value();
    let failure_value = failure.into_value();

    // Assert
    assert_eq!(
        success_value,
        json!({
            "ok": true,
            "windows": [{
                "app": "com.example.ada",
                "pid": 42,
                "window_id": 1,
            }],
            "error": null,
        })
    );
    assert_eq!(
        failure_value,
        json!({
            "ok": false,
            "windows": [],
            "error": "no target app",
        })
    );
}

#[test]
fn test_list_windows_args_deserialize_ignores_extra_fields()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let value = serde_json::from_value::<Args>(json!({
        "app": "Ada",
        "pid": 42,
        "window_id": 7,
        "mode": "ax",
    }))?;

    // Act
    let args = value;

    // Assert
    assert_eq!(
        args,
        Args {
            app: Some("Ada".to_owned()),
            pid: Some(42),
        }
    );
    Ok(())
}

#[test]
fn test_list_windows_app_lookup_platform_error_returns_failure() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(true))
        .times(1)
        .returning(|_| Err(PlatformError::Unavailable));
    apps.expect_launch_app().times(0);

    // Act
    let result = run(
        &apps,
        &Args {
            app: Some("Ada".to_owned()),
            pid: None,
        },
    );

    // Assert
    assert_eq!(result, ListResult::failure("platform service unavailable"));
}

#[test]
fn test_list_windows_supplement_platform_error_returns_failure() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows()
        .times(1)
        .returning(|| Ok(vec![window(7, 42, 0, 100.0, 100.0, "Main")]));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Some(label("com.example.ada", "Ada")));
    apps.expect_supplemental_windows()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(0.2_f32))
        .times(1)
        .returning(|_, _| Err(PlatformError::Unavailable));

    // Act
    let result = run(
        &apps,
        &Args {
            app: None,
            pid: Some(42),
        },
    );

    // Assert
    assert_eq!(result, ListResult::failure("platform service unavailable"));
}

#[test]
fn test_list_windows_excludes_window_with_unit_height() {
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(1).returning(|| {
        Ok(vec![
            window(7, 42, 0, 100.0, 1.0, "short"),
            window(8, 42, 0, 100.0, 1.5, "tall"),
        ])
    });
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Some(label("com.example.ada", "Ada")));
    apps.expect_supplemental_windows().times(0);

    let result = run(&apps, &Args::default());

    assert_eq!(
        result,
        ListResult::success(vec![window_entry("com.example.ada", 42, 8, Some("tall"))])
    );
}

#[test]
fn test_list_windows_compare_windows_orders_area_and_title_ties() {
    let larger = window(1, 42, 0, 200.0, 100.0, "b");
    let smaller = window(2, 42, 0, 100.0, 100.0, "a");
    let untitled = window(3, 42, 0, 100.0, 100.0, "  ");
    let named = window(4, 42, 0, 100.0, 100.0, "alpha");

    assert_eq!(super::compare_windows(&larger, &smaller), Ordering::Less);
    assert_eq!(super::compare_windows(&smaller, &larger), Ordering::Greater);
    assert_eq!(super::compare_windows(&untitled, &named), Ordering::Less);
    assert_eq!(super::compare_windows(&named, &untitled), Ordering::Greater);
    assert_eq!(super::compare_windows(&smaller, &smaller), Ordering::Equal);
}

#[test]
fn test_list_windows_supplement_missing_app_label_returns_no_extras() {
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(1).returning(|| Ok(Vec::new()));
    apps.expect_supplemental_windows()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(0.2_f32))
        .times(1)
        .returning(|_, _| {
            Ok(vec![supplemental(
                8,
                "AXStandardWindow",
                "Extra",
                50.0,
                40.0,
            )])
        });
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| None);

    let result = run(
        &apps,
        &Args {
            app: None,
            pid: Some(42),
        },
    );

    assert_eq!(result, ListResult::success(Vec::new()));
}

#[test]
fn test_list_windows_supplement_duplicate_ids_keep_first_entry() {
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(1).returning(|| Ok(Vec::new()));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Some(label("com.example.ada", "Ada")));
    apps.expect_supplemental_windows()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(0.2_f32))
        .times(1)
        .returning(|_, _| {
            Ok(vec![
                supplemental(8, "AXStandardWindow", "First", 50.0, 40.0),
                supplemental(8, "AXStandardWindow", "Second", 50.0, 40.0),
            ])
        });

    let result = run(
        &apps,
        &Args {
            app: None,
            pid: Some(42),
        },
    );

    assert_eq!(
        result,
        ListResult::success(vec![window_entry("com.example.ada", 42, 8, Some("First"))])
    );
}

#[test]
fn test_list_windows_error_message_returns_exact_texts() {
    // Arrange / Act / Assert
    assert_eq!(
        ListWindowsError::InvalidArguments.message(),
        ERROR_INVALID_ARGS
    );
    assert_eq!(
        ListWindowsError::EmptyAppFilter.message(),
        ERROR_EMPTY_APP_FILTER
    );
    assert_eq!(ListWindowsError::NoTargetApp.message(), ERROR_NO_TARGET_APP);
    assert_eq!(
        ListWindowsError::Platform(PlatformError::TimedOut).message(),
        "platform call timed out"
    );
}

#[test]
fn test_list_windows_error_from_platform_error_wraps_variant() {
    // Arrange / Act
    let wrapped = ListWindowsError::from(PlatformError::Denied);

    // Assert
    assert_eq!(wrapped, ListWindowsError::Platform(PlatformError::Denied));
}

#[test]
fn test_list_windows_supplement_short_height_is_filtered() {
    // Arrange
    let mut apps = MockProcessAndWindows::new();
    apps.expect_windows().times(1).returning(|| Ok(Vec::new()));
    apps.expect_app_label()
        .with(mockall::predicate::eq(42))
        .times(1)
        .returning(|_| Some(label("com.example.ada", "Ada")));
    apps.expect_supplemental_windows()
        .with(mockall::predicate::eq(42), mockall::predicate::eq(0.2_f32))
        .times(1)
        .returning(|_, _| {
            Ok(vec![supplemental(
                8,
                "AXStandardWindow",
                "Short",
                50.0,
                1.0,
            )])
        });

    // Act
    let result = run(
        &apps,
        &Args {
            app: None,
            pid: Some(42),
        },
    );

    // Assert
    assert_eq!(result, ListResult::success(Vec::new()));
}

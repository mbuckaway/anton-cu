// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the `get_window_state` adapter, guard and error strings.

use std::cell::Cell;

use serde_json::{Map, json};

use crate::observation::snapshot::store::ObservedSnapshotStore;
use crate::test_platform::TestPlatform;
use crate::tools::get_app_state::{self, Mode, Result as GetAppStateResult, RunContext};

use super::{
    Args, ArgsError, CodecError, ERROR_ENCODE, ERROR_INVALID_ARGS, ERROR_REQUEST_REQUIRED,
    from_arguments, run, run_with_codec,
};

fn identity_args(args: &get_app_state::Args) -> Result<get_app_state::Args, CodecError> {
    Ok(args.clone())
}

#[test]
fn test_get_window_state_error_strings_are_byte_exact() {
    assert_eq!(
        ERROR_INVALID_ARGS,
        "invalid window observation arguments; screenshot_detail must be standard or high"
    );
    assert_eq!(ERROR_INVALID_ARGS.len(), 80);
    assert_eq!(
        ERROR_REQUEST_REQUIRED,
        "get_window_state must request include_text, include_screenshot, or both"
    );
    assert_eq!(ERROR_REQUEST_REQUIRED.len(), 71);
    assert_eq!(ERROR_ENCODE, "could not encode window state");
    assert_eq!(ERROR_ENCODE.len(), 29);
}

#[test]
fn test_get_window_state_from_arguments_rejects_bad_decode_with_80_byte_error() {
    // Arrange
    let arguments = Map::from_iter([("screenshot_detail".to_owned(), json!("bogus"))]);

    // Act
    let result = from_arguments(&arguments);

    // Assert
    assert_eq!(result, Err(ArgsError::InvalidArguments));
}

#[test]
fn test_get_window_state_guard_rejects_exactly_screenshot_false_and_text_not_true() {
    // Arrange
    let rejected = [(Some(false), None), (Some(false), Some(false))];
    let accepted = [
        (None, None),
        (None, Some(true)),
        (None, Some(false)),
        (Some(false), Some(true)),
        (Some(true), None),
        (Some(true), Some(false)),
        (Some(true), Some(true)),
    ];

    // Act
    let rejected_flags: Vec<bool> = rejected
        .iter()
        .map(|(screenshot, text)| {
            Args {
                include_screenshot: *screenshot,
                include_text: *text,
                ..Args::default()
            }
            .rejects()
        })
        .collect();
    let accepted_flags: Vec<bool> = accepted
        .iter()
        .map(|(screenshot, text)| {
            Args {
                include_screenshot: *screenshot,
                include_text: *text,
                ..Args::default()
            }
            .rejects()
        })
        .collect();

    // Assert
    assert_eq!(rejected_flags, vec![true, true]);
    assert_eq!(accepted_flags, vec![false; 7]);
}

#[test]
fn test_get_window_state_maps_flags_to_observation_mode_and_fields() {
    // Arrange
    let cases = [
        (None, None, Mode::Image),
        (Some(true), None, Mode::Image),
        (Some(true), Some(false), Mode::Image),
        (Some(true), Some(true), Mode::Full),
        (None, Some(true), Mode::Full),
        (Some(false), Some(true), Mode::Ax),
    ];

    // Act
    let modes: Vec<Mode> = cases
        .iter()
        .map(|(screenshot, text, _)| {
            Args {
                include_screenshot: *screenshot,
                include_text: *text,
                ..Args::default()
            }
            .to_observation_args()
            .mode
        })
        .collect();
    let expected: Vec<Mode> = cases.iter().map(|(_, _, mode)| *mode).collect();
    let args = Args {
        app: Some("com.example.ada".to_owned()),
        include_screenshot: Some(false),
        include_text: Some(true),
        pid: Some(42),
        rect: Some(super::Rect {
            x: 1.0,
            y: 2.0,
            width: 3.0,
            height: 4.0,
        }),
        window_id: Some(7),
        screenshot_detail: Some(super::ScreenshotDetail::High),
    };
    let converted = args.to_observation_args();

    // Assert
    assert_eq!(modes, expected);
    assert_eq!(
        (
            converted.app.as_deref(),
            converted.pid,
            converted.window_id,
            converted.rect.clone(),
            converted.screenshot_detail,
            converted.mode,
        ),
        (
            Some("com.example.ada"),
            Some(42),
            Some(7),
            Some(get_app_state::Rect {
                x: 1.0,
                y: 2.0,
                width: 3.0,
                height: 4.0,
            }),
            Some(get_app_state::ScreenshotDetail::High),
            Mode::Ax,
        )
    );
}

#[test]
fn test_get_window_state_gate_rejection_skips_the_codec_and_returns_71_byte_error() {
    // Arrange
    let platform = TestPlatform::new();
    let mut store = ObservedSnapshotStore::new();
    let called = Cell::new(false);
    let context = RunContext {
        apps: &platform,
        provider: &platform,
        permissions: &platform,
        clock: &platform,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        include_screenshot: Some(false),
        include_text: Some(false),
        ..Args::default()
    };

    // Act
    let result = run_with_codec(context, &args, |converted| {
        called.set(true);
        Ok(converted.clone())
    });

    // Assert
    assert_eq!(result, GetAppStateResult::failure(ERROR_REQUEST_REQUIRED));
    assert!(!called.get());
}

#[test]
fn test_get_window_state_codec_error_returns_29_byte_error() {
    // Arrange
    let platform = TestPlatform::new();
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &platform,
        provider: &platform,
        permissions: &platform,
        clock: &platform,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        pid: Some(42),
        include_screenshot: Some(false),
        include_text: Some(true),
        ..Args::default()
    };

    // Act
    let result = run_with_codec(context, &args, |_| Err(CodecError::Failed));

    // Assert
    assert_eq!(result, GetAppStateResult::failure(ERROR_ENCODE));
}

#[test]
fn test_get_window_state_adapter_delegates_and_returns_the_get_app_state_result() {
    // Arrange
    let platform = TestPlatform::new();
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &platform,
        provider: &platform,
        permissions: &platform,
        clock: &platform,
        store: &mut store,
        capture: None,
    };
    let args = Args {
        pid: Some(42),
        window_id: Some(7),
        include_screenshot: Some(false),
        include_text: Some(true),
        ..Args::default()
    };

    // Act
    let result = run(context, &args);

    // Assert
    assert!(result.ok);
    assert_eq!(result.pid, 42);
    assert_eq!(result.app_bundle, "com.example.app");
    assert_eq!(result.node_count, 1);
    assert_eq!(
        result.snapshot_id.as_deref().map(crate::uds::is_uuid),
        Some(true)
    );
    assert!(result.tree_text.starts_with("# com.example.app App State"));
}

#[test]
fn test_get_window_state_codec_error_debug_and_display_cover_both_impls() {
    let error = super::CodecError::Failed;

    assert_eq!(format!("{error:?}"), "CodecError::Failed");
    assert_eq!(error.to_string(), super::ERROR_ENCODE);
}

#[test]
fn test_get_window_state_rejecting_args_short_circuits_before_the_engine() {
    let platform = TestPlatform::new();
    let args = Args {
        include_screenshot: Some(false),
        include_text: None,
        ..Args::default()
    };
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &platform,
        provider: &platform,
        permissions: &platform,
        clock: &platform,
        store: &mut store,
        capture: None,
    };
    let direct = run(context, &args);
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &platform,
        provider: &platform,
        permissions: &platform,
        clock: &platform,
        store: &mut store,
        capture: None,
    };
    let coded = run_with_codec(context, &args, |_| {
        Ok(crate::tools::get_app_state::Args::default())
    });

    assert_eq!(
        direct,
        GetAppStateResult::failure(super::ERROR_REQUEST_REQUIRED)
    );
    assert_eq!(
        coded,
        GetAppStateResult::failure(super::ERROR_REQUEST_REQUIRED)
    );
}

#[test]
fn test_get_window_state_run_with_codec_covers_reject_and_identity_paths() {
    let platform = TestPlatform::new();
    let reject_args = Args {
        include_screenshot: Some(false),
        include_text: None,
        ..Args::default()
    };
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &platform,
        provider: &platform,
        permissions: &platform,
        clock: &platform,
        store: &mut store,
        capture: None,
    };
    let rejected = run_with_codec(context, &reject_args, identity_args);
    assert_eq!(
        rejected,
        GetAppStateResult::failure(super::ERROR_REQUEST_REQUIRED)
    );

    let args = Args {
        pid: Some(42),
        include_text: Some(true),
        ..Args::default()
    };
    let mut store = ObservedSnapshotStore::new();
    let context = RunContext {
        apps: &platform,
        provider: &platform,
        permissions: &platform,
        clock: &platform,
        store: &mut store,
        capture: None,
    };
    let ok = run_with_codec(context, &args, identity_args);
    assert!(ok.ok);
}

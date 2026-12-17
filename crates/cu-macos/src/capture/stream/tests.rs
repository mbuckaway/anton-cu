// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for stream configuration sizing and flags.

use cu_core::observation::snapshot::Bounds;
use cu_core::screenshot::{CaptureError, CaptureMode};

use super::{configure_stream, scaled_dimension};
use crate::capture::mode::mode_order;

fn rect(x: f64, y: f64, width: f64, height: f64) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

fn is_geometry_error<T>(result: Result<T, CaptureError>) -> bool {
    matches!(result, Err(CaptureError::Message(message)) if message == "invalid capture geometry")
}

#[test]
fn test_stream_scaled_dimension_rejects_every_invalid_input_branch() {
    assert!(is_geometry_error(scaled_dimension(f64::NAN, 10.0)));
    assert!(is_geometry_error(scaled_dimension(1.0, f64::INFINITY)));
    assert!(is_geometry_error(scaled_dimension(0.0, 10.0)));
    assert!(is_geometry_error(scaled_dimension(-1.0, 10.0)));
    assert!(is_geometry_error(scaled_dimension(1.0, 0.0)));
    assert!(is_geometry_error(scaled_dimension(1.0, -2.0)));
    assert!(is_geometry_error(scaled_dimension(0.5, 1.0)));
    assert!(is_geometry_error(scaled_dimension(f64::MAX, 10.0)));
    assert!(is_geometry_error(scaled_dimension(2.0, 3_000_000_000.0)));
    assert_eq!(scaled_dimension(1.0, 10.5), Ok(10));
    assert_eq!(scaled_dimension(2.0, 3.5), Ok(7));
}

#[test]
fn test_stream_configure_rejects_invalid_rect_and_subregion_branches() {
    let valid = rect(0.0, 0.0, 10.0, 10.0);
    for result in [
        configure_stream(CaptureMode::Display, 1.0, rect(0.0, 0.0, 0.5, 10.0), None),
        configure_stream(CaptureMode::Display, 1.0, rect(0.0, 0.0, 10.0, 0.5), None),
        configure_stream(
            CaptureMode::Display,
            1.0,
            valid,
            Some(rect(0.0, 0.0, 0.5, 5.0)),
        ),
        configure_stream(
            CaptureMode::Display,
            1.0,
            valid,
            Some(rect(0.0, 0.0, 5.0, 0.5)),
        ),
    ] {
        assert!(
            matches!(result, Err(CaptureError::Message(message)) if message.contains("intersects no display"))
        );
    }
}

#[test]
fn test_stream_configure_flags_and_subregion_for_all_modes() {
    for mode in mode_order() {
        let config = configure_stream(mode, 2.0, rect(1.0, 2.0, 10.5, 20.5), None)
            .expect("valid stream config");
        assert_eq!((config.width, config.height), (21, 41));
        assert!(!config.shows_cursor);
        assert_eq!(config.source_rect, None);
        let single_window = matches!(
            mode,
            CaptureMode::WindowById
                | CaptureMode::AppByPid
                | CaptureMode::WindowByIdIgnoringShadows
        );
        assert_eq!(config.ignore_shadows_single_window, single_window);
        assert_eq!(
            config.ignore_shadows_display,
            mode == CaptureMode::WindowByIdIgnoringShadows
        );
    }
    let subregion = rect(5.0, 5.0, 4.0, 6.0);
    let sub = configure_stream(
        CaptureMode::Subregion,
        2.0,
        rect(0.0, 0.0, 10.0, 10.0),
        Some(subregion),
    )
    .expect("subregion config");
    assert_eq!((sub.width, sub.height), (8, 12));
    assert_eq!(sub.source_rect, Some(subregion));
}

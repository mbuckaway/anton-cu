// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for capture geometry validation and crop errors.

use cu_core::observation::snapshot::Bounds;
use cu_core::screenshot::CaptureError;

use super::{
    CROP_MISS_MESSAGE, crop_miss_error, crop_window_image, display_local_rect, intersect_display,
    intersection,
};

fn rect(x: f64, y: f64, width: f64, height: f64) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn test_geometry_intersection_handles_non_finite_and_sub_one_rects() {
    let display = rect(0.0, 0.0, 80.0, 60.0);
    assert_eq!(
        intersection(rect(-10.0, -10.0, 50.0, 50.0), display),
        Some(rect(0.0, 0.0, 40.0, 40.0))
    );
    assert_eq!(intersection(rect(10.0, 10.0, 0.5, 5.0), display), None);
    assert_eq!(intersection(rect(10.0, 10.0, 5.0, 0.5), display), None);
    let nan = f64::NAN;
    assert_eq!(
        intersection(rect(nan, nan, nan, nan), rect(nan, nan, nan, nan)),
        None
    );
    assert_eq!(
        intersection(rect(f64::INFINITY, 0.0, 0.0, 10.0), display),
        None
    );
    assert_eq!(
        intersection(rect(0.0, f64::INFINITY, 10.0, 0.0), display),
        None
    );
    let bad_rects = [
        rect(nan, 0.0, 10.0, 10.0),
        rect(0.0, nan, 10.0, 10.0),
        rect(0.0, 0.0, nan, 10.0),
        rect(0.0, 0.0, 10.0, nan),
        rect(f64::INFINITY, 0.0, 10.0, 10.0),
        rect(0.0, f64::NEG_INFINITY, 10.0, 10.0),
        rect(0.0, 0.0, f64::INFINITY, 10.0),
        rect(0.0, 0.0, 10.0, f64::NEG_INFINITY),
    ];
    for bad in bad_rects {
        assert_eq!(intersection(bad, display), None, "bad region {bad:?}");
        assert_eq!(intersection(display, bad), None, "bad display {bad:?}");
    }
    assert_eq!(
        intersection(rect(10.0, 10.0, 1.0, 1.0), display),
        Some(rect(10.0, 10.0, 1.0, 1.0))
    );
}

#[test]
fn test_geometry_display_local_rect_offsets_and_errors() {
    let display = rect(5.0, 5.0, 1440.0, 900.0);
    assert_eq!(
        display_local_rect(rect(10.0, 20.0, 100.0, 50.0), display),
        Ok(rect(5.0, 15.0, 100.0, 50.0))
    );
    let error =
        display_local_rect(rect(-100.0, 0.5, 50.0, 50.0), display).expect_err("empty intersection");
    assert!(matches!(error, CaptureError::Message(_)));
    assert!(error.to_string().contains("intersects no display"));
    assert_eq!(
        intersect_display(rect(-100.0, 0.5, 50.0, 50.0), display),
        Err(error)
    );
}

#[test]
fn test_geometry_crop_window_image_boundaries() {
    let window = rect(0.0, 0.0, 100.0, 80.0);
    assert_eq!(
        crop_window_image(window, rect(10.0, 10.0, 20.0, 20.0)),
        Ok((rect(10.0, 10.0, 20.0, 20.0), rect(10.0, 10.0, 20.0, 20.0)))
    );
    assert_eq!(
        crop_window_image(window, rect(0.0, 0.0, 100.0, 80.0)),
        Ok((window, window))
    );
    for bad in [
        rect(0.0, 0.0, 0.5, 10.0),
        rect(0.0, 0.0, 10.0, 0.5),
        rect(-1.0, 0.0, 10.0, 10.0),
        rect(0.0, -1.0, 10.0, 10.0),
        rect(90.0, 10.0, 20.0, 20.0),
        rect(0.0, 70.0, 20.0, 20.0),
        rect(f64::NAN, 0.0, 10.0, 10.0),
        rect(0.0, f64::NAN, 10.0, 10.0),
        rect(0.0, 0.0, f64::NAN, 10.0),
        rect(0.0, 0.0, 10.0, f64::NAN),
        rect(f64::INFINITY, 0.0, 10.0, 10.0),
        rect(0.0, 0.0, f64::INFINITY, 10.0),
    ] {
        assert_eq!(crop_window_image(window, bad), Err(crop_miss_error()));
    }
    assert_eq!(
        crop_window_image(rect(0.0, 0.0, f64::NAN, 80.0), rect(0.0, 0.0, 10.0, 10.0)),
        Err(crop_miss_error())
    );
    assert_eq!(
        crop_miss_error(),
        CaptureError::Crop(CROP_MISS_MESSAGE.to_owned())
    );
}

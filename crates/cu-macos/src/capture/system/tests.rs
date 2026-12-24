// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for capture planning and post-processing (TCC-free).

use std::cell::{Cell, RefCell};

use cu_core::platform::WindowBounds;
use cu_core::screenshot::{CaptureMode, ScreenshotDetail};

use super::*;
use crate::capture::geometry::CROP_MISS_MESSAGE;
use crate::capture::query::{
    DisplayGeometry, GeometryValidatedCache, ShareableContentGeometry, WindowGeometry,
};
use crate::ffi::{CapturedPixels, RawCgWindowInfo};

fn rect(x: f64, y: f64, width: f64, height: f64) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

fn window(window_id: u32, pid: i32, bundle: &str, frame: Bounds) -> ShareableWindow {
    ShareableWindow {
        window_id,
        pid,
        bundle_id: Some(bundle.to_owned()),
        frame,
    }
}

fn sample_content() -> ShareableContent {
    ShareableContent {
        windows: vec![
            window(7, 42, "com.example.app", rect(100.0, 50.0, 800.0, 600.0)),
            window(8, 42, "com.example.app", rect(20.0, 30.0, 200.0, 100.0)),
        ],
        displays: vec![ShareableDisplay {
            display_id: 1,
            frame: rect(0.0, 0.0, 1440.0, 900.0),
            backing_scale: 2.0,
        }],
    }
}

fn request(mode: CaptureMode) -> ScreenshotRequest {
    ScreenshotRequest {
        mode,
        detail: ScreenshotDetail::Standard,
        ..ScreenshotRequest::default()
    }
}

fn pixels(width: u32, height: u32, value: u8) -> Vec<u8> {
    vec![value; width as usize * height as usize * 4]
}

fn fake_encode(
    data: &[u8],
    width: u32,
    height: u32,
    target_w: u32,
    target_h: u32,
    quality: f64,
) -> Result<Vec<u8>, CaptureError> {
    let _ = (data, width, height, target_w, target_h, quality);
    Ok(vec![0xFF, 0xD8, 0xFF])
}

#[test]
fn test_plan_capture_window_by_id_selects_window_and_filters() {
    let content = sample_content();
    let mut req = request(CaptureMode::WindowById);
    req.window_id = Some(7);
    req.crop_to_rect = Some(rect(10.0, 20.0, 100.0, 50.0));

    let plan = plan_capture(&req, &content).expect("window plan");

    assert_eq!(plan.filter, FilterSpec::Window { index: 0 });
    assert_eq!(plan.display_frame, rect(0.0, 0.0, 1440.0, 900.0));
    assert_eq!(plan.capture_origin, (100.0, 50.0));
    assert_eq!(plan.backing_scale, 2.0);
    assert_eq!(
        (plan.configuration.width, plan.configuration.height),
        (1600, 1200)
    );
    assert!(!plan.configuration.shows_cursor);
    assert!(plan.configuration.ignore_shadows_single_window);
    assert!(!plan.configuration.ignore_shadows_display);
    assert_eq!(plan.window_bounds, Some(rect(0.0, 0.0, 800.0, 600.0)));
    assert_eq!(plan.crop_to_rect, Some(rect(10.0, 20.0, 100.0, 50.0)));
}

#[test]
fn test_plan_capture_window_by_id_missing_returns_message() {
    let content = sample_content();
    let mut req = request(CaptureMode::WindowById);
    req.window_id = Some(99);

    assert_eq!(
        plan_capture(&req, &content),
        Err(CaptureError::Message("window 99 not found".to_owned()))
    );
}

#[test]
fn test_plan_capture_window_by_id_without_id_uses_zero() {
    let content = sample_content();
    let req = request(CaptureMode::WindowById);

    assert_eq!(
        plan_capture(&req, &content),
        Err(CaptureError::Message("window 0 not found".to_owned()))
    );
}

#[test]
fn test_plan_capture_app_by_pid_uses_window_filter_and_window_sized_configuration() {
    let content = sample_content();
    let mut req = request(CaptureMode::AppByPid);
    req.pid = 42;

    let plan = plan_capture(&req, &content).expect("app plan");

    assert_eq!(plan.filter, FilterSpec::Window { index: 0 });
    assert_eq!(
        (plan.configuration.width, plan.configuration.height),
        (1600, 1200)
    );
    assert_eq!(plan.configuration.source_rect, None);
    assert_eq!(plan.capture_origin, (100.0, 50.0));
    assert_eq!(plan.window_bounds, Some(rect(0.0, 0.0, 800.0, 600.0)));
}

#[test]
fn test_window_plan_with_included_windows_selects_display_filter() {
    let content = sample_content();
    let req = request(CaptureMode::AppByPid);

    let plan = window_plan(&req, &content, 0, Some(vec![0])).expect("included plan");

    assert_eq!(
        plan.filter,
        FilterSpec::DisplayIncluding {
            display: 0,
            windows: vec![0],
        }
    );
}

#[test]
fn test_plan_capture_app_by_pid_missing_returns_message() {
    let content = sample_content();
    let mut req = request(CaptureMode::AppByPid);
    req.pid = 9;

    assert_eq!(
        plan_capture(&req, &content),
        Err(CaptureError::Message("no app for pid 9".to_owned()))
    );
}

#[test]
fn test_plan_capture_ignoring_shadows_sets_display_flag() {
    let content = sample_content();
    let mut req = request(CaptureMode::WindowByIdIgnoringShadows);
    req.window_id = Some(7);

    let plan = plan_capture(&req, &content).expect("ignoring shadows plan");

    assert_eq!(plan.filter, FilterSpec::Window { index: 0 });
    assert!(plan.configuration.ignore_shadows_single_window);
    assert!(plan.configuration.ignore_shadows_display);
}

#[test]
fn test_plan_capture_ignoring_shadows_missing_window_returns_panel_proxy_message() {
    let content = sample_content();
    let mut req = request(CaptureMode::WindowByIdIgnoringShadows);
    req.window_id = Some(404);

    assert_eq!(
        plan_capture(&req, &content),
        Err(CaptureError::Message(
            "panel proxy window 404 not found".to_owned()
        ))
    );
}

#[test]
fn test_plan_capture_display_uses_full_display_excluding_filter() {
    let content = sample_content();
    let req = request(CaptureMode::Display);

    let plan = plan_capture(&req, &content).expect("display plan");

    assert_eq!(
        plan.filter,
        FilterSpec::DisplayExcluding {
            display: 0,
            excluded: Vec::new(),
        }
    );
    assert_eq!(
        (plan.configuration.width, plan.configuration.height),
        (2880, 1800)
    );
    assert_eq!(plan.configuration.source_rect, None);
    assert_eq!(plan.display_frame, rect(0.0, 0.0, 1440.0, 900.0));
    assert_eq!(plan.capture_origin, (0.0, 0.0));
    assert_eq!(plan.window_bounds, None);
    assert_eq!(plan.crop_to_rect, None);
}

#[test]
fn test_plan_capture_subregion_offsets_display_local_rect() {
    let content = sample_content();
    let mut req = request(CaptureMode::Subregion);
    req.subregion = Some(rect(100.0, 50.0, 200.0, 100.0));

    let plan = plan_capture(&req, &content).expect("subregion plan");

    assert_eq!(
        plan.configuration.source_rect,
        Some(rect(100.0, 50.0, 200.0, 100.0))
    );
    assert_eq!(
        (plan.configuration.width, plan.configuration.height),
        (400, 200)
    );
    assert_eq!(plan.capture_origin, (100.0, 50.0));
    assert_eq!(plan.window_bounds, None);
    assert_eq!(plan.crop_to_rect, None);
}

#[test]
fn test_plan_capture_subregion_selects_max_overlap_display() {
    let mut content = sample_content();
    content.displays.push(ShareableDisplay {
        display_id: 2,
        frame: rect(1440.0, 0.0, 1920.0, 1080.0),
        backing_scale: 1.0,
    });
    let mut req = request(CaptureMode::Subregion);
    req.subregion = Some(rect(1500.0, 100.0, 100.0, 100.0));

    let plan = plan_capture(&req, &content).expect("second display plan");

    assert_eq!(
        plan.filter,
        FilterSpec::DisplayExcluding {
            display: 1,
            excluded: Vec::new(),
        }
    );
    assert_eq!(
        plan.configuration.source_rect,
        Some(rect(60.0, 100.0, 100.0, 100.0))
    );
    assert_eq!(
        (plan.configuration.width, plan.configuration.height),
        (100, 100)
    );
    assert_eq!(plan.capture_origin, (1500.0, 100.0));
}

#[test]
fn test_plan_capture_subregion_without_rect_uses_full_display() {
    let content = sample_content();
    let req = request(CaptureMode::Subregion);

    let plan = plan_capture(&req, &content).expect("full subregion plan");

    assert_eq!(plan.configuration.source_rect, None);
    assert_eq!(
        (plan.configuration.width, plan.configuration.height),
        (2880, 1800)
    );
}

#[test]
fn test_plan_capture_subregion_off_display_returns_geometry_message() {
    let content = sample_content();
    let mut req = request(CaptureMode::Subregion);
    req.subregion = Some(rect(5000.0, 0.0, 10.0, 10.0));

    let error = plan_capture(&req, &content).expect_err("off-display subregion");

    assert!(matches!(error, CaptureError::Message(_)));
    let message = error.to_string();
    assert!(message.starts_with("region "));
    assert!(message.ends_with(" intersects no display"));
}

#[test]
fn test_plan_capture_subregion_sub_one_point_width_returns_intersects_no_display() {
    // capture() calls plan_capture(...)? before content.capture_image(...); the
    // `?` short-circuits here, so a sub-1x1 request never reaches capture_image.
    let content = sample_content();
    let mut req = request(CaptureMode::Subregion);
    req.subregion = Some(rect(10.0, 10.0, 0.5, 5.0));

    assert_eq!(
        plan_capture(&req, &content),
        Err(CaptureError::Message(
            "region {{10, 10}, {0.5, 5}} intersects no display".to_owned()
        ))
    );
}

#[test]
fn test_plan_capture_subregion_sub_one_point_height_returns_intersects_no_display() {
    // capture() calls plan_capture(...)? before content.capture_image(...); the
    // `?` short-circuits here, so a sub-1x1 request never reaches capture_image.
    let content = sample_content();
    let mut req = request(CaptureMode::Subregion);
    req.subregion = Some(rect(10.0, 10.0, 5.0, 0.5));

    assert_eq!(
        plan_capture(&req, &content),
        Err(CaptureError::Message(
            "region {{10, 10}, {5, 0.5}} intersects no display".to_owned()
        ))
    );
}

#[test]
fn test_plan_capture_empty_displays_returns_no_display() {
    let mut content = sample_content();
    content.displays.clear();

    assert_eq!(
        plan_capture(&request(CaptureMode::Display), &content),
        Err(CaptureError::Message("no display".to_owned()))
    );
    let mut window_req = request(CaptureMode::WindowById);
    window_req.window_id = Some(7);
    assert_eq!(
        plan_capture(&window_req, &content),
        Err(CaptureError::Message("no display".to_owned()))
    );
}

#[test]
fn test_plan_capture_helpers_reject_invalid_indices() {
    let content = sample_content();

    assert_eq!(
        window_at(&content, 99).expect_err("missing window index"),
        CaptureError::Message("window not found".to_owned())
    );
    assert_eq!(
        display_at(&[], 0).expect_err("missing display index"),
        CaptureError::Message("no display".to_owned())
    );
    assert_eq!(
        image_local_pixels(rect(110.0, 60.0, 10.0, 5.0), (100.0, 50.0), 2.0),
        rect(20.0, 20.0, 20.0, 10.0)
    );
}

fn single_window_content(bundle: &str, scale: f64) -> ShareableContent {
    ShareableContent {
        windows: vec![
            window(7, 42, "com.example.app", rect(0.0, 0.0, 20.0, 10.0)),
            window(9, 10, bundle, rect(2.0, 2.0, 4.0, 2.0)),
        ],
        displays: vec![ShareableDisplay {
            display_id: 1,
            frame: rect(0.0, 0.0, 20.0, 10.0),
            backing_scale: scale,
        }],
    }
}

fn window_request() -> ScreenshotRequest {
    let mut req = request(CaptureMode::WindowById);
    req.window_id = Some(7);
    req
}

#[test]
fn test_process_capture_masks_auth_window_before_encode() {
    let content = single_window_content("com.apple.SecurityAgent", 1.0);
    let plan = plan_capture(&window_request(), &content).expect("plan");
    let captured = CapturedPixels {
        width: 20,
        height: 10,
        pixels: pixels(20, 10, 200),
    };
    let seen = RefCell::new(Vec::new());
    let result = process_capture(captured, &content, &plan, |data, _w, _h, _tw, _th, _q| {
        seen.borrow_mut().extend_from_slice(data);
        Ok(vec![0xFF, 0xD8, 0xFF])
    })
    .expect("capture result");

    let encoded = seen.into_inner();
    assert_eq!(encoded.len(), 20 * 10 * 4);
    assert_eq!(encoded[(2 * 20 + 2) * 4], 0, "auth window region blanked");
    assert_eq!(encoded[(5 * 20 + 5) * 4], 200, "non-auth region unchanged");
    assert_eq!(result.image_data, vec![0xFF, 0xD8, 0xFF]);
    assert_eq!((result.pixel_width, result.pixel_height), (20, 10));
    assert_eq!(result.sampled_rect_in_window, None);
    assert!(!result.is_blank);
    assert_eq!(result.frame_readiness_failure, None);
}

#[test]
fn test_process_capture_does_not_mask_other_bundles() {
    let content = single_window_content("com.example.other", 1.0);
    let plan = plan_capture(&window_request(), &content).expect("plan");
    let captured = CapturedPixels {
        width: 20,
        height: 10,
        pixels: pixels(20, 10, 100),
    };
    let seen = RefCell::new(Vec::new());
    let result = process_capture(captured, &content, &plan, |data, _w, _h, _tw, _th, _q| {
        seen.borrow_mut().extend_from_slice(data);
        fake_encode(data, 1, 1, 1, 1, 0.0)
    })
    .expect("capture result");

    assert!(seen.into_inner().iter().all(|byte| *byte == 100));
    assert!(result.is_blank);
}

#[test]
fn test_process_capture_crops_and_reports_sampled_rect() {
    let content = single_window_content("com.example.other", 1.0);
    let mut req = window_request();
    req.crop_to_rect = Some(rect(2.0, 2.0, 4.0, 3.0));
    let plan = plan_capture(&req, &content).expect("plan");
    let captured = CapturedPixels {
        width: 20,
        height: 10,
        pixels: pixels(20, 10, 200),
    };
    let seen = RefCell::new((0_u32, 0_u32, 0_usize));
    let result = process_capture(
        captured,
        &content,
        &plan,
        |data, width, height, _tw, _th, _q| {
            *seen.borrow_mut() = (width, height, data.len());
            fake_encode(data, width, height, width, height, 0.8)
        },
    )
    .expect("capture result");

    assert_eq!(*seen.borrow(), (4, 3, 4 * 3 * 4));
    assert_eq!(
        result.sampled_rect_in_window,
        Some(rect(2.0, 2.0, 4.0, 3.0))
    );
    assert_eq!((result.pixel_width, result.pixel_height), (4, 3));
}

#[test]
fn test_process_capture_crop_miss_returns_case_one() {
    let content = single_window_content("com.example.other", 1.0);
    let mut req = window_request();
    req.crop_to_rect = Some(rect(90.0, 10.0, 20.0, 20.0));
    let plan = plan_capture(&req, &content).expect("plan");
    let captured = CapturedPixels {
        width: 20,
        height: 10,
        pixels: pixels(20, 10, 200),
    };
    let called = std::cell::Cell::new(false);

    let result = process_capture(captured, &content, &plan, |_d, _w, _h, _tw, _th, _q| {
        called.set(true);
        Ok(Vec::new())
    });

    assert_eq!(
        result,
        Err(CaptureError::Crop(CROP_MISS_MESSAGE.to_owned()))
    );
    assert!(!called.get());
}

#[test]
fn test_process_capture_scale_two_masks_in_pixel_space() {
    let mut content = single_window_content("com.apple.LocalAuthentication.UIAgent", 2.0);
    content.windows[0].frame = rect(100.0, 50.0, 40.0, 20.0);
    content.windows[1].frame = rect(110.0, 60.0, 10.0, 10.0);
    content.displays[0].frame = rect(0.0, 0.0, 200.0, 100.0);
    let plan = plan_capture(&window_request(), &content).expect("plan");
    let captured = CapturedPixels {
        width: 80,
        height: 40,
        pixels: pixels(80, 40, 200),
    };
    let seen = RefCell::new(Vec::new());
    let _result = process_capture(captured, &content, &plan, |data, _w, _h, _tw, _th, _q| {
        seen.borrow_mut().extend_from_slice(data);
        fake_encode(data, 80, 40, 80, 40, 0.8)
    })
    .expect("capture result");

    let encoded = seen.into_inner();
    assert_eq!(encoded[(20 * 80 + 20) * 4], 0);
    assert_eq!(encoded[0], 200);
    assert_eq!(
        (plan.configuration.width, plan.configuration.height),
        (80, 40)
    );
}

#[test]
fn test_process_capture_applies_dual_cap_dimensions() {
    let content = sample_content();
    let mut req = request(CaptureMode::Display);
    req.detail = ScreenshotDetail::High;
    let plan = plan_capture(&req, &content).expect("plan");
    let captured = CapturedPixels {
        width: 2049,
        height: 1,
        pixels: pixels(2049, 1, 128),
    };
    let seen = RefCell::new((0_u32, 0_u32));
    let result = process_capture(
        captured,
        &content,
        &plan,
        |data, width, height, tw, th, quality| {
            *seen.borrow_mut() = (tw, th);
            assert_eq!((width, height), (2049, 1));
            assert_eq!(quality, 0.8);
            fake_encode(data, width, height, tw, th, quality)
        },
    )
    .expect("capture result");

    assert_eq!(*seen.borrow(), (2048, 1));
    assert_eq!((result.pixel_width, result.pixel_height), (2048, 1));
}

#[test]
fn test_process_capture_quality_ladder_retries() {
    let content = sample_content();
    let plan = plan_capture(&request(CaptureMode::Display), &content).expect("plan");
    let captured = CapturedPixels {
        width: 2,
        height: 2,
        pixels: pixels(2, 2, 128),
    };
    let qualities = RefCell::new(Vec::new());
    let result = process_capture(captured, &content, &plan, |_, _, _, _, _, quality| {
        qualities.borrow_mut().push(quality);
        if quality > 0.25 {
            Ok(vec![0_u8; encode::JPEG_SIZE_BUDGET_BYTES + 1])
        } else {
            Ok(vec![0xFF, 0xD8, 0xFF])
        }
    })
    .expect("capture result");

    assert_eq!(qualities.into_inner(), vec![0.8, 0.6, 0.4, 0.2]);
    assert_eq!(result.image_data, vec![0xFF, 0xD8, 0xFF]);
}

#[test]
fn test_process_capture_encode_failure_propagates() {
    let content = sample_content();
    let plan = plan_capture(&request(CaptureMode::Display), &content).expect("plan");
    let captured = CapturedPixels {
        width: 2,
        height: 2,
        pixels: pixels(2, 2, 128),
    };

    let result = process_capture(captured, &content, &plan, |_d, _w, _h, _tw, _th, _q| {
        Err(CaptureError::Message("encode failed".to_owned()))
    });

    assert_eq!(
        result,
        Err(CaptureError::Message("encode failed".to_owned()))
    );
}

#[test]
fn test_process_capture_short_pixel_buffer_is_not_cropped() {
    let content = sample_content();
    let mut req = request(CaptureMode::WindowById);
    req.window_id = Some(7);
    req.crop_to_rect = Some(rect(0.0, 0.0, 2.0, 2.0));
    let plan = plan_capture(&req, &content).expect("plan");
    let captured = CapturedPixels {
        width: 20,
        height: 10,
        pixels: Vec::new(),
    };
    let seen = RefCell::new(0_usize);
    let _result = process_capture(captured, &content, &plan, |data, _w, _h, _tw, _th, _q| {
        *seen.borrow_mut() = data.len();
        Ok(vec![1])
    })
    .expect("capture result");

    assert_eq!(*seen.borrow(), 0);
}

#[test]
fn test_process_capture_anchor_for_plan_maps_window_frame_and_image() {
    // Arrange
    let content = sample_content();
    let mut req = request(CaptureMode::WindowById);
    req.window_id = Some(7);
    let plan = plan_capture(&req, &content).expect("window plan");
    let result = CaptureResult {
        image_data: Vec::new(),
        pixel_width: 800,
        pixel_height: 600,
        sampled_rect_in_window: None,
        is_blank: false,
        frame_readiness_failure: None,
    };

    // Act
    let anchor = capture_anchor_for_plan(&content, &plan, &result);

    // Assert
    assert_eq!(
        anchor,
        Some(CaptureAnchor {
            pid: 42,
            window_id: 7,
            frame: WindowBounds {
                x: 100.0,
                y: 50.0,
                width: 800.0,
                height: 600.0,
            },
            image: [800.0, 600.0],
        })
    );
}

#[test]
fn test_process_capture_anchor_for_plan_skips_display_and_missing_window() {
    // Arrange
    let content = sample_content();
    let display_plan =
        plan_capture(&request(CaptureMode::Display), &content).expect("display plan");
    let mut window_req = request(CaptureMode::WindowById);
    window_req.window_id = Some(7);
    let mut missing_plan = plan_capture(&window_req, &content).expect("window plan");
    missing_plan.filter = FilterSpec::Window { index: 99 };
    let result = CaptureResult {
        image_data: Vec::new(),
        pixel_width: 800,
        pixel_height: 600,
        sampled_rect_in_window: None,
        is_blank: false,
        frame_readiness_failure: None,
    };

    // Act
    let display_anchor = capture_anchor_for_plan(&content, &display_plan, &result);
    let missing_anchor = capture_anchor_for_plan(&content, &missing_plan, &result);

    // Assert
    assert_eq!(display_anchor, None);
    assert_eq!(missing_anchor, None);
}

#[test]
fn test_process_record_capture_anchor_records_window_plan_and_skips_display() {
    // Arrange
    let pid = 424_243;
    let content = ShareableContent {
        windows: vec![window(
            7,
            pid,
            "com.example.app",
            rect(100.0, 50.0, 800.0, 600.0),
        )],
        displays: vec![ShareableDisplay {
            display_id: 1,
            frame: rect(0.0, 0.0, 1440.0, 900.0),
            backing_scale: 2.0,
        }],
    };
    let mut window_req = request(CaptureMode::WindowById);
    window_req.window_id = Some(7);
    let window_plan = plan_capture(&window_req, &content).expect("window plan");
    let display_plan =
        plan_capture(&request(CaptureMode::Display), &content).expect("display plan");
    let result = CaptureResult {
        image_data: Vec::new(),
        pixel_width: 800,
        pixel_height: 600,
        sampled_rect_in_window: None,
        is_blank: false,
        frame_readiness_failure: None,
    };

    // Act
    record_capture_anchor(&content, &window_plan, &result);
    record_capture_anchor(&content, &display_plan, &result);
    let recorded = crate::input::drag_paths_deliver::screenshot_anchor_record(pid, Some(7));
    crate::input::drag_paths_deliver::clear_screenshot_anchor(pid, Some(7));

    // Assert
    assert!(matches!(
        recorded,
        Some(record)
            if record.frame
                == WindowBounds {
                    x: 100.0,
                    y: 50.0,
                    width: 800.0,
                    height: 600.0,
                }
                && record.image == [800.0, 600.0]
    ));
}

fn sample_geometry(width: f64) -> ShareableContentGeometry {
    ShareableContentGeometry::new(
        vec![WindowGeometry {
            window_id: 7,
            frame: rect(0.0, 0.0, width, 80.0),
        }],
        vec![DisplayGeometry {
            display_id: 1,
            frame: rect(0.0, 0.0, 1440.0, 900.0),
        }],
    )
}

fn raw_window(window_number: Option<i64>, bounds: Option<WindowBounds>) -> RawCgWindowInfo {
    RawCgWindowInfo {
        window_number,
        owner_pid: Some(42),
        layer: Some(0),
        bounds,
        title: None,
    }
}

#[test]
fn test_system_geometry_from_parts_maps_sorts_and_skips_incomplete_windows() {
    // Arrange
    let windows = vec![
        raw_window(
            Some(9),
            Some(WindowBounds {
                x: 10.0,
                y: 20.0,
                width: 30.0,
                height: 40.0,
            }),
        ),
        raw_window(
            None,
            Some(WindowBounds {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            }),
        ),
        raw_window(
            Some(3),
            Some(WindowBounds {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 80.0,
            }),
        ),
        raw_window(Some(4), None),
    ];
    let displays = [
        (2_u32, [1440.0, 0.0, 1920.0, 1080.0]),
        (1_u32, [0.0, 0.0, 1440.0, 900.0]),
    ];

    // Act
    let geometry = geometry_from_parts(&windows, &displays);

    // Assert
    assert_eq!(
        geometry,
        ShareableContentGeometry::new(
            vec![
                WindowGeometry {
                    window_id: 3,
                    frame: rect(0.0, 0.0, 100.0, 80.0),
                },
                WindowGeometry {
                    window_id: 9,
                    frame: rect(10.0, 20.0, 30.0, 40.0),
                },
            ],
            vec![
                DisplayGeometry {
                    display_id: 1,
                    frame: rect(0.0, 0.0, 1440.0, 900.0),
                },
                DisplayGeometry {
                    display_id: 2,
                    frame: rect(1440.0, 0.0, 1920.0, 1080.0),
                },
            ],
        )
    );
}

#[test]
fn test_system_capture_cache_reuses_content_for_same_geometry() {
    // Arrange
    let cache = RefCell::new(GeometryValidatedCache::<u32, ShareableContentGeometry>::new());
    let loads = Cell::new(0_usize);

    // Act
    let first = with_cached_content(
        &cache,
        0.0,
        || Some(sample_geometry(100.0)),
        || {
            loads.set(loads.get() + 1);
            Ok(1_u32)
        },
        |value| Ok(*value * 10),
    )
    .expect("first use");
    let second = with_cached_content(
        &cache,
        1.0,
        || Some(sample_geometry(100.0)),
        || {
            loads.set(loads.get() + 1);
            Ok(2_u32)
        },
        |value| Ok(*value * 10),
    )
    .expect("cached use");

    // Assert
    assert_eq!((first, second), (10, 10));
    assert_eq!(loads.get(), 1);
}

#[test]
fn test_system_capture_cache_refreshes_on_geometry_mismatch() {
    // Arrange
    let cache = RefCell::new(GeometryValidatedCache::<u32, ShareableContentGeometry>::new());
    let loads = Cell::new(0_usize);
    let _ = with_cached_content(
        &cache,
        0.0,
        || Some(sample_geometry(100.0)),
        || {
            loads.set(loads.get() + 1);
            Ok(1_u32)
        },
        |value| Ok(*value * 10),
    )
    .expect("first use");

    // Act
    let second = with_cached_content(
        &cache,
        1.0,
        || Some(sample_geometry(200.0)),
        || {
            loads.set(loads.get() + 1);
            Ok(2_u32)
        },
        |value| Ok(*value * 10),
    )
    .expect("refreshed use");

    // Assert
    assert_eq!(second, 20);
    assert_eq!(loads.get(), 2);
}

#[test]
fn test_system_capture_cache_evicts_on_ttl() {
    // Arrange
    let cache =
        RefCell::new(GeometryValidatedCache::<u32, ShareableContentGeometry>::new().with_ttl(5.0));
    let loads = Cell::new(0_usize);
    let _ = with_cached_content(
        &cache,
        0.0,
        || Some(sample_geometry(100.0)),
        || {
            loads.set(loads.get() + 1);
            Ok(1_u32)
        },
        |value| Ok(*value * 10),
    )
    .expect("first use");

    // Act
    let cached = with_cached_content(
        &cache,
        4.9,
        || Some(sample_geometry(100.0)),
        || {
            loads.set(loads.get() + 1);
            Ok(2_u32)
        },
        |value| Ok(*value * 10),
    )
    .expect("cached use");
    let expired = with_cached_content(
        &cache,
        5.0,
        || Some(sample_geometry(100.0)),
        || {
            loads.set(loads.get() + 1);
            Ok(2_u32)
        },
        |value| Ok(*value * 10),
    )
    .expect("expired use");

    // Assert
    assert_eq!((cached, expired), (10, 20));
    assert_eq!(loads.get(), 2);
}

#[test]
fn test_system_capture_cache_propagates_load_error() {
    // Arrange
    let cache = RefCell::new(GeometryValidatedCache::<u32, ShareableContentGeometry>::new());
    let used = Cell::new(false);

    // Act
    let result = with_cached_content(
        &cache,
        0.0,
        || Some(sample_geometry(100.0)),
        || Err(CaptureError::Message("fetch failed".to_owned())),
        |_: &u32| {
            used.set(true);
            Ok(0_u32)
        },
    );

    // Assert
    assert_eq!(
        result,
        Err(CaptureError::Message("fetch failed".to_owned()))
    );
    assert!(!used.get());
}

#[test]
fn test_system_capture_path_reuses_cached_content_for_matching_geometry() {
    // Arrange
    let cache = RefCell::new(GeometryValidatedCache::<
        ShareableContent,
        ShareableContentGeometry,
    >::new());
    let loads = Cell::new(0_usize);
    let first_content = sample_content();
    let geometry = ShareableContentGeometry::from_content(&first_content);
    let replacement = {
        let mut content = sample_content();
        content.windows[0].frame = rect(500.0, 500.0, 100.0, 100.0);
        content
    };

    // Act
    let first = with_cached_content(
        &cache,
        0.0,
        || Some(geometry.clone()),
        || {
            loads.set(loads.get() + 1);
            Ok(first_content)
        },
        |content| plan_capture(&window_request(), content),
    )
    .expect("first capture plan");
    let second = with_cached_content(
        &cache,
        1.0,
        || Some(geometry.clone()),
        || {
            loads.set(loads.get() + 1);
            Ok(replacement)
        },
        |content| plan_capture(&window_request(), content),
    )
    .expect("cached capture plan");

    // Assert
    assert_eq!(
        (first.capture_origin, second.capture_origin),
        ((100.0, 50.0), (100.0, 50.0))
    );
    assert_eq!(loads.get(), 1);
}

#[test]
fn test_system_capture_path_refreshes_cached_content_on_geometry_mismatch() {
    // Arrange
    let cache = RefCell::new(GeometryValidatedCache::<
        ShareableContent,
        ShareableContentGeometry,
    >::new());
    let loads = Cell::new(0_usize);
    let first_content = sample_content();
    let first_geometry = ShareableContentGeometry::from_content(&first_content);
    let replacement = {
        let mut content = sample_content();
        content.windows[0].frame = rect(300.0, 200.0, 400.0, 300.0);
        content
    };
    let replacement_geometry = ShareableContentGeometry::from_content(&replacement);

    // Act
    let first = with_cached_content(
        &cache,
        0.0,
        || Some(first_geometry),
        || {
            loads.set(loads.get() + 1);
            Ok(first_content)
        },
        |content| plan_capture(&window_request(), content),
    )
    .expect("first capture plan");
    let second = with_cached_content(
        &cache,
        1.0,
        || Some(replacement_geometry),
        || {
            loads.set(loads.get() + 1);
            Ok(replacement)
        },
        |content| plan_capture(&window_request(), content),
    )
    .expect("refreshed capture plan");

    // Assert
    assert_eq!(
        (first.capture_origin, second.capture_origin),
        ((100.0, 50.0), (300.0, 200.0))
    );
    assert_eq!(loads.get(), 2);
}

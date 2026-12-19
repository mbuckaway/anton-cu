// SPDX-License-Identifier: LicenseRef-Proprietary

//! Functional RE3 parity selectors: shot02, shot03, shot04, shot05, shot07, shot08.

use std::io;

use cu_core::observation::snapshot::Bounds;
use cu_core::screenshot::{CaptureError, CaptureMode, ScreenshotDetail};
use cu_macos::capture::encode::{
    BLANK_STDDEV_THRESHOLD, JPEG_QUALITY_START, JPEG_RETRY_FLOOR, JPEG_SIZE_BUDGET_BYTES,
    dual_cap_target_size, is_blank_stddev, jpeg_quality_ladder, luma_stats, next_quality,
};
use cu_macos::capture::geometry::{
    CROP_MISS_MESSAGE, crop_miss_error, crop_window_image, display_local_rect, intersect_display,
};
use cu_macos::capture::mode::{
    mode_order, select_app_target, select_display, select_panel_proxy_window, select_window_by_id,
};
use cu_macos::capture::query::{
    ShareableContent, ShareableContentCache, ShareableDisplay, ShareableWindow,
    fetch_shareable_content,
};
use cu_macos::capture::stream::configure_stream;
use serde_json::Value;

fn fixture(name: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let path = format!(
        "{}/../../fixtures/kimicu-0.7.10/screenshots/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

fn window(window_id: u32, pid: i32, frame: Bounds) -> ShareableWindow {
    ShareableWindow {
        window_id,
        pid,
        bundle_id: Some("com.example.app".to_owned()),
        frame,
    }
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn shot02_capture_modes() {
    let order = mode_order();
    let tags: Vec<u8> = order.iter().map(|mode| mode.tag()).collect();
    assert_eq!(tags, vec![0, 1, 2, 3, 4]);
    assert_eq!(CaptureMode::from_tag(0), Some(CaptureMode::WindowById));
    assert_eq!(CaptureMode::from_tag(1), Some(CaptureMode::AppByPid));
    assert_eq!(
        CaptureMode::from_tag(2),
        Some(CaptureMode::WindowByIdIgnoringShadows)
    );
    assert_eq!(CaptureMode::from_tag(3), Some(CaptureMode::Subregion));
    assert_eq!(CaptureMode::from_tag(4), Some(CaptureMode::Display));
    assert_eq!(CaptureMode::from_tag(5), None);
    // Tag 2 carries the display shadow flag; single-window modes carry the
    // single-window shadow flag.
    let tag2 = configure_stream(
        CaptureMode::WindowByIdIgnoringShadows,
        1.0,
        rect(0.0, 0.0, 10.0, 10.0),
        None,
    )
    .expect("tag 2 config");
    assert!(tag2.ignore_shadows_display);
    let tag0 = configure_stream(
        CaptureMode::WindowById,
        1.0,
        rect(0.0, 0.0, 10.0, 10.0),
        None,
    )
    .expect("tag 0 config");
    assert!(tag0.ignore_shadows_single_window);
    assert!(!tag0.ignore_shadows_display);
}

#[test]
fn shot03_shareable_content() {
    let seen = std::cell::Cell::new(None);
    let content = fetch_shareable_content(|exclude_desktop, on_screen_only| {
        seen.set(Some((exclude_desktop, on_screen_only)));
        Ok(ShareableContent {
            windows: vec![window(7, 42, rect(0.0, 0.0, 100.0, 80.0))],
            displays: vec![ShareableDisplay {
                display_id: 1,
                frame: rect(0.0, 0.0, 1440.0, 900.0),
                backing_scale: 2.0,
            }],
        })
    })
    .expect("shareable content");
    assert_eq!(seen.get(), Some((false, true)));
    assert_eq!(content.windows.len(), 1);

    let mut cache = ShareableContentCache::new();
    let fetch_count = std::cell::Cell::new(0_usize);
    let first = cache
        .current(false, || {
            fetch_count.set(fetch_count.get() + 1);
            Ok(ShareableContent::default())
        })
        .expect("first cache");
    assert!(first.windows.is_empty());
    let _second = cache
        .current(false, || {
            fetch_count.set(fetch_count.get() + 1);
            Ok(ShareableContent::default())
        })
        .expect("cached");
    let _third = cache
        .current(true, || {
            fetch_count.set(fetch_count.get() + 1);
            Ok(ShareableContent::default())
        })
        .expect("refreshed");
    assert_eq!(fetch_count.get(), 2);
}

#[test]
fn shot04_geometry_and_crop_errors() {
    let display = rect(0.0, 0.0, 1440.0, 900.0);
    let region = rect(10.0, 20.0, 100.0, 50.0);
    assert_eq!(intersect_display(region, display), Ok(region));
    let off_display =
        intersect_display(rect(-100.0, 0.5, 50.0, 50.0), display).expect_err("empty intersection");
    assert!(matches!(off_display, CaptureError::Message(_)));
    let message = off_display.to_string();
    assert_eq!(
        message,
        "region {{-100, 0.5}, {50, 50}} intersects no display"
    );
    assert!(intersect_display(rect(10.0, 10.0, 0.5, 5.0), display).is_err());
    assert_eq!(
        display_local_rect(rect(10.0, 20.0, 100.0, 50.0), rect(5.0, 5.0, 1440.0, 900.0)),
        Ok(rect(5.0, 15.0, 100.0, 50.0))
    );
    assert_eq!(
        crop_miss_error(),
        CaptureError::Crop(CROP_MISS_MESSAGE.to_owned())
    );
    assert_eq!(
        CROP_MISS_MESSAGE,
        "requested window crop is outside the captured display"
    );
    assert_eq!(
        crop_window_image(rect(0.0, 0.0, 100.0, 80.0), rect(90.0, 10.0, 20.0, 20.0)),
        Err(crop_miss_error())
    );

    let windows = vec![
        window(7, 42, rect(0.0, 0.0, 100.0, 80.0)),
        window(8, 42, rect(20.0, 20.0, 200.0, 100.0)),
    ];
    assert_eq!(select_window_by_id(&windows, 7), Ok(0));
    assert_eq!(
        select_window_by_id(&windows, 99),
        Err(CaptureError::Message("window 99 not found".to_owned()))
    );
    assert_eq!(select_panel_proxy_window(&windows, 8), Ok(1));
    assert_eq!(
        select_panel_proxy_window(&windows, 404),
        Err(CaptureError::Message(
            "panel proxy window 404 not found".to_owned()
        ))
    );
    assert_eq!(select_app_target(&windows, 42), Ok(1));
    assert_eq!(
        select_app_target(&windows, 9),
        Err(CaptureError::Message("no app for pid 9".to_owned()))
    );
    let displays = vec![ShareableDisplay {
        display_id: 1,
        frame: rect(0.0, 0.0, 100.0, 100.0),
        backing_scale: 1.0,
    }];
    assert_eq!(select_display(&displays, None), Ok(0));
    assert_eq!(
        select_display(&[], None),
        Err(CaptureError::Message("no display".to_owned()))
    );
}

#[test]
fn shot05_stream_configuration() {
    let one = configure_stream(
        CaptureMode::Display,
        1.0,
        rect(0.0, 0.0, 800.5, 600.5),
        None,
    )
    .expect("1x config");
    assert_eq!((one.width, one.height), (800, 600));
    assert!(!one.shows_cursor);
    let two = configure_stream(
        CaptureMode::Display,
        2.0,
        rect(0.0, 0.0, 320.0, 200.0),
        None,
    )
    .expect("2x config");
    assert_eq!((two.width, two.height), (640, 400));
    assert!(!two.shows_cursor);
    let sub = configure_stream(
        CaptureMode::Subregion,
        1.0,
        rect(0.0, 0.0, 800.0, 600.0),
        Some(rect(10.0, 20.0, 100.0, 50.0)),
    )
    .expect("subregion");
    assert_eq!(sub.source_rect, Some(rect(10.0, 20.0, 100.0, 50.0)));
    assert_eq!((sub.width, sub.height), (100, 50));
    assert!(configure_stream(CaptureMode::Display, 1.0, rect(0.0, 0.0, 0.5, 10.0), None).is_err());
    assert!(
        configure_stream(
            CaptureMode::Display,
            f64::NAN,
            rect(0.0, 0.0, 10.0, 10.0),
            None
        )
        .is_err()
    );
    assert!(
        configure_stream(
            CaptureMode::Display,
            f64::MAX,
            rect(0.0, 0.0, 10.0, 10.0),
            None
        )
        .is_err()
    );
}

#[test]
fn shot07_jpeg_detail() -> Result<(), Box<dyn std::error::Error>> {
    let data = fixture("jpeg-encode.json")?;
    let observed = &data["observed"];
    assert_eq!(observed["detail_enum"]["raw_values"]["standard"], 0);
    assert_eq!(observed["detail_enum"]["raw_values"]["high"], 1);
    assert_eq!(ScreenshotDetail::Standard.as_str(), "standard");
    assert_eq!(ScreenshotDetail::High.as_str(), "high");
    assert_eq!(ScreenshotDetail::LONGEST_EDGE, 2048);
    assert_eq!(dual_cap_target_size(4096, 2304, 2048, 1536), (2048, 1152));
    assert_eq!(dual_cap_target_size(3000, 2000, 2048, 1536), (2048, 1365));
    assert_eq!(dual_cap_target_size(2000, 1600, 2048, 1536), (1920, 1536));
    assert_eq!(dual_cap_target_size(1024, 768, 2048, 1536), (1024, 768));
    assert_eq!(dual_cap_target_size(800, 600, 2048, 1536), (800, 600));
    let examples = observed["example_target_dimensions"]
        .as_array()
        .ok_or_else(|| io::Error::other("examples"))?;
    for example in examples {
        let source = example["source"]
            .as_array()
            .ok_or_else(|| io::Error::other("source"))?;
        let target = example["target"]
            .as_array()
            .ok_or_else(|| io::Error::other("target"))?;
        let width = source[0]
            .as_u64()
            .ok_or_else(|| io::Error::other("width"))? as u32;
        let height = source[1]
            .as_u64()
            .ok_or_else(|| io::Error::other("height"))? as u32;
        let expected = (
            target[0].as_u64().ok_or_else(|| io::Error::other("tw"))? as u32,
            target[1].as_u64().ok_or_else(|| io::Error::other("th"))? as u32,
        );
        assert_eq!(dual_cap_target_size(width, height, 2048, 1536), expected);
    }
    let quality_start = observed["encode"]["quality_start"]
        .as_f64()
        .ok_or_else(|| io::Error::other("quality"))?;
    let budget = observed["encode"]["size_budget_bytes"]
        .as_u64()
        .ok_or_else(|| io::Error::other("budget"))? as usize;
    assert_eq!(quality_start, JPEG_QUALITY_START);
    assert_eq!(budget, JPEG_SIZE_BUDGET_BYTES);
    assert_eq!(jpeg_quality_ladder(), [0.8, 0.6, 0.4, 0.2]);
    assert_eq!(next_quality(0.8, JPEG_SIZE_BUDGET_BYTES + 1), Some(0.6));
    assert_eq!(next_quality(0.2, JPEG_SIZE_BUDGET_BYTES + 1), None);
    assert_eq!(
        next_quality(JPEG_RETRY_FLOOR, JPEG_SIZE_BUDGET_BYTES + 1),
        None
    );
    let imageio_calls = observed["encode"]["imageio_calls"]
        .as_array()
        .ok_or_else(|| io::Error::other("imageio_calls"))?;
    let imageio_calls: Vec<&str> = imageio_calls
        .iter()
        .map(|value| {
            value
                .as_str()
                .ok_or_else(|| io::Error::other("imageio call"))
        })
        .collect::<Result<_, _>>()?;
    assert_eq!(
        imageio_calls,
        vec![
            "CGImageDestinationCreateWithData(data, type, count: 1, options: nil) with type = UTType.jpeg.identifier (\"public.jpeg\")",
            "CGImageDestinationAddImage(dest, image, options: {kCGImageDestinationLossyCompressionQuality: quality}) — dictionary literal has one key from the imported _kCGImageDestinationLossyCompressionQuality symbol",
            "CGImageDestinationFinalize(dest)",
        ]
    );
    let imports = observed["encode"]["imports"]
        .as_array()
        .ok_or_else(|| io::Error::other("imports"))?;
    let imports: Vec<&str> = imports
        .iter()
        .map(|value| value.as_str().ok_or_else(|| io::Error::other("import")))
        .collect::<Result<_, _>>()?;
    assert_eq!(
        imports,
        vec![
            "_CGImageDestinationCreateWithData",
            "_CGImageDestinationAddImage",
            "_CGImageDestinationFinalize",
            "_kCGImageDestinationLossyCompressionQuality",
            "UniformTypeIdentifiers.UTType.jpeg",
        ]
    );
    Ok(())
}

#[test]
fn shot08_pixel_payload() -> Result<(), Box<dyn std::error::Error>> {
    let data = fixture("pixel-payload.json")?;
    let rule = data["observed"]["is_blank"]["rule"]
        .as_str()
        .ok_or_else(|| io::Error::other("rule"))?;
    assert!(rule.contains("stddev < 1.5"));
    assert_eq!(BLANK_STDDEV_THRESHOLD, 1.5);
    let pixels = [128, 128, 128, 255, 128, 128, 128, 255];
    let (mean, stddev) = luma_stats(&pixels, 2, 1).ok_or_else(|| io::Error::other("stats"))?;
    assert!((mean - 128.0).abs() < 0.01);
    assert!(stddev < 0.01);
    assert!(is_blank_stddev(Some(stddev)));
    assert!(!is_blank_stddev(Some(1.5)));
    assert!(!is_blank_stddev(None));
    let contrast = [0, 0, 0, 255, 255, 255, 255, 255];
    let (_, contrast_stddev) =
        luma_stats(&contrast, 2, 1).ok_or_else(|| io::Error::other("stats"))?;
    assert!(!is_blank_stddev(Some(contrast_stddev)));
    assert_eq!(
        data["observed"]["pixel_payload"]["base64_site"]
            .as_str()
            .map(|s| s.contains("0x1003f6410")),
        Some(true)
    );
    Ok(())
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for bounded JPEG encoding helpers and pixel payload rules.

use cu_core::screenshot::{CaptureResult, ScreenshotDetail};

use cu_core::observation::snapshot::Bounds;

use super::{
    BLANK_STDDEV_THRESHOLD, JPEG_RETRY_FLOOR, JPEG_SIZE_BUDGET_BYTES, crop_masked_image,
    dual_cap_target_size, encode_capture_result, is_blank_stddev, jpeg_quality_ladder, luma_stats,
    next_quality, pixel_crop_rect, result_from_masked,
};
use crate::capture::mask::MaskedImage;
use crate::capture::stream::scaled_dimension;

fn capture_result(image_data: Vec<u8>, failure: Option<&str>) -> CaptureResult {
    CaptureResult {
        image_data,
        pixel_width: 2,
        pixel_height: 1,
        sampled_rect_in_window: None,
        is_blank: false,
        frame_readiness_failure: failure.map(str::to_owned),
    }
}

#[test]
fn test_encode_dual_cap_target_size_covers_degenerate_and_scale_branches() {
    assert_eq!(dual_cap_target_size(0, 10, 2048, 1536), (1, 10));
    assert_eq!(dual_cap_target_size(10, 0, 2048, 1536), (10, 1));
    assert_eq!(dual_cap_target_size(1024, 768, 2048, 1536), (1024, 768));
    assert_eq!(dual_cap_target_size(4096, 2304, 2048, 1536), (2048, 1152));
    assert_eq!(dual_cap_target_size(3000, 1000, 2048, 1536), (2048, 683));
    assert_eq!(dual_cap_target_size(1000, 2000, 2048, 1536), (1000, 2000));
    assert_eq!(dual_cap_target_size(2000, 1600, 2048, 1536), (1920, 1536));
    assert_eq!(dual_cap_target_size(3000, 2000, 2048, 1536), (2048, 1365));
}

#[test]
fn test_encode_next_quality_checks_size_budget_and_floor() {
    assert_eq!(jpeg_quality_ladder(), [0.8, 0.6, 0.4, 0.2]);
    assert_eq!(next_quality(0.8, JPEG_SIZE_BUDGET_BYTES), None);
    assert_eq!(next_quality(0.8, 1), None);
    assert_eq!(next_quality(0.8, JPEG_SIZE_BUDGET_BYTES + 1), Some(0.6));
    assert_eq!(next_quality(0.6, JPEG_SIZE_BUDGET_BYTES + 1), Some(0.4));
    assert_eq!(next_quality(0.4, JPEG_SIZE_BUDGET_BYTES + 1), Some(0.2));
    assert_eq!(next_quality(0.2, JPEG_SIZE_BUDGET_BYTES + 1), None);
    assert_eq!(
        next_quality(JPEG_RETRY_FLOOR, JPEG_SIZE_BUDGET_BYTES + 1),
        None
    );
}

#[test]
fn test_encode_luma_stats_zero_dimensional_short_buffer_and_valid_inputs() {
    assert_eq!(luma_stats(&[], 0, 0), None);
    assert_eq!(luma_stats(&[], 0, 1), None);
    assert_eq!(luma_stats(&[0, 0, 0], 1, 1), None);
    assert!(!is_blank_stddev(None));
    assert!(!is_blank_stddev(Some(BLANK_STDDEV_THRESHOLD)));
    let uniform = [128, 128, 128, 255, 128, 128, 128, 255];
    let (mean, stddev) = luma_stats(&uniform, 2, 1).expect("uniform stats");
    assert!((mean - 128.0).abs() < 0.01);
    assert!(stddev < 0.01);
    assert!(is_blank_stddev(Some(stddev)));
    let contrast = [0, 0, 0, 255, 255, 255, 255, 255];
    let (_, contrast_stddev) = luma_stats(&contrast, 2, 1).expect("contrast stats");
    assert!(!is_blank_stddev(Some(contrast_stddev)));
}

#[test]
fn test_encode_capture_result_clears_failure_only_for_empty_payload() {
    let empty = encode_capture_result(capture_result(Vec::new(), Some("not ready")));
    assert_eq!(empty.frame_readiness_failure, None);
    assert!(empty.image_data.is_empty());
    let non_empty = encode_capture_result(capture_result(vec![1, 2, 3], Some("not ready")));
    assert_eq!(
        non_empty.frame_readiness_failure.as_deref(),
        Some("not ready")
    );
    assert_eq!(non_empty.image_data, vec![1, 2, 3]);
}

#[test]
fn test_encode_result_from_masked_blank_contrast_and_caps() {
    let mut uniform = MaskedImage::new(2, 1);
    uniform.pixels = vec![128, 128, 128, 255, 128, 128, 128, 255];
    let blank = result_from_masked(&uniform, ScreenshotDetail::Standard);
    assert_eq!((blank.pixel_width, blank.pixel_height), (2, 1));
    assert!(blank.is_blank);
    assert_eq!(blank.sampled_rect_in_window, None);
    assert_eq!(blank.frame_readiness_failure, None);
    assert!(blank.image_data.capacity() >= 2);

    let mut contrast = MaskedImage::new(2, 1);
    contrast.pixels = vec![0, 0, 0, 255, 255, 255, 255, 255];
    let non_blank = result_from_masked(&contrast, ScreenshotDetail::High);
    assert!(!non_blank.is_blank);
    assert_eq!((non_blank.pixel_width, non_blank.pixel_height), (2, 1));

    let capped = MaskedImage {
        width: 4096,
        height: 2304,
        pixels: Vec::new(),
        masks: Vec::new(),
    };
    let large = result_from_masked(&capped, ScreenshotDetail::High);
    assert_eq!((large.pixel_width, large.pixel_height), (2048, 1152));
    assert!(!large.is_blank);
    assert!(large.image_data.capacity() >= JPEG_SIZE_BUDGET_BYTES);
}

#[test]
fn test_encode_pixel_crop_rect_truncates_like_scaled_dimensions() {
    let full = Bounds {
        x: 0.0,
        y: 0.0,
        width: 10.3,
        height: 5.7,
    };
    assert_eq!(scaled_dimension(2.0, full.width), Ok(20));
    assert_eq!(scaled_dimension(2.0, full.height), Ok(11));
    let pixel = pixel_crop_rect(full, 2.0);
    assert_eq!(
        pixel,
        Bounds {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 11.0,
        }
    );

    let mut image = MaskedImage::new(20, 12);
    image.pixels.fill(9);
    let cropped = crop_masked_image(&image, pixel).expect("full-window crop fits");
    assert_eq!((cropped.width, cropped.height), (20, 11));

    let shifted = pixel_crop_rect(
        Bounds {
            x: 1.9,
            y: 1.9,
            width: 2.0,
            height: 2.0,
        },
        2.0,
    );
    assert_eq!(
        shifted,
        Bounds {
            x: 3.0,
            y: 3.0,
            width: 4.0,
            height: 4.0,
        }
    );
}

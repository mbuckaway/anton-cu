// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for auth-dialog masking and post-processing.

use cu_core::observation::snapshot::Bounds;
use cu_core::screenshot::{CaptureError, CaptureResult};

use super::{AUTH_MASK_BUNDLES, MaskedImage, apply_masks, auth_mask_rects, post_process};
use crate::capture::geometry::crop_miss_error;
use crate::capture::query::ShareableWindow;

fn rect(x: f64, y: f64, width: f64, height: f64) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

fn window(window_id: u32, bundle_id: Option<&str>, frame: Bounds) -> ShareableWindow {
    ShareableWindow {
        window_id,
        pid: 10,
        bundle_id: bundle_id.map(str::to_owned),
        frame,
    }
}

fn encode_ok(image: &MaskedImage) -> Result<CaptureResult, CaptureError> {
    Ok(CaptureResult {
        image_data: image.pixels.clone(),
        pixel_width: image.width,
        pixel_height: image.height,
        sampled_rect_in_window: None,
        is_blank: false,
        frame_readiness_failure: None,
    })
}

fn encode_err(_image: &MaskedImage) -> Result<CaptureResult, CaptureError> {
    Err(CaptureError::Message("encode failed".to_owned()))
}

#[test]
fn test_mask_auth_mask_rects_filters_bundles_and_geometry_branches() {
    let display = rect(0.0, 0.0, 80.0, 60.0);
    assert!(auth_mask_rects(&[], display).is_empty());
    assert!(
        auth_mask_rects(
            &[
                window(1, None, rect(0.0, 0.0, 10.0, 10.0)),
                window(2, Some("com.example.App"), rect(0.0, 0.0, 10.0, 10.0)),
            ],
            display
        )
        .is_empty()
    );
    // Every intersects_positive short-circuit arm.
    let auth = AUTH_MASK_BUNDLES[0];
    let outside_right = window(3, Some(auth), rect(200.0, 0.0, 10.0, 10.0));
    let outside_left = window(4, Some(auth), rect(-100.0, 0.0, 10.0, 10.0));
    let below = window(5, Some(auth), rect(10.0, 70.0, 10.0, 10.0));
    let thin = window(6, Some(AUTH_MASK_BUNDLES[1]), rect(10.0, 10.0, 0.5, 10.0));
    let overlapping = window(7, Some(auth), rect(0.0, 0.0, 10.0, 10.0));
    assert!(auth_mask_rects(&[outside_right], display).is_empty());
    assert!(auth_mask_rects(&[outside_left], display).is_empty());
    assert!(auth_mask_rects(&[below], display).is_empty());
    assert_eq!(
        auth_mask_rects(&[thin, overlapping], display),
        vec![rect(10.0, 10.0, 0.5, 10.0), rect(0.0, 0.0, 10.0, 10.0)]
    );
}

#[test]
fn test_mask_apply_masks_blanks_all_channels_and_clamps_rects() {
    let mut image = MaskedImage::new(4, 3);
    image.pixels.fill(255);
    let partial = rect(2.0, 2.0, 10.0, 10.0);
    let outside = rect(10.0, 10.0, 5.0, 5.0);
    let negative = rect(-1.0, -1.0, 2.0, 2.0);
    apply_masks(&mut image, &[partial, outside, negative]);
    assert_eq!(image.masks, vec![partial, outside, negative]);
    assert_eq!(
        image
            .pixels
            .chunks_exact(4)
            .filter(|pixel| *pixel == [0, 0, 0, 0])
            .count(),
        3
    );
    assert_eq!(&image.pixels[(2 * 4 + 2) * 4..(2 * 4 + 2) * 4 + 4], &[0; 4]);
    assert_eq!(&image.pixels[20..24], &[255; 4]);
}

#[test]
fn test_mask_apply_masks_handles_empty_and_short_pixel_buffers() {
    let mut empty = MaskedImage {
        width: 2,
        height: 2,
        pixels: Vec::new(),
        masks: Vec::new(),
    };
    apply_masks(&mut empty, &[rect(0.0, 0.0, 2.0, 2.0)]);
    assert_eq!(empty.masks.len(), 1);
    assert!(empty.pixels.is_empty());

    let mut short = MaskedImage {
        width: 1,
        height: 1,
        pixels: vec![255],
        masks: Vec::new(),
    };
    apply_masks(&mut short, &[rect(0.0, 0.0, 1.0, 1.0)]);
    assert_eq!(short.pixels, vec![0]);
}

#[test]
fn test_mask_post_process_covers_crop_success_failure_and_encode_errors() {
    let display = rect(0.0, 0.0, 8.0, 6.0);
    let windows = vec![window(
        1,
        Some(AUTH_MASK_BUNDLES[0]),
        rect(1.0, 1.0, 2.0, 2.0),
    )];
    let mut image = MaskedImage::new(8, 6);
    image.pixels.fill(200);
    let result = post_process(&mut image, &windows, display, None, encode_ok)
        .expect("uncropped post process");
    assert_eq!(result.pixel_width, 8);
    assert_eq!(image.pixels[(8 + 1) * 4], 0);
    assert_eq!(image.masks, vec![rect(1.0, 1.0, 2.0, 2.0)]);

    let mut cropped = MaskedImage::new(8, 6);
    cropped.pixels.fill(200);
    let seen = std::cell::Cell::new((0_u32, 0_u32));
    let cropped_result = post_process(
        &mut cropped,
        &windows,
        display,
        Some(rect(0.0, 0.0, 2.0, 2.0)),
        |image| {
            seen.set((image.width, image.height));
            encode_ok(image)
        },
    )
    .expect("valid crop");
    assert_eq!(seen.get(), (2, 2));
    assert_eq!(cropped_result.pixel_width, 2);
    assert_eq!(cropped_result.pixel_height, 2);
    assert_eq!(cropped_result.image_data.len(), 2 * 2 * 4);
    assert_eq!(&cropped_result.image_data[0..4], &[200; 4]);
    assert_eq!(
        &cropped_result.image_data[(2 + 1) * 4..(2 + 1) * 4 + 4],
        &[0; 4]
    );

    let mut bad_crop = MaskedImage::new(8, 6);
    assert_eq!(
        post_process(
            &mut bad_crop,
            &windows,
            display,
            Some(rect(90.0, 10.0, 20.0, 20.0)),
            encode_ok,
        ),
        Err(crop_miss_error())
    );

    let mut failed = MaskedImage::new(8, 6);
    assert_eq!(
        post_process(&mut failed, &windows, display, None, encode_err),
        Err(CaptureError::Message("encode failed".to_owned()))
    );
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! System capture backend entry point.
//!
//! The deterministic capture decisions live in pure planning and
//! post-processing helpers; only the ScreenCaptureKit and ImageIO calls cross
//! into the single unsafe FFI module.

use std::cell::RefCell;

use cu_core::observation::snapshot::Bounds;
use cu_core::platform::WindowBounds;
use cu_core::screenshot::{CaptureError, CaptureMode, CaptureResult, ScreenshotRequest};

use crate::ffi::SystemShareableContent;

use super::encode;
use super::geometry;
use super::mask::{self, MaskedImage};
use super::mode;
use super::query::{
    DisplayGeometry, GeometryValidatedCache, ShareableContent, ShareableContentGeometry,
    ShareableDisplay, ShareableWindow, WindowGeometry,
};
use super::stream::{self, StreamConfiguration};

/// The ScreenCaptureKit content filter selected by a capture mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FilterSpec {
    /// Capture one desktop-independent window.
    Window {
        /// Index into the shareable windows.
        index: usize,
    },
    /// Capture a display including an explicit window group.
    DisplayIncluding {
        /// Index into the shareable displays.
        display: usize,
        /// Indices into the shareable windows.
        windows: Vec<usize>,
    },
    /// Capture a display excluding explicit windows.
    DisplayExcluding {
        /// Index into the shareable displays.
        display: usize,
        /// Indices into the shareable windows.
        excluded: Vec<usize>,
    },
}

/// The validated capture geometry and stream configuration for one request.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CapturePlan {
    /// The content filter selection.
    pub(crate) filter: FilterSpec,
    /// The ScreenCaptureKit stream configuration.
    pub(crate) configuration: StreamConfiguration,
    /// The selected display frame in screen points.
    pub(crate) display_frame: Bounds,
    /// The top-left image origin in screen points.
    pub(crate) capture_origin: (f64, f64),
    /// The display backing scale factor.
    pub(crate) backing_scale: f64,
    /// The full window-local bounds for crop validation.
    pub(crate) window_bounds: Option<Bounds>,
    /// The window-local crop rectangle in points.
    pub(crate) crop_to_rect: Option<Bounds>,
}

/// One captured screenshot anchor derived from a successful window capture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CaptureAnchor {
    /// The owning process id.
    pub(crate) pid: i32,
    /// The captured window id.
    pub(crate) window_id: u32,
    /// The window frame in screen points.
    pub(crate) frame: WindowBounds,
    /// The captured image pixel dimensions.
    pub(crate) image: [f64; 2],
}

thread_local! {
    static CONTENT_CACHE: RefCell<GeometryValidatedCache<SystemShareableContent, ShareableContentGeometry>> =
        RefCell::new(GeometryValidatedCache::new());
}

/// Build the geometry snapshot from raw window and display records.
fn geometry_from_parts(
    windows: &[crate::ffi::RawCgWindowInfo],
    displays: &[(u32, [f64; 4])],
) -> ShareableContentGeometry {
    let window_geometry = windows
        .iter()
        .filter_map(|raw| {
            let window_id = u32::try_from(raw.window_number?).ok()?;
            let bounds = raw.bounds?;
            Some(WindowGeometry {
                window_id,
                frame: Bounds {
                    x: bounds.x,
                    y: bounds.y,
                    width: bounds.width,
                    height: bounds.height,
                },
            })
        })
        .collect();
    let display_geometry = displays
        .iter()
        .map(|(display_id, bounds)| {
            let [x, y, width, height] = *bounds;
            DisplayGeometry {
                display_id: *display_id,
                frame: Bounds {
                    x,
                    y,
                    width,
                    height,
                },
            }
        })
        .collect();
    ShareableContentGeometry::new(window_geometry, display_geometry)
}

/// Read the current system geometry for capture-cache validation.
fn system_geometry() -> Option<ShareableContentGeometry> {
    let windows = crate::ffi::copy_on_screen_windows().ok()?;
    let displays: Vec<(u32, [f64; 4])> = crate::ffi::online_displays()
        .into_iter()
        .map(|display| (display, crate::ffi::display_bounds(display)))
        .collect();
    if displays.is_empty() {
        return None;
    }
    Some(geometry_from_parts(&windows, &displays))
}

/// Resolve cached content through the geometry-validated cache and use it.
fn with_cached_content<A, T, G, L, U>(
    cache: &RefCell<GeometryValidatedCache<A, ShareableContentGeometry>>,
    now: f64,
    geometry: G,
    load: L,
    use_content: U,
) -> Result<T, CaptureError>
where
    G: FnOnce() -> Option<ShareableContentGeometry>,
    L: FnOnce() -> Result<A, CaptureError>,
    U: FnOnce(&A) -> Result<T, CaptureError>,
{
    let mut cache = cache.borrow_mut();
    let content = cache.current_validated(false, now, geometry, load)?;
    use_content(content)
}

/// Capture one screenshot through the system backend.
///
/// # Errors
///
/// Return the typed geometry, query, capture or encoding failure.
pub(crate) fn capture(request: &ScreenshotRequest) -> Result<CaptureResult, CaptureError> {
    CONTENT_CACHE.with(|cache| {
        with_cached_content(
            cache,
            super::monotonic_seconds(),
            system_geometry,
            crate::ffi::fetch_shareable_content,
            |content| capture_with_content(request, content),
        )
    })
}

fn capture_with_content(
    request: &ScreenshotRequest,
    content: &SystemShareableContent,
) -> Result<CaptureResult, CaptureError> {
    let snapshot = content.snapshot();
    let plan = plan_capture(request, &snapshot)?;
    let captured = content.capture_image(&plan.filter, &plan.configuration)?;
    let result = process_capture(captured, &snapshot, &plan, crate::ffi::encode_jpeg_rgba)?;
    record_capture_anchor(&snapshot, &plan, &result);
    Ok(result)
}

/// Derive the screenshot anchor record for one window capture plan.
#[must_use]
pub(crate) fn capture_anchor_for_plan(
    content: &ShareableContent,
    plan: &CapturePlan,
    result: &CaptureResult,
) -> Option<CaptureAnchor> {
    let FilterSpec::Window { index } = plan.filter else {
        return None;
    };
    let window = content.windows.get(index)?;
    Some(CaptureAnchor {
        pid: window.pid,
        window_id: window.window_id,
        frame: WindowBounds {
            x: window.frame.x,
            y: window.frame.y,
            width: window.frame.width,
            height: window.frame.height,
        },
        image: [
            f64::from(result.pixel_width),
            f64::from(result.pixel_height),
        ],
    })
}

fn record_capture_anchor(content: &ShareableContent, plan: &CapturePlan, result: &CaptureResult) {
    if let Some(anchor) = capture_anchor_for_plan(content, plan, result) {
        crate::input::drag_paths_deliver::record_screenshot_anchor(
            anchor.pid,
            Some(anchor.window_id),
            anchor.frame,
            anchor.image,
        );
    }
}

/// Plan target selection, geometry and stream configuration for one request.
///
/// # Errors
///
/// Return the mode, geometry or display selection failure.
pub(crate) fn plan_capture(
    request: &ScreenshotRequest,
    content: &ShareableContent,
) -> Result<CapturePlan, CaptureError> {
    match request.mode {
        CaptureMode::WindowById => {
            let id = request.window_id.unwrap_or(0);
            let index = mode::select_window_by_id(&content.windows, id)?;
            window_plan(request, content, index, None)
        }
        CaptureMode::WindowByIdIgnoringShadows => {
            let id = request.window_id.unwrap_or(0);
            let index = mode::select_panel_proxy_window(&content.windows, id)?;
            window_plan(request, content, index, None)
        }
        CaptureMode::AppByPid => {
            let index = mode::select_app_target(&content.windows, request.pid)?;
            window_plan(request, content, index, None)
        }
        CaptureMode::Subregion => region_plan(request, content, true),
        CaptureMode::Display => region_plan(request, content, false),
    }
}

fn window_at(content: &ShareableContent, index: usize) -> Result<&ShareableWindow, CaptureError> {
    content
        .windows
        .get(index)
        .ok_or_else(|| CaptureError::Message("window not found".to_owned()))
}

fn display_at(
    displays: &[ShareableDisplay],
    index: usize,
) -> Result<&ShareableDisplay, CaptureError> {
    displays
        .get(index)
        .ok_or_else(|| CaptureError::Message("no display".to_owned()))
}

fn window_plan(
    request: &ScreenshotRequest,
    content: &ShareableContent,
    index: usize,
    included: Option<Vec<usize>>,
) -> Result<CapturePlan, CaptureError> {
    let window = window_at(content, index)?;
    let display_index = mode::select_display(&content.displays, Some(window.frame))?;
    let display = display_at(&content.displays, display_index)?;
    let configuration =
        stream::configure_stream(request.mode, display.backing_scale, window.frame, None)?;
    let filter = included.map_or(FilterSpec::Window { index }, |windows| {
        FilterSpec::DisplayIncluding {
            display: display_index,
            windows,
        }
    });
    Ok(CapturePlan {
        filter,
        configuration,
        display_frame: display.frame,
        capture_origin: (window.frame.x, window.frame.y),
        backing_scale: display.backing_scale,
        window_bounds: Some(Bounds {
            x: 0.0,
            y: 0.0,
            width: window.frame.width,
            height: window.frame.height,
        }),
        crop_to_rect: request.crop_to_rect,
    })
}

fn region_plan(
    request: &ScreenshotRequest,
    content: &ShareableContent,
    subregion_mode: bool,
) -> Result<CapturePlan, CaptureError> {
    let region = if subregion_mode {
        request.subregion
    } else {
        None
    };
    let display_index = mode::select_display(&content.displays, region)?;
    let display = display_at(&content.displays, display_index)?;
    let full = Bounds {
        x: 0.0,
        y: 0.0,
        width: display.frame.width,
        height: display.frame.height,
    };
    let local = match (subregion_mode, request.subregion) {
        (true, Some(region)) => Some(geometry::display_local_rect(region, display.frame)?),
        _ => None,
    };
    let configuration = stream::configure_stream(request.mode, display.backing_scale, full, local)?;
    let origin_x = local.map_or(0.0, |rect| rect.x);
    let origin_y = local.map_or(0.0, |rect| rect.y);
    Ok(CapturePlan {
        filter: FilterSpec::DisplayExcluding {
            display: display_index,
            excluded: Vec::new(),
        },
        configuration,
        display_frame: display.frame,
        capture_origin: (display.frame.x + origin_x, display.frame.y + origin_y),
        backing_scale: display.backing_scale,
        window_bounds: None,
        crop_to_rect: None,
    })
}

fn image_local_pixels(rect: Bounds, origin: (f64, f64), scale: f64) -> Bounds {
    Bounds {
        x: (rect.x - origin.0) * scale,
        y: (rect.y - origin.1) * scale,
        width: rect.width * scale,
        height: rect.height * scale,
    }
}

fn crop_to_window(
    image: MaskedImage,
    plan: &CapturePlan,
) -> Result<(MaskedImage, Option<Bounds>), CaptureError> {
    let (Some(window_bounds), Some(crop)) = (plan.window_bounds, plan.crop_to_rect) else {
        return Ok((image, None));
    };
    let (_, sampled) = geometry::crop_window_image(window_bounds, crop)?;
    let pixel_rect = encode::pixel_crop_rect(crop, plan.backing_scale);
    let cropped = encode::crop_masked_image(&image, pixel_rect)?;
    Ok((cropped, Some(sampled)))
}

fn process_capture<F>(
    captured: crate::ffi::CapturedPixels,
    content: &ShareableContent,
    plan: &CapturePlan,
    mut encode_jpeg: F,
) -> Result<CaptureResult, CaptureError>
where
    F: FnMut(&[u8], u32, u32, u32, u32, f64) -> Result<Vec<u8>, CaptureError>,
{
    let mut image = MaskedImage {
        width: captured.width,
        height: captured.height,
        pixels: captured.pixels,
        masks: Vec::new(),
    };
    let masks = mask::auth_mask_rects(&content.windows, plan.display_frame);
    let local_masks: Vec<Bounds> = masks
        .into_iter()
        .map(|rect| image_local_pixels(rect, plan.capture_origin, plan.backing_scale))
        .collect();
    mask::apply_masks(&mut image, &local_masks);
    let (cropped, sampled) = crop_to_window(image, plan)?;
    let (target_width, target_height) = encode::dual_cap_target_size(
        cropped.width,
        cropped.height,
        encode::LONGEST_EDGE,
        encode::SHORTEST_EDGE,
    );
    let stats = encode::luma_stats(&cropped.pixels, cropped.width, cropped.height);
    let is_blank = encode::is_blank_stddev(stats.map(|(_, stddev)| stddev));
    let image_data = encode::encode_with_ladder(|quality| {
        encode_jpeg(
            &cropped.pixels,
            cropped.width,
            cropped.height,
            target_width,
            target_height,
            quality,
        )
    })?;
    Ok(CaptureResult {
        image_data,
        pixel_width: target_width,
        pixel_height: target_height,
        sampled_rect_in_window: sampled,
        is_blank,
        frame_readiness_failure: None,
    })
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `drag_paths` arguments and schema.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The minimum stroke count.
pub const STROKES_MIN: usize = 1;

/// The maximum stroke count.
pub const STROKES_MAX: usize = 500;

/// The minimum points per stroke.
pub const POINTS_MIN: usize = 2;

/// The maximum points per stroke.
pub const POINTS_MAX: usize = 1024;

/// The minimum per-stroke hold in milliseconds.
pub const HOLD_MS_MIN: i64 = 0;

/// The maximum per-stroke hold in milliseconds.
pub const HOLD_MS_MAX: i64 = 1000;

/// The minimum per-stroke step gap in milliseconds.
pub const STEP_MS_MIN: i64 = 0;

/// The maximum per-stroke step gap in milliseconds.
pub const STEP_MS_MAX: i64 = 100;

/// The minimum per-stroke interpolation budget.
pub const STEPS_MIN: i64 = 1;

/// The maximum per-stroke interpolation budget.
pub const STEPS_MAX: i64 = 500;

/// One drag stroke.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Path {
    /// The press-and-hold duration in milliseconds.
    pub hold_ms: Option<i64>,
    /// The required ordered `[x, y]` points.
    pub points: Vec<[f64; 2]>,
    /// The gap between interpolated moves in milliseconds.
    pub step_ms: Option<i64>,
    /// The total interpolation budget.
    pub steps: Option<i64>,
}

/// The decoded arguments of `drag_paths`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Args {
    /// Abort the batch on real-cursor intrusion.
    pub abort_if_cursor_in_window: Option<bool>,
    /// The app name or bundle id filter.
    pub app: Option<String>,
    /// The required strokes.
    pub paths: Vec<Path>,
    /// The process id filter.
    pub pid: Option<i32>,
    /// The screenshot id for all paths.
    pub screenshot_id: Option<String>,
    /// The window id.
    pub window_id: Option<u32>,
}

/// Return the `drag_paths` input schema without description prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "abort_if_cursor_in_window": {"type": "boolean"},
            "app": {"type": "string"},
            "paths": {
                "items": {
                    "properties": {
                        "hold_ms": {
                            "type": "integer",
                            "minimum": HOLD_MS_MIN,
                            "maximum": HOLD_MS_MAX
                        },
                        "points": {
                            "items": {
                                "items": {"type": "number"},
                                "type": "array",
                                "minItems": 2,
                                "maxItems": 2
                            },
                            "type": "array",
                            "minItems": POINTS_MIN,
                            "maxItems": POINTS_MAX
                        },
                        "step_ms": {
                            "type": "integer",
                            "minimum": STEP_MS_MIN,
                            "maximum": STEP_MS_MAX
                        },
                        "steps": {
                            "type": "integer",
                            "minimum": STEPS_MIN,
                            "maximum": STEPS_MAX
                        }
                    },
                    "required": ["points"],
                    "type": "object"
                },
                "type": "array"
            },
            "pid": {"type": "integer"},
            "screenshot_id": {"type": "string"},
            "window_id": {"type": "integer"}
        },
        "required": ["paths"],
        "type": "object"
    })
}

/// The bespoke `drag_paths` result envelope.
///
/// D-20 (RD-13): the target carries a top-level `ok` in addition to the
/// recovered fields `error`, `results`, `delivered`, `total`, `ms` and the
/// optional `cursor_in_window`. `error` is `null` on success; every other
/// optional field is omitted when absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Result {
    /// Whether the batch executed without a refusal or failed stroke.
    pub ok: bool,
    /// The refusal text, or `null` on success.
    #[serde(default)]
    pub error: Option<String>,
    /// The per-path delivery outcomes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub results: Option<Vec<bool>>,
    /// The number of delivered paths.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivered: Option<usize>,
    /// The total number of requested paths.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<usize>,
    /// The elapsed wall time in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ms: Option<i64>,
    /// Whether the real cursor intruded the target window, when sampled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor_in_window: Option<bool>,
}

impl Result {
    /// Build the result from one outcome per path.
    ///
    /// The `results` vector is padded with `false` to `total` entries. The
    /// delivered count is the number of true entries, and `ok` is true only
    /// when there is no error and every path is delivered.
    #[must_use]
    pub fn from_results(
        results: Vec<bool>,
        total: usize,
        ms: i64,
        cursor_in_window: Option<bool>,
        error: Option<String>,
    ) -> Self {
        let mut results = results;
        results.resize(total, false);
        let delivered = results.iter().filter(|&&ok| ok).count();
        let ok = error.is_none() && delivered == total;
        Self {
            ok,
            error,
            results: Some(results),
            delivered: Some(delivered),
            total: Some(total),
            ms: Some(ms),
            cursor_in_window,
        }
    }

    /// Build the success result from the per-path outcomes.
    #[must_use]
    pub fn success(results: Vec<bool>, ms: i64, cursor_in_window: Option<bool>) -> Self {
        let total = results.len();
        Self::from_results(results, total, ms, cursor_in_window, None)
    }

    /// Build the failure result with every path marked false.
    #[must_use]
    pub fn failure(
        error: impl Into<String>,
        total: usize,
        ms: i64,
        cursor_in_window: Option<bool>,
    ) -> Self {
        Self::from_results(
            vec![false; total],
            total,
            ms,
            cursor_in_window,
            Some(error.into()),
        )
    }
}

#[cfg(test)]
mod tests;

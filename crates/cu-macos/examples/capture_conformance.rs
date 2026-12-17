// SPDX-License-Identifier: LicenseRef-Proprietary

//! Golden-host ScreenCaptureKit capture conformance runner.
//!
//! Calls the public `cu_macos::capture` API for a display capture, a subregion
//! capture and an optional window capture, then prints one JSON metadata object
//! and never prints or stores image bytes. See `scripts/capture-conformance.sh`
//! and `docs/spikes/05-screencapturekit.md` Phase 7.

use std::env::args_os;
use std::ffi::OsString;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use cu_core::observation::snapshot::Bounds;
use cu_core::screenshot::{
    CaptureError, CaptureMode, CaptureResult, ScreenshotDetail, ScreenshotRequest,
};
use cu_macos::capture::{capture, preflight};

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const SUBREGION_WIDTH: f64 = 320.0;
const SUBREGION_HEIGHT: f64 = 200.0;

struct Options {
    output: Option<PathBuf>,
    window_id: Option<u32>,
}

struct PreflightRecord {
    status: &'static str,
    error_type: Option<&'static str>,
    error_message: Option<String>,
}

struct CaseRecord {
    name: &'static str,
    status: &'static str,
    error_type: Option<&'static str>,
    error_message: Option<String>,
    pixel_width: Option<u32>,
    pixel_height: Option<u32>,
    byte_length: Option<usize>,
    is_blank: Option<bool>,
    sampled_rect_present: Option<bool>,
    fnv1a64: Option<u64>,
    frame_readiness_failure: Option<String>,
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => match writeln!(io::stderr(), "capture_conformance: {message}") {
            Ok(()) | Err(_) => ExitCode::FAILURE,
        },
    }
}

fn run() -> Result<ExitCode, String> {
    let options = parse_args(args_os().skip(1))?;
    let preflight_record = check_preflight();
    let mut cases = Vec::new();
    cases.push(run_case("display", display_request()));
    cases.push(run_case("subregion", subregion_request()));
    if let Some(window_id) = options.window_id {
        cases.push(run_case("window", window_request(window_id)));
    }
    let overall = overall_status(preflight_record.status, &cases);
    let json = render_json(&preflight_record, &cases, overall);
    emit_json(&json, options.output.as_deref())?;
    if overall == "ok" {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::FAILURE)
    }
}

fn parse_args(mut args: impl Iterator<Item = OsString>) -> Result<Options, String> {
    let mut options = Options {
        output: None,
        window_id: None,
    };
    while let Some(raw) = args.next() {
        let arg = raw
            .into_string()
            .map_err(|_| "arguments must be valid UTF-8".to_owned())?;
        match arg.as_str() {
            "--output" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--output needs a path".to_owned())?;
                options.output = Some(PathBuf::from(value));
            }
            "--window-id" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--window-id needs an id".to_owned())?;
                let value = value
                    .into_string()
                    .map_err(|_| "--window-id must be valid UTF-8".to_owned())?;
                let id = value
                    .parse::<u32>()
                    .map_err(|error| format!("invalid --window-id '{value}': {error}"))?;
                options.window_id = Some(id);
            }
            _ => return Err(format!("unknown argument: {arg}")),
        }
    }
    Ok(options)
}

fn display_request() -> ScreenshotRequest {
    ScreenshotRequest {
        mode: CaptureMode::Display,
        detail: ScreenshotDetail::Standard,
        ..ScreenshotRequest::default()
    }
}

fn subregion_request() -> ScreenshotRequest {
    ScreenshotRequest {
        mode: CaptureMode::Subregion,
        detail: ScreenshotDetail::Standard,
        subregion: Some(Bounds {
            x: 0.0,
            y: 0.0,
            width: SUBREGION_WIDTH,
            height: SUBREGION_HEIGHT,
        }),
        ..ScreenshotRequest::default()
    }
}

fn window_request(window_id: u32) -> ScreenshotRequest {
    ScreenshotRequest {
        mode: CaptureMode::WindowById,
        detail: ScreenshotDetail::Standard,
        window_id: Some(window_id),
        ..ScreenshotRequest::default()
    }
}

fn check_preflight() -> PreflightRecord {
    match preflight() {
        Ok(()) => PreflightRecord {
            status: "ok",
            error_type: None,
            error_message: None,
        },
        Err(error) => {
            let status = if matches!(error, CaptureError::PermissionDenied) {
                "permission_denied"
            } else {
                "error"
            };
            PreflightRecord {
                status,
                error_type: Some(error_type(&error)),
                error_message: Some(error.to_string()),
            }
        }
    }
}

fn run_case(name: &'static str, request: ScreenshotRequest) -> CaseRecord {
    match capture(&request) {
        Ok(result) => ok_record(name, result),
        Err(error) => error_record(name, &error),
    }
}

fn ok_record(name: &'static str, result: CaptureResult) -> CaseRecord {
    let CaptureResult {
        image_data,
        pixel_width,
        pixel_height,
        sampled_rect_in_window,
        is_blank,
        frame_readiness_failure,
    } = result;
    let byte_length = image_data.len();
    let fnv1a64 = fnv1a64(&image_data);
    CaseRecord {
        name,
        status: "ok",
        error_type: None,
        error_message: None,
        pixel_width: Some(pixel_width),
        pixel_height: Some(pixel_height),
        byte_length: Some(byte_length),
        is_blank: Some(is_blank),
        sampled_rect_present: Some(sampled_rect_in_window.is_some()),
        fnv1a64: Some(fnv1a64),
        frame_readiness_failure,
    }
}

fn error_record(name: &'static str, error: &CaptureError) -> CaseRecord {
    let status = if matches!(error, CaptureError::PermissionDenied) {
        "permission_denied"
    } else {
        "error"
    };
    CaseRecord {
        name,
        status,
        error_type: Some(error_type(error)),
        error_message: Some(error.to_string()),
        pixel_width: None,
        pixel_height: None,
        byte_length: None,
        is_blank: None,
        sampled_rect_present: None,
        fnv1a64: None,
        frame_readiness_failure: None,
    }
}

fn error_type(error: &CaptureError) -> &'static str {
    match error {
        CaptureError::Message(_) => "message",
        CaptureError::Crop(_) => "crop",
        CaptureError::PermissionDenied => "permission_denied",
    }
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(FNV_OFFSET_BASIS, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(FNV_PRIME)
    })
}

fn overall_status(preflight_status: &str, cases: &[CaseRecord]) -> &'static str {
    let denied = preflight_status == "permission_denied"
        || cases.iter().any(|case| case.status == "permission_denied");
    if denied {
        return "permission_denied";
    }
    let failed = preflight_status == "error" || cases.iter().any(|case| case.status == "error");
    if failed { "error" } else { "ok" }
}

fn render_json(preflight: &PreflightRecord, cases: &[CaseRecord], overall: &str) -> String {
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str("  \"tool\": \"capture_conformance\",\n");
    out.push_str("  \"checksum_algorithm\": \"fnv1a64\",\n");
    out.push_str(&format!("  \"status\": \"{overall}\",\n"));
    out.push_str(&render_preflight(preflight));
    out.push_str(",\n  \"cases\": [\n");
    for (index, case) in cases.iter().enumerate() {
        if index > 0 {
            out.push_str(",\n");
        }
        out.push_str(&render_case(case));
    }
    out.push_str("\n  ]\n}");
    out
}

fn render_preflight(preflight: &PreflightRecord) -> String {
    format!(
        "  \"preflight\": {{\n    \"status\": \"{}\",\n    \"error_type\": {},\n    \"error_message\": {}\n  }}",
        preflight.status,
        nullable_str(preflight.error_type),
        nullable_str(preflight.error_message.as_deref()),
    )
}

fn render_case(case: &CaseRecord) -> String {
    let mut out = String::new();
    out.push_str("    {\n");
    out.push_str(&format!("      \"case\": \"{}\",\n", case.name));
    out.push_str(&format!("      \"status\": \"{}\",\n", case.status));
    out.push_str(&format!(
        "      \"error_type\": {},\n",
        nullable_str(case.error_type)
    ));
    out.push_str(&format!(
        "      \"error_message\": {},\n",
        nullable_str(case.error_message.as_deref())
    ));
    out.push_str(&format!(
        "      \"pixel_width\": {},\n",
        nullable_u32(case.pixel_width)
    ));
    out.push_str(&format!(
        "      \"pixel_height\": {},\n",
        nullable_u32(case.pixel_height)
    ));
    out.push_str(&format!(
        "      \"byte_length\": {},\n",
        nullable_usize(case.byte_length)
    ));
    out.push_str(&format!(
        "      \"is_blank\": {},\n",
        nullable_bool(case.is_blank)
    ));
    out.push_str(&format!(
        "      \"sampled_rect_present\": {},\n",
        nullable_bool(case.sampled_rect_present)
    ));
    out.push_str(&format!(
        "      \"fnv1a64\": {},\n",
        nullable_checksum(case.fnv1a64)
    ));
    out.push_str(&format!(
        "      \"frame_readiness_failure\": {}\n",
        nullable_str(case.frame_readiness_failure.as_deref())
    ));
    out.push_str("    }");
    out
}

fn nullable_str(value: Option<&str>) -> String {
    value.map_or_else(|| "null".to_owned(), json_string)
}

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_control() => {
                out.push_str(&format!("\\u{:04x}", u32::from(ch)));
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn nullable_u32(value: Option<u32>) -> String {
    value.map_or_else(|| "null".to_owned(), |number| number.to_string())
}

fn nullable_usize(value: Option<usize>) -> String {
    value.map_or_else(|| "null".to_owned(), |number| number.to_string())
}

fn nullable_bool(value: Option<bool>) -> String {
    value.map_or_else(|| "null".to_owned(), |flag| flag.to_string())
}

fn nullable_checksum(value: Option<u64>) -> String {
    value.map_or_else(
        || "null".to_owned(),
        |checksum| format!("\"{checksum:016x}\""),
    )
}

fn emit_json(json: &str, output: Option<&Path>) -> Result<(), String> {
    if let Some(path) = output {
        let body = format!("{json}\n");
        fs::write(path, body.as_bytes())
            .map_err(|error| format!("write {}: {error}", path.display()))?;
    }
    let mut stdout = io::stdout().lock();
    let result = stdout
        .write_all(json.as_bytes())
        .and_then(|()| stdout.write_all(b"\n"))
        .and_then(|()| stdout.flush());
    match result {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
        Err(error) => Err(format!("write stdout: {error}")),
    }
}

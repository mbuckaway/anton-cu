// SPDX-License-Identifier: LicenseRef-Proprietary

//! Golden-host RT158 live masked-auth-dialog conformance runner.
//!
//! Launched as the signed bundle `ca.buckaway.anton-cu.harness` (see
//! `scripts/auth-mask-conformance.sh`), it triggers a real System
//! authorization dialog with `osascript`, locates the SecurityAgent window
//! from the Quartz window list, captures the dialog-only window and the
//! same screen through `cu_macos::capture`, decodes the dialog JPEG and
//! evaluates the masking evidence. It prints only counts, flags, variances
//! and FNV-1a checksums; it never prints or stores image bytes. It kills the
//! trigger process before exit. See `docs/spikes/05-screencapturekit.md`.

use std::collections::BTreeSet;
use std::env::args_os;
use std::ffi::OsString;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use cu_core::screenshot::{CaptureError, CaptureMode, ScreenshotDetail, ScreenshotRequest};
use cu_macos::capture::conformance::{
    AuthDialogEvidence, AuthDialogWindow, auth_dialog_masked, auth_dialog_windows_on_screen,
    decode_jpeg_rgba, max_channel_variance,
};
use cu_macos::capture::preflight;
use serde_json::{Value, json};

const TOOL_NAME: &str = "auth_mask_conformance";
const HARNESS_BUNDLE: &str = "ca.buckaway.anton-cu.harness";
const DEFAULT_TIMEOUT_MS: u64 = 10_000;
const POLL_INTERVAL_MS: u64 = 150;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

struct Options {
    output: Option<PathBuf>,
    timeout_ms: u64,
}

struct TriggerGuard {
    child: Child,
}

impl Drop for TriggerGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => match writeln!(io::stderr(), "auth_mask_conformance: {message}") {
            Ok(()) | Err(_) => ExitCode::FAILURE,
        },
    }
}

fn run() -> Result<ExitCode, String> {
    let options = parse_args(args_os().skip(1))?;
    let document = evaluate(&options);
    let passed = document.get("auth_dialog_masked").and_then(Value::as_bool) == Some(true);
    let rendered = render_json(&document);
    emit_json(&rendered, options.output.as_deref())?;
    if passed {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::FAILURE)
    }
}

fn evaluate(options: &Options) -> Value {
    if let Err(error) = preflight() {
        return failure_document("permission_denied", error.to_string());
    }
    let baseline = baseline_window_ids();
    let _trigger = match spawn_trigger() {
        Ok(guard) => guard,
        Err(error) => return failure_document("error", error),
    };
    let window = match wait_for_auth_window(&baseline, options.timeout_ms) {
        Ok(Some(window)) => window,
        Ok(None) => {
            return failure_document(
                "dialog_not_found",
                "no auth dialog window appeared".to_owned(),
            );
        }
        Err(error) => return failure_document("error", error),
    };
    let dialog_capture = cu_macos::capture::capture(&dialog_request(window.window_id));
    let control_capture = cu_macos::capture::capture(&control_request());
    let (dialog_variance, dialog_record) = match &dialog_capture {
        Ok(result) => {
            let variance = decode_jpeg_rgba(&result.image_data)
                .ok()
                .and_then(|(_, _, pixels)| max_channel_variance(&pixels));
            let record = json!({
                "status": "ok",
                "pixel_width": result.pixel_width,
                "pixel_height": result.pixel_height,
                "byte_length": result.image_data.len(),
                "is_blank": result.is_blank,
                "fnv1a64": format!("{:016x}", fnv1a64(&result.image_data)),
                "masked_region_variance": variance,
            });
            (variance, record)
        }
        Err(error) => (None, error_capture_record(error)),
    };
    let control_record = match &control_capture {
        Ok(result) => json!({
            "status": "ok",
            "pixel_width": result.pixel_width,
            "pixel_height": result.pixel_height,
            "byte_length": result.image_data.len(),
            "is_blank": result.is_blank,
            "fnv1a64": format!("{:016x}", fnv1a64(&result.image_data)),
        }),
        Err(error) => error_capture_record(error),
    };
    let evidence = AuthDialogEvidence {
        control_captured: control_capture.is_ok(),
        control_non_blank: control_capture
            .as_ref()
            .is_ok_and(|result| !result.is_blank),
        dialog_captured: dialog_capture.is_ok(),
        dialog_is_blank: dialog_capture.as_ref().is_ok_and(|result| result.is_blank),
        masked_region_variance: dialog_variance,
    };
    let masked = auth_dialog_masked(&evidence);
    let status = if masked { "ok" } else { "error" };
    json!({
        "tool": TOOL_NAME,
        "harness_bundle": HARNESS_BUNDLE,
        "status": status,
        "auth_dialog_masked": masked,
        "dialog": {
            "found": true,
            "bundle_id": window.bundle_id,
            "window_id": window.window_id,
            "layer": window.layer,
        },
        "dialog_capture": dialog_record,
        "control_capture": control_record,
        "error": null,
    })
}

fn failure_document(status: &str, error: String) -> Value {
    json!({
        "tool": TOOL_NAME,
        "harness_bundle": HARNESS_BUNDLE,
        "status": status,
        "auth_dialog_masked": false,
        "dialog": {"found": false},
        "dialog_capture": null,
        "control_capture": null,
        "error": error,
    })
}

fn error_capture_record(error: &CaptureError) -> Value {
    let status = if matches!(error, CaptureError::PermissionDenied) {
        "permission_denied"
    } else {
        "error"
    };
    json!({
        "status": status,
        "error_type": error_type(error),
        "error_message": error.to_string(),
    })
}

fn error_type(error: &CaptureError) -> &'static str {
    match error {
        CaptureError::Message(_) => "message",
        CaptureError::Crop(_) => "crop",
        CaptureError::PermissionDenied => "permission_denied",
    }
}

fn spawn_trigger() -> Result<TriggerGuard, String> {
    let child = Command::new("/usr/bin/osascript")
        .args([
            "-e",
            "do shell script \"true\" with administrator privileges",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("spawn osascript failed: {error}"))?;
    Ok(TriggerGuard { child })
}

fn baseline_window_ids() -> BTreeSet<u32> {
    auth_dialog_windows_on_screen()
        .unwrap_or_default()
        .into_iter()
        .map(|window| window.window_id)
        .collect()
}

fn wait_for_auth_window(
    baseline: &BTreeSet<u32>,
    timeout_ms: u64,
) -> Result<Option<AuthDialogWindow>, String> {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        let found = auth_dialog_windows_on_screen().map_err(|error| error.to_string())?;
        if let Some(window) = found
            .into_iter()
            .find(|window| !baseline.contains(&window.window_id))
        {
            return Ok(Some(window));
        }
        if Instant::now() >= deadline {
            return Ok(None);
        }
        thread::sleep(Duration::from_millis(POLL_INTERVAL_MS));
    }
}

fn dialog_request(window_id: u32) -> ScreenshotRequest {
    ScreenshotRequest {
        mode: CaptureMode::WindowById,
        detail: ScreenshotDetail::Standard,
        window_id: Some(window_id),
        ..ScreenshotRequest::default()
    }
}

fn control_request() -> ScreenshotRequest {
    ScreenshotRequest {
        mode: CaptureMode::Display,
        detail: ScreenshotDetail::Standard,
        ..ScreenshotRequest::default()
    }
}

fn parse_args(mut args: impl Iterator<Item = OsString>) -> Result<Options, String> {
    let mut options = Options {
        output: None,
        timeout_ms: DEFAULT_TIMEOUT_MS,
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
            "--timeout-ms" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--timeout-ms needs a value".to_owned())?;
                let value = value
                    .into_string()
                    .map_err(|_| "--timeout-ms must be valid UTF-8".to_owned())?;
                options.timeout_ms = value
                    .parse::<u64>()
                    .map_err(|error| format!("invalid --timeout-ms '{value}': {error}"))?;
            }
            _ => return Err(format!("unknown argument: {arg}")),
        }
    }
    Ok(options)
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(FNV_OFFSET_BASIS, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(FNV_PRIME)
    })
}

fn render_json(document: &Value) -> String {
    serde_json::to_string_pretty(document).unwrap_or_else(|_| {
        format!("{{\"tool\":\"{TOOL_NAME}\",\"status\":\"error\",\"auth_dialog_masked\":false,\"error\":\"encode failed\"}}")
    })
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

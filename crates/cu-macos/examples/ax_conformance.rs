// SPDX-License-Identifier: LicenseRef-Proprietary

//! Golden-host real-AX conformance runner.
//!
//! Launched as the signed bundle `ca.buckaway.anton-cu.harness` (see
//! `scripts/ax-conformance.sh`), this captures one live application AX tree
//! through `MacApps` (`LiveObservation::system`) and runs the pure bounds in
//! `cu_macos::ax::conformance`. It prints only counts, depths, sizes and a
//! status; it never prints tree text or app data. See
//! `docs/spikes/17-observation-plane.md`.

use std::env::args_os;
use std::ffi::OsString;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use cu_core::config::env_value;
use cu_core::platform::{CaptureRequest, ObservationProvider};
use cu_core::tools::get_app_state::{LIMIT_DEFAULT, OFFSET_MIN};
use cu_macos::apps::MacApps;
use cu_macos::ax::conformance::{BoundCheck, PaginationArgs, check_snapshot};
use serde_json::{Value, json};

struct Options {
    output: Option<PathBuf>,
    target_pid: i32,
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => match writeln!(io::stderr(), "ax_conformance: {message}") {
            Ok(()) | Err(_) => ExitCode::FAILURE,
        },
    }
}

fn run() -> Result<ExitCode, String> {
    let options = parse_args(args_os().skip(1))?;
    let home = env_value("HOME").unwrap_or_else(|| "/".to_owned());
    let apps = MacApps::new(home);
    apps.prime_chromium_ax(options.target_pid);
    let document = capture_and_check(&apps, options.target_pid);
    let passed = document.get("status").and_then(Value::as_str) == Some("ok");
    let rendered = render_json(&document);
    emit_json(&rendered, options.output.as_deref())?;
    if passed {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::FAILURE)
    }
}

fn capture_and_check(apps: &MacApps, target_pid: i32) -> Value {
    if let Err(error) = apps.acquire_monitor(target_pid) {
        return failure_document(target_pid, error.to_string());
    }
    let request = CaptureRequest {
        pid: target_pid,
        window_id: None,
    };
    let snapshot = match apps.capture_snapshot(&request) {
        Ok(snapshot) => snapshot,
        Err(error) => return failure_document(target_pid, error.to_string()),
    };
    let report = check_snapshot(
        &snapshot,
        PaginationArgs {
            offset: OFFSET_MIN,
            limit: LIMIT_DEFAULT,
            snapshot_id: None,
        },
    );
    let status = if report.node_count == 0 {
        "empty_capture"
    } else if report.passed() {
        "ok"
    } else {
        "error"
    };
    json!({
        "tool": "ax_conformance",
        "harness_bundle": "ca.buckaway.anton-cu.harness",
        "status": status,
        "target_pid": target_pid,
        "node_count": report.node_count,
        "max_depth": report.max_depth,
        "payload_bytes": report.payload_bytes,
        "checks": render_checks(&report.checks),
        "failed_bounds": report.failed_bounds(),
        "error": Option::<String>::None,
    })
}

fn failure_document(target_pid: i32, error: String) -> Value {
    json!({
        "tool": "ax_conformance",
        "harness_bundle": "ca.buckaway.anton-cu.harness",
        "status": "error",
        "target_pid": target_pid,
        "node_count": 0,
        "max_depth": 0,
        "payload_bytes": 0,
        "checks": Vec::<Value>::new(),
        "failed_bounds": Vec::<&str>::new(),
        "error": error,
    })
}

fn render_checks(checks: &[BoundCheck]) -> Vec<Value> {
    checks
        .iter()
        .map(|check| {
            json!({
                "bound": check.bound,
                "passed": check.passed,
                "observed": check.observed,
                "rule": check.rule,
            })
        })
        .collect()
}

fn render_json(document: &Value) -> String {
    serde_json::to_string_pretty(document).unwrap_or_else(|_| {
        "{\"tool\":\"ax_conformance\",\"status\":\"error\",\"error\":\"encode failed\"}".to_owned()
    })
}

fn parse_args(mut args: impl Iterator<Item = OsString>) -> Result<Options, String> {
    let mut options = Options {
        output: None,
        target_pid: 0,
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
            "--target-pid" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--target-pid needs a pid".to_owned())?;
                let value = value
                    .into_string()
                    .map_err(|_| "--target-pid must be valid UTF-8".to_owned())?;
                options.target_pid = value
                    .parse::<i32>()
                    .map_err(|error| format!("invalid --target-pid '{value}': {error}"))?;
            }
            _ => return Err(format!("unknown argument: {arg}")),
        }
    }
    if options.target_pid <= 0 {
        return Err("--target-pid is required".to_owned());
    }
    Ok(options)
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

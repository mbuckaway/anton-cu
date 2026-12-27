// SPDX-License-Identifier: LicenseRef-Proprietary

//! Golden-host RT156 real-TCC re-identity probe.
//!
//! Launched as the signed bundle `ca.buckaway.anton-cu.harness` (see
//! `scripts/tcc-reidentity-conformance.sh`), it runs the two non-prompting
//! trust probes (`PermissionRuntime::system().probe`) and prints one JSON
//! object with the probe results, its own bundle id and CDHash when it runs
//! inside a `.app` bundle, and a status. It never prompts TCC and never
//! prints secrets or user data. It exits 0 once it wrote the JSON, whatever
//! the grant state; the conformance script classifies the pair.

use std::env::args_os;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use cu_macos::permissions::PermissionRuntime;
use objc2_foundation::{NSBundle, NSString};
use serde_json::{Value, json};

const TOOL_NAME: &str = "tcc_reidentity_probe";

struct Options {
    output: Option<PathBuf>,
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => match writeln!(io::stderr(), "tcc_reidentity_probe: {message}") {
            Ok(()) | Err(_) => ExitCode::FAILURE,
        },
    }
}

fn run() -> Result<ExitCode, String> {
    let options = parse_args(args_os().skip(1))?;
    let values = PermissionRuntime::system().probe();
    let status = if values.accessibility && values.screen_recording {
        "granted"
    } else {
        "missing"
    };
    let bundle = own_bundle();
    let bundle_id = bundle.as_deref().and_then(bundle_identifier);
    let cdhash = bundle.as_deref().and_then(bundle_cdhash);
    let document = json!({
        "tool": TOOL_NAME,
        "accessibility": values.accessibility,
        "screen_recording": values.screen_recording,
        "bundle_id": bundle_id,
        "cdhash": cdhash,
        "status": status,
    });
    let rendered = render_json(&document);
    emit_json(&rendered, options.output.as_deref())?;
    Ok(ExitCode::SUCCESS)
}

fn parse_args(mut args: impl Iterator<Item = OsString>) -> Result<Options, String> {
    let mut options = Options { output: None };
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
            _ => return Err(format!("unknown argument: {arg}")),
        }
    }
    Ok(options)
}

/// Return this executable's `.app` bundle when it runs from `Contents/MacOS`.
fn own_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let contents = exe.parent()?.parent()?;
    if contents.file_name()? != OsStr::new("Contents") {
        return None;
    }
    let app = contents.parent()?;
    if app.extension()? != OsStr::new("app") {
        return None;
    }
    Some(app.to_path_buf())
}

fn bundle_identifier(bundle: &Path) -> Option<String> {
    let text = bundle.to_str()?;
    let ns_bundle = NSBundle::bundleWithPath(&NSString::from_str(text))?;
    ns_bundle.bundleIdentifier().map(|value| value.to_string())
}

/// Read the bundle's CDHash from `codesign --display --verbose=3`.
fn bundle_cdhash(bundle: &Path) -> Option<String> {
    let output = Command::new("/usr/bin/codesign")
        .args(["--display", "--verbose=3", "--"])
        .arg(bundle)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stderr);
    parse_cdhash(&text)
}

fn parse_cdhash(output: &str) -> Option<String> {
    output
        .lines()
        .find_map(|line| line.strip_prefix("CDHash="))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn render_json(document: &Value) -> String {
    serde_json::to_string_pretty(document).unwrap_or_else(|_| {
        format!("{{\"tool\":\"{TOOL_NAME}\",\"status\":\"error\",\"error\":\"encode failed\"}}")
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

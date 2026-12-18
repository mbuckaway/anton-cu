// SPDX-License-Identifier: LicenseRef-Proprietary

//! Golden-host RE4 ENTRY conformance runner.
//!
//! Launched as the signed bundle `ca.buckaway.anton-cu.harness` (see
//! `scripts/input-conformance.sh`), this posts one harmless pid-scoped key
//! event to a synthetic observer app and records whether the observer saw it.
//! It never posts a global event, never prompts TCC and never reads or writes
//! user data. See `docs/spikes/06-input-injection.md` §ENTRY (RE4).

use std::env::args_os;
use std::fs;
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use cu_core::config::env_value;
use cu_core::platform::{EventBoundary, InputEvent, Permissions};
use cu_macos::apps::MacApps;
use cu_macos::input::MacInput;
use serde_json::{Value, json};

struct Options {
    output: Option<PathBuf>,
    observer_pid: i32,
    observer_log: PathBuf,
    timeout_ms: u64,
    captured: String,
    click: Option<(i32, i32)>,
}

struct CaseRecord {
    name: &'static str,
    event: &'static str,
    posted: bool,
    post_error: Option<String>,
    observed: bool,
    events: Vec<Value>,
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => match writeln!(io::stderr(), "input_conformance: {message}") {
            Ok(()) | Err(_) => ExitCode::FAILURE,
        },
    }
}

fn run() -> Result<ExitCode, String> {
    let options = parse_args(args_os().skip(1))?;
    let home = env_value("HOME").unwrap_or_else(|| "/".to_owned());
    let apps = MacApps::new(home);
    let permissions = apps.status();
    let input = MacInput::new();
    let baseline = fs::metadata(&options.observer_log)
        .map(|meta| meta.len())
        .unwrap_or(0);

    let mut cases = Vec::new();
    let key = InputEvent::Key { code: 0 };
    let key_post = input.post_to_pid(options.observer_pid, &key);
    cases.push(collect_case(
        "key",
        "Key{code:0}",
        key_post,
        &options,
        baseline,
    ));

    if let Some((x, y)) = options.click {
        let click = InputEvent::click(x, y);
        let click_post = input.post_to_pid(options.observer_pid, &click);
        let click_baseline = fs::metadata(&options.observer_log)
            .map(|meta| meta.len())
            .unwrap_or(baseline);
        cases.push(collect_case(
            "click",
            "Click{x,y}",
            click_post,
            &options,
            click_baseline,
        ));
    }

    let all_observed = cases.iter().all(|case| case.observed);
    let overall = if all_observed {
        "ok"
    } else if permissions.accessibility {
        "failed"
    } else {
        "refused"
    };
    let document = json!({
        "kind": "re4-entry-conformance",
        "captured": options.captured,
        "oracle": "cu-macos MacInput::post_to_pid (CGEventPostToPid)",
        "harness_bundle": "ca.buckaway.anton-cu.harness",
        "observer_pid": options.observer_pid,
        "permissions": {
            "accessibility": permissions.accessibility,
            "screen_recording": permissions.screen_recording,
        },
        "cases": cases
            .iter()
            .map(|case| json!({
                "name": case.name,
                "event": case.event,
                "posted": case.posted,
                "post_error": case.post_error,
                "observed": case.observed,
                "events": case.events,
            }))
            .collect::<Vec<Value>>(),
        "overall": overall,
        "honest_scope": "pid-scoped key event only; no global post; grants follow the LaunchServices-launched signed bundle",
    });
    let rendered = serde_json::to_string_pretty(&document)
        .map_err(|error| format!("encode result failed: {error}"))?;
    emit(&rendered, options.output.as_deref())?;
    if overall == "ok" {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::FAILURE)
    }
}

fn collect_case(
    name: &'static str,
    event: &'static str,
    result: Result<(), cu_core::platform::PlatformError>,
    options: &Options,
    baseline: u64,
) -> CaseRecord {
    let (posted, post_error) = match result {
        Ok(()) => (true, None),
        Err(error) => (false, Some(format!("{error:?}"))),
    };
    let events = if posted {
        wait_events(&options.observer_log, baseline, options.timeout_ms)
    } else {
        Vec::new()
    };
    CaseRecord {
        name,
        event,
        posted,
        post_error,
        observed: !events.is_empty(),
        events,
    }
}

fn wait_events(log: &Path, baseline: u64, timeout_ms: u64) -> Vec<Value> {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        let events = read_events(log, baseline);
        if !events.is_empty() || Instant::now() >= deadline {
            return events;
        }
        thread::sleep(Duration::from_millis(25));
    }
}

fn read_events(log: &Path, baseline: u64) -> Vec<Value> {
    let mut file = match fs::File::open(log) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Vec::new(),
        Err(_) => return Vec::new(),
    };
    let mut content = String::new();
    if file.read_to_string(&mut content).is_err() {
        return Vec::new();
    }
    if (content.len() as u64) <= baseline {
        return Vec::new();
    }
    let start = usize::try_from(baseline).unwrap_or(0).min(content.len());
    content[start..]
        .lines()
        .filter(|line| line.contains("\"event\":\"nsevent\""))
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .collect()
}

fn emit(rendered: &str, output: Option<&Path>) -> Result<(), String> {
    match output {
        Some(path) => fs::write(path, format!("{rendered}\n"))
            .map_err(|error| format!("write result failed: {error}")),
        None => writeln!(io::stdout(), "{rendered}")
            .map_err(|error| format!("write stdout failed: {error}")),
    }
}

fn parse_args(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<Options, String> {
    let mut options = Options {
        output: None,
        observer_pid: 0,
        observer_log: PathBuf::new(),
        timeout_ms: 3000,
        captured: "unknown".to_owned(),
        click: None,
    };
    while let Some(raw) = args.next() {
        let arg = raw
            .into_string()
            .map_err(|_| "arguments must be valid UTF-8".to_owned())?;
        match arg.as_str() {
            "--output" => {
                let value = next_value(&mut args, "--output")?;
                options.output = Some(PathBuf::from(value));
            }
            "--observer-pid" => {
                let value = next_value(&mut args, "--observer-pid")?;
                options.observer_pid = value
                    .parse::<i32>()
                    .map_err(|error| format!("invalid --observer-pid: {error}"))?;
            }
            "--observer-log" => {
                let value = next_value(&mut args, "--observer-log")?;
                options.observer_log = PathBuf::from(value);
            }
            "--timeout-ms" => {
                let value = next_value(&mut args, "--timeout-ms")?;
                options.timeout_ms = value
                    .parse::<u64>()
                    .map_err(|error| format!("invalid --timeout-ms: {error}"))?;
            }
            "--captured" => {
                options.captured = next_value(&mut args, "--captured")?;
            }
            "--click" => {
                let x = next_value(&mut args, "--click")?
                    .parse::<i32>()
                    .map_err(|error| format!("invalid click x: {error}"))?;
                let y = next_value(&mut args, "--click")?
                    .parse::<i32>()
                    .map_err(|error| format!("invalid click y: {error}"))?;
                options.click = Some((x, y));
            }
            _ => return Err(format!("unknown argument: {arg}")),
        }
    }
    if options.observer_pid <= 0 {
        return Err("--observer-pid is required".to_owned());
    }
    if options.observer_log.as_os_str().is_empty() {
        return Err("--observer-log is required".to_owned());
    }
    Ok(options)
}

fn next_value(
    args: &mut impl Iterator<Item = std::ffi::OsString>,
    flag: &str,
) -> Result<String, String> {
    args.next()
        .ok_or_else(|| format!("{flag} needs a value"))?
        .into_string()
        .map_err(|_| format!("{flag} value must be valid UTF-8"))
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! Golden-host RT159 signed-peer conformance client.
//!
//! Runs as a signed bundle whose `CFBundleIdentifier` is
//! `io.github.mbuckaway.anton-cu` (see `scripts/signed-peer-conformance.sh`),
//! performs the `ANTON-CU-UDS-1` `hello` handshake against a temporary
//! signed service socket, then sends one `preview.get` admin request to
//! report the peer tier. It prints only acceptance flags, the tier and its
//! own bundle identity; it never prints the runtime token, session ids or
//! image bytes. It exits 0 once it wrote the JSON object, whatever the gate
//! outcome; the conformance script classifies the signed/unsigned pair.

use std::env::args_os;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Duration;

use objc2_foundation::{NSBundle, NSString};
use serde_json::{Value, json};

const TOOL_NAME: &str = "signed_peer_client";
const PROTOCOL: &str = "ANTON-CU-UDS-1";
const MAX_FRAME_BYTES: usize = 8_388_608;
const DEFAULT_TIMEOUT_MS: u64 = 5_000;

struct Options {
    socket: PathBuf,
    token: PathBuf,
    output: Option<PathBuf>,
    timeout_ms: u64,
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => match writeln!(io::stderr(), "signed_peer_client: {message}") {
            Ok(()) | Err(_) => ExitCode::FAILURE,
        },
    }
}

fn run() -> Result<ExitCode, String> {
    let options = parse_args(args_os().skip(1))?;
    let document = exchange(&options);
    let rendered = serde_json::to_string_pretty(&document).unwrap_or_else(|_| {
        format!("{{\"tool\":\"{TOOL_NAME}\",\"status\":\"error\",\"error\":\"encode failed\"}}")
    });
    emit_json(&rendered, options.output.as_deref())?;
    Ok(ExitCode::SUCCESS)
}

fn exchange(options: &Options) -> Value {
    let token = match fs::read_to_string(&options.token) {
        Ok(token) if !token.is_empty() => token,
        Ok(_) => return client_error("the runtime token file is empty"),
        Err(error) => {
            return client_error(&format!(
                "cannot read token {}: {error}",
                options.token.display()
            ));
        }
    };
    let mut stream = match UnixStream::connect(&options.socket) {
        Ok(stream) => stream,
        Err(error) => {
            return client_error(&format!(
                "cannot connect to {}: {error}",
                options.socket.display()
            ));
        }
    };
    let timeout = Duration::from_millis(options.timeout_ms);
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let hello = json!({
        "type": "hello",
        "id": 1,
        "protocol": PROTOCOL,
        "versions": [1],
        "token": token,
        "client_name": "anton-cu-signed-peer-conformance",
    });
    let reply = match send_frame(&mut stream, &hello) {
        Ok(()) => match read_frame(&mut stream) {
            Ok(reply) => reply,
            Err(error) => return client_error(&error),
        },
        Err(error) if is_peer_closed(error.kind()) => None,
        Err(error) => return client_error(&format!("send hello: {error}")),
    };
    let Some(reply) = reply else {
        return outcome(
            false,
            false,
            None,
            None,
            Some("peer closed with no hello reply"),
        );
    };
    let hello_ok = reply.get("ok").and_then(Value::as_bool) == Some(true);
    if !hello_ok {
        return outcome(
            false,
            true,
            None,
            None,
            reply
                .get("error")
                .and_then(Value::as_str)
                .or(Some("hello refused")),
        );
    }
    let session_id = match reply.get("session_id").and_then(Value::as_str) {
        Some(session_id) => session_id,
        None => return client_error("hello reply carried no session_id"),
    };
    let admin = json!({
        "type": "admin",
        "id": 2,
        "admin_version": 1,
        "op": "preview.get",
        "session_id": session_id,
        "args": {"session_id": "signed-peer-conformance"},
    });
    let admin_reply = match send_frame(&mut stream, &admin) {
        Ok(()) => match read_frame(&mut stream) {
            Ok(reply) => reply,
            Err(error) => return client_error(&error),
        },
        Err(error) if is_peer_closed(error.kind()) => None,
        Err(error) => return client_error(&format!("send admin: {error}")),
    };
    let Some(admin_reply) = admin_reply else {
        return outcome(
            true,
            true,
            Some("none"),
            Some(false),
            Some("peer closed before admin reply"),
        );
    };
    let admin_ok = admin_reply.get("ok").and_then(Value::as_bool) == Some(true);
    if admin_ok {
        return outcome(true, true, Some("admin"), Some(true), None);
    }
    let error_text = admin_reply
        .get("error")
        .and_then(Value::as_str)
        .unwrap_or("admin request refused");
    let tier = if error_text.contains("admin-tier") {
        "tool"
    } else {
        "none"
    };
    outcome(true, true, Some(tier), Some(false), Some(error_text))
}

fn outcome(
    hello_ok: bool,
    reply_received: bool,
    peer_tier: Option<&str>,
    admin_ok: Option<bool>,
    error: Option<&str>,
) -> Value {
    let bundle = own_bundle();
    let bundle_id = bundle.as_deref().and_then(bundle_identifier);
    let cdhash = bundle.as_deref().and_then(bundle_cdhash);
    json!({
        "tool": TOOL_NAME,
        "status": if hello_ok { "accepted" } else { "rejected" },
        "hello_ok": hello_ok,
        "reply_received": reply_received,
        "peer_tier": peer_tier,
        "admin_ok": admin_ok,
        "bundle_id": bundle_id,
        "cdhash": cdhash,
        "error": error,
    })
}

fn client_error(error: &str) -> Value {
    let bundle = own_bundle();
    let bundle_id = bundle.as_deref().and_then(bundle_identifier);
    let cdhash = bundle.as_deref().and_then(bundle_cdhash);
    json!({
        "tool": TOOL_NAME,
        "status": "error",
        "hello_ok": false,
        "reply_received": false,
        "peer_tier": null,
        "admin_ok": null,
        "bundle_id": bundle_id,
        "cdhash": cdhash,
        "error": error,
    })
}

fn is_peer_closed(kind: ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::BrokenPipe
            | ErrorKind::ConnectionReset
            | ErrorKind::ConnectionAborted
            | ErrorKind::UnexpectedEof
    )
}

fn send_frame(stream: &mut UnixStream, value: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(value).map_err(io::Error::other)?;
    let length = u32::try_from(body.len())
        .map_err(|_| io::Error::new(ErrorKind::InvalidData, "frame body too large"))?;
    stream.write_all(&length.to_le_bytes())?;
    stream.write_all(&body)?;
    stream.flush()
}

fn read_frame(stream: &mut UnixStream) -> Result<Option<Value>, String> {
    let mut header = [0_u8; 4];
    match stream.read_exact(&mut header) {
        Ok(()) => {}
        Err(error) if is_peer_closed(error.kind()) || error.kind() == ErrorKind::UnexpectedEof => {
            return Ok(None);
        }
        Err(error) => return Err(format!("read header: {error}")),
    }
    let length = u32::from_le_bytes(header) as usize;
    if length == 0 || length > MAX_FRAME_BYTES {
        return Err(format!("invalid frame length: {length}"));
    }
    let mut body = vec![0_u8; length];
    match stream.read_exact(&mut body) {
        Ok(()) => {}
        Err(error) if is_peer_closed(error.kind()) => return Ok(None),
        Err(error) => return Err(format!("read body: {error}")),
    }
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|error| format!("decode reply: {error}"))
}

fn parse_args(mut args: impl Iterator<Item = OsString>) -> Result<Options, String> {
    let mut socket = None;
    let mut token = None;
    let mut output = None;
    let mut timeout_ms = DEFAULT_TIMEOUT_MS;
    while let Some(raw) = args.next() {
        let arg = raw
            .into_string()
            .map_err(|_| "arguments must be valid UTF-8".to_owned())?;
        match arg.as_str() {
            "--socket" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--socket needs a path".to_owned())?;
                socket = Some(PathBuf::from(value));
            }
            "--token" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--token needs a path".to_owned())?;
                token = Some(PathBuf::from(value));
            }
            "--output" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--output needs a path".to_owned())?;
                output = Some(PathBuf::from(value));
            }
            "--timeout-ms" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--timeout-ms needs a value".to_owned())?;
                let value = value
                    .into_string()
                    .map_err(|_| "--timeout-ms must be valid UTF-8".to_owned())?;
                timeout_ms = value
                    .parse::<u64>()
                    .map_err(|error| format!("invalid --timeout-ms '{value}': {error}"))?;
            }
            _ => return Err(format!("unknown argument: {arg}")),
        }
    }
    Ok(Options {
        socket: socket.ok_or_else(|| "--socket is required".to_owned())?,
        token: token.ok_or_else(|| "--token is required".to_owned())?,
        output,
        timeout_ms,
    })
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
    text.lines()
        .find_map(|line| line.strip_prefix("CDHash="))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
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

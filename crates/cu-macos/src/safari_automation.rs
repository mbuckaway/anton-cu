// SPDX-License-Identifier: LicenseRef-Proprietary

//! The user-initiated Safari automation probe (RT113, RD-15/R-120).
//!
//! `probe` reads the plist hint first: a missing or `false` value is
//! `Not verified`, never off. Only a `true` hint spawns `/usr/bin/safaridriver
//! -p 0`, polls `GET /status`, sends `POST /session` with the Safari
//! capability body, classifies the answer and always terminates the driver.
//! The module holds the single `TcpStream` allow (RD-15): the probe is the only
//! TCP client and it binds nothing.

#![allow(clippy::disallowed_types)] // RD-15: the only TcpStream client is the user-initiated probe to the service's own safaridriver child

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::Value;

/// The safaridriver program path.
pub const SAFARIDRIVER_PROGRAM: &str = "/usr/bin/safaridriver";

/// The `POST /session` body with the Safari capability.
pub const PROBE_BODY: &str = "{\"capabilities\":{\"alwaysMatch\":{\"browserName\":\"safari\"}}}";

/// The five UI status strings of the Dashboard line (`UI-COPY-DECK.md` §4.1).
pub const STATUS_LABELS: [&str; 5] = [
    "Not verified",
    "Checking…",
    "Disabled",
    "Enabled",
    "Unknown",
];

/// The in-flight label while the probe runs.
pub const CHECKING_LABEL: &str = STATUS_LABELS[1];

/// The prefix of the driver status-line port parse.
const PORT_LINE_LIMIT: Duration = Duration::from_secs(3);

/// One classified probe outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeState {
    /// No probe has run, or the plist hint is missing or false.
    NotVerified,
    /// The driver returned the Allow remote automation gate message.
    Disabled,
    /// The driver returned a session id.
    Enabled,
    /// A timeout, spawn failure or any other answer.
    Unknown,
}

impl ProbeState {
    /// Return the wire state string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotVerified => "not_verified",
            Self::Disabled => "disabled",
            Self::Enabled => "enabled",
            Self::Unknown => "unknown",
        }
    }

    /// Return the UI status label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::NotVerified => STATUS_LABELS[0],
            Self::Disabled => STATUS_LABELS[2],
            Self::Enabled => STATUS_LABELS[3],
            Self::Unknown => STATUS_LABELS[4],
        }
    }
}

/// One HTTP request to the driver on its ephemeral loopback port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeRequest {
    /// The HTTP method.
    pub method: String,
    /// The request path.
    pub path: String,
    /// The optional JSON body.
    pub body: Option<String>,
}

impl ProbeRequest {
    /// Build a request.
    #[must_use]
    pub fn new(method: &str, path: &str, body: Option<&str>) -> Self {
        Self {
            method: method.to_owned(),
            path: path.to_owned(),
            body: body.map(str::to_owned),
        }
    }
}

/// One captured HTTP response from the driver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeResponse {
    /// The HTTP status code.
    pub status: u16,
    /// The response body.
    pub body: String,
}

/// A typed probe transport failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeError {
    /// The driver did not start or did not report its port.
    Start,
    /// The request timed out.
    Timeout,
    /// The loopback connection failed.
    Transport,
}

/// The probe I/O boundary; unit tests replace it with a mock.
#[cfg_attr(test, mockall::automock)]
pub trait ProbeIo {
    /// Return the plist hint: `Some(true)`, `Some(false)` or `None`.
    fn plist_hint(&mut self) -> Option<bool>;

    /// Spawn the driver and return its chosen port.
    ///
    /// # Errors
    ///
    /// Return [`ProbeError::Start`] when the driver cannot spawn or report a port.
    fn start_driver(&mut self) -> Result<u16, ProbeError>;

    /// Send one request to the running driver.
    ///
    /// # Errors
    ///
    /// Return [`ProbeError`] on timeout or transport failure.
    fn request(&mut self, request: ProbeRequest) -> Result<ProbeResponse, ProbeError>;

    /// Terminate the driver child; called on every started path.
    fn terminate_driver(&mut self);
}

/// The timing of the probe poll and request deadlines.
#[derive(Debug, Clone, Copy)]
pub struct ProbeTiming {
    /// The maximum number of `GET /status` attempts.
    pub poll_attempts: u32,
    /// The wait between `GET /status` attempts.
    pub poll_interval: Duration,
    /// The timeout for each HTTP request.
    pub request_timeout: Duration,
}

impl ProbeTiming {
    /// The production timing: 30 polls at 100 ms, about 3 s total.
    pub const SYSTEM: Self = Self {
        poll_attempts: 30,
        poll_interval: Duration::from_millis(100),
        request_timeout: Duration::from_secs(30),
    };
}

impl Default for ProbeTiming {
    fn default() -> Self {
        Self::SYSTEM
    }
}

/// Run the probe over an injected I/O boundary.
pub fn probe(io: &mut impl ProbeIo, timing: &ProbeTiming, sleep: &dyn Fn(Duration)) -> ProbeState {
    if io.plist_hint() != Some(true) {
        return ProbeState::NotVerified;
    }
    if io.start_driver().is_err() {
        return ProbeState::Unknown;
    }
    let state = probe_started(io, timing, sleep);
    io.terminate_driver();
    state
}

fn probe_started(
    io: &mut impl ProbeIo,
    timing: &ProbeTiming,
    sleep: &dyn Fn(Duration),
) -> ProbeState {
    if !wait_ready(io, timing, sleep) {
        return ProbeState::Unknown;
    }
    let request = ProbeRequest::new("POST", "/session", Some(PROBE_BODY));
    let Ok(response) = io.request(request) else {
        return ProbeState::Unknown;
    };
    classify_session(io, &response)
}

fn wait_ready(io: &mut impl ProbeIo, timing: &ProbeTiming, sleep: &dyn Fn(Duration)) -> bool {
    let mut attempts = 0_u32;
    while attempts < timing.poll_attempts {
        attempts = attempts.saturating_add(1);
        let request = ProbeRequest::new("GET", "/status", None);
        if let Ok(response) = io.request(request) {
            if (200..300).contains(&response.status) {
                return true;
            }
        }
        if attempts < timing.poll_attempts {
            sleep(timing.poll_interval);
        }
    }
    false
}

fn classify_session(io: &mut impl ProbeIo, response: &ProbeResponse) -> ProbeState {
    if (200..300).contains(&response.status) {
        let Some(session_id) = session_id(&response.body) else {
            return ProbeState::Unknown;
        };
        let delete = ProbeRequest::new("DELETE", &format!("/session/{session_id}"), None);
        let _ = io.request(delete);
        return ProbeState::Enabled;
    }
    if is_allow_remote_automation_gate(&response.body) {
        ProbeState::Disabled
    } else {
        ProbeState::Unknown
    }
}

fn session_id(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    let candidate = value
        .pointer("/value/sessionId")
        .and_then(Value::as_str)
        .or_else(|| value.get("sessionId").and_then(Value::as_str));
    candidate
        .filter(|session| !session.is_empty())
        .map(str::to_owned)
}

fn is_allow_remote_automation_gate(body: &str) -> bool {
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return false;
    };
    let error = value.pointer("/value/error").and_then(Value::as_str);
    let message = value.pointer("/value/message").and_then(Value::as_str);
    error == Some("session not created")
        && message.is_some_and(|text| {
            text.to_ascii_lowercase()
                .contains("allow remote automation")
        })
}

/// Parse one driver output line for its chosen port.
#[must_use]
pub fn parse_port_line(line: &str) -> Option<u16> {
    let lower = line.to_ascii_lowercase();
    let index = lower.find("port")?;
    let rest = line.get(index + 4..)?;
    let digits: String = rest
        .chars()
        .skip_while(|ch| !ch.is_ascii_digit())
        .take_while(|ch| ch.is_ascii_digit())
        .collect();
    let port = digits.parse::<u16>().ok()?;
    (port != 0).then_some(port)
}

/// Parse one raw HTTP/1.1 response into its status code and body.
#[must_use]
pub fn parse_http_response(raw: &str) -> Option<(u16, String)> {
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((raw, ""));
    let status_line = head.lines().next()?;
    let mut parts = status_line.split_whitespace();
    let _version = parts.next()?;
    let status = parts.next()?.parse::<u16>().ok()?;
    Some((status, body.to_owned()))
}

/// Run the system probe against `home/Library/WebDriver/com.apple.Safari.plist`.
#[must_use]
pub fn probe_system(home: &Path, timing: &ProbeTiming) -> ProbeState {
    let plist = home
        .join("Library")
        .join("WebDriver")
        .join("com.apple.Safari.plist");
    let mut io = SystemProbeIo::new(plist, timing.request_timeout);
    probe(&mut io, timing, &thread::sleep)
}

struct SystemProbeIo {
    plist_path: PathBuf,
    program: PathBuf,
    child: Option<Child>,
    reader: Option<JoinHandle<()>>,
    port: Option<u16>,
    request_timeout: Duration,
    port_timeout: Duration,
}

impl SystemProbeIo {
    fn new(plist_path: PathBuf, request_timeout: Duration) -> Self {
        Self::with_program(
            plist_path,
            request_timeout,
            PathBuf::from(SAFARIDRIVER_PROGRAM),
        )
    }

    fn with_program(plist_path: PathBuf, request_timeout: Duration, program: PathBuf) -> Self {
        Self::with_config(plist_path, request_timeout, program, PORT_LINE_LIMIT)
    }

    fn with_config(
        plist_path: PathBuf,
        request_timeout: Duration,
        program: PathBuf,
        port_timeout: Duration,
    ) -> Self {
        Self {
            plist_path,
            program,
            child: None,
            reader: None,
            port: None,
            request_timeout,
            port_timeout,
        }
    }

    fn read_hint(&self) -> Option<bool> {
        let bytes = std::fs::read(&self.plist_path).ok()?;
        crate::ffi::plist_bool(&bytes, "AllowRemoteAutomation")
    }

    fn spawn_driver(&mut self) -> Result<u16, ProbeError> {
        let mut child = Command::new(&self.program)
            .args(["-p", "0"])
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| ProbeError::Start)?;
        let stderr = child.stderr.take().ok_or(ProbeError::Start)?;
        let (sender, receiver) = channel::<String>();
        let handle = thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        match wait_for_port(&receiver, self.port_timeout) {
            Some(port) => {
                self.child = Some(child);
                self.reader = Some(handle);
                self.port = Some(port);
                Ok(port)
            }
            None => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = handle.join();
                Err(ProbeError::Start)
            }
        }
    }

    fn send_request(&mut self, request: &ProbeRequest) -> Result<ProbeResponse, ProbeError> {
        let port = self.port.ok_or(ProbeError::Transport)?;
        let address = SocketAddr::from(([127, 0, 0, 1], port));
        let mut stream = TcpStream::connect_timeout(&address, self.request_timeout)
            .map_err(|error| classify_io_error(&error))?;
        let _ = stream.set_read_timeout(Some(self.request_timeout));
        let _ = stream.set_write_timeout(Some(self.request_timeout));
        let body = request.body.as_deref().unwrap_or("");
        let raw_request = format!(
            "{} {} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            request.method,
            request.path,
            body.len(),
            body
        );
        stream
            .write_all(raw_request.as_bytes())
            .map_err(|error| classify_io_error(&error))?;
        stream.flush().map_err(|error| classify_io_error(&error))?;
        let mut raw = String::new();
        stream
            .read_to_string(&mut raw)
            .map_err(|error| classify_io_error(&error))?;
        let (status, body) = parse_http_response(&raw).ok_or(ProbeError::Transport)?;
        Ok(ProbeResponse { status, body })
    }

    fn stop_driver(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(handle) = self.reader.take() {
            let _ = handle.join();
        }
        self.port = None;
    }
}

impl ProbeIo for SystemProbeIo {
    fn plist_hint(&mut self) -> Option<bool> {
        self.read_hint()
    }

    fn start_driver(&mut self) -> Result<u16, ProbeError> {
        self.spawn_driver()
    }

    fn request(&mut self, request: ProbeRequest) -> Result<ProbeResponse, ProbeError> {
        self.send_request(&request)
    }

    fn terminate_driver(&mut self) {
        self.stop_driver();
    }
}

fn wait_for_port(receiver: &Receiver<String>, limit: Duration) -> Option<u16> {
    let deadline = Instant::now() + limit;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return None;
        }
        match receiver.recv_timeout(remaining) {
            Ok(line) => {
                if let Some(port) = parse_port_line(&line) {
                    return Some(port);
                }
            }
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return None,
        }
    }
}

fn classify_io_error(error: &std::io::Error) -> ProbeError {
    if matches!(
        error.kind(),
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
    ) {
        ProbeError::Timeout
    } else {
        ProbeError::Transport
    }
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: MIT

//! The user-initiated Safari automation probe (RT113, RD-15/R-120).
//!
//! The probe is Full Disk Access free: it never reads Safari's WebDriver
//! plist. It picks a free loopback port, spawns `/usr/bin/safaridriver -p
//! <port>`, polls `GET /status`, sends `POST /session` with the Safari
//! capability body, classifies the answer and always terminates the driver.
//! Driver stderr is captured so a driver that exits because Safari automation
//! is not enabled classifies as `Disabled`, not `Unknown`.
//!
//! The module holds the single `TcpStream` allow (RD-15): the probe is the only
//! TCP client. The one `TcpListener` in the module is a short-lived bind to
//! port 0 used only to pick the free loopback port; it is dropped before the
//! driver spawns and never accepts a connection.

#![allow(clippy::disallowed_types)] // RD-15: the probe's own safaridriver child on loopback; the one TcpListener picks a free port and is dropped before spawn

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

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

/// The maximum stderr bytes retained from the driver for failure classification.
const STDERR_LIMIT_BYTES: usize = 4096;

/// One classified probe outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeState {
    /// No probe has run yet.
    NotVerified,
    /// The driver reported that Safari automation is not enabled.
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
    /// The driver did not start or the loopback port could not be picked.
    Start,
    /// The request timed out.
    Timeout,
    /// The loopback connection failed.
    Transport,
    /// The driver reported that Safari automation is not enabled.
    NotEnabled,
}

/// Return whether driver stderr says Safari automation is not enabled.
///
/// The driver reports an unconfigured Safari with messages such as "Could not
/// launch the Safari app because it is not configured correctly", a request to
/// "Pass the '--enable' flag" or an authentication failure.
#[must_use]
pub fn is_not_enabled_stderr(stderr: &str) -> bool {
    let lower = stderr.to_ascii_lowercase();
    [
        "not configured",
        "could not launch",
        "--enable",
        "authenticat",
        "allow remote automation",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

/// The probe I/O boundary; unit tests replace it with a mock.
#[cfg_attr(test, mockall::automock)]
pub trait ProbeIo {
    /// Pick a free loopback port, spawn the driver on it and return the port.
    ///
    /// # Errors
    ///
    /// Return [`ProbeError::Start`] when the port cannot be picked or the
    /// driver cannot spawn, and [`ProbeError::NotEnabled`] when the driver
    /// exits with a not-enabled stderr message.
    fn start_driver(&mut self) -> Result<u16, ProbeError>;

    /// Send one request to the running driver.
    ///
    /// # Errors
    ///
    /// Return [`ProbeError`] on timeout or transport failure, and
    /// [`ProbeError::NotEnabled`] when the driver exited with a not-enabled
    /// stderr message.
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
    match io.start_driver() {
        Ok(_) => {}
        Err(ProbeError::NotEnabled) => return ProbeState::Disabled,
        Err(_) => return ProbeState::Unknown,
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
    match wait_ready(io, timing, sleep) {
        Ok(()) => {}
        Err(ProbeError::NotEnabled) => return ProbeState::Disabled,
        Err(_) => return ProbeState::Unknown,
    }
    let request = ProbeRequest::new("POST", "/session", Some(PROBE_BODY));
    let response = match io.request(request) {
        Ok(response) => response,
        Err(ProbeError::NotEnabled) => return ProbeState::Disabled,
        Err(_) => return ProbeState::Unknown,
    };
    classify_session(io, &response)
}

fn wait_ready(
    io: &mut impl ProbeIo,
    timing: &ProbeTiming,
    sleep: &dyn Fn(Duration),
) -> Result<(), ProbeError> {
    let mut attempts = 0_u32;
    while attempts < timing.poll_attempts {
        attempts = attempts.saturating_add(1);
        let request = ProbeRequest::new("GET", "/status", None);
        match io.request(request) {
            Ok(response) if (200..300).contains(&response.status) => return Ok(()),
            Err(ProbeError::NotEnabled) => return Err(ProbeError::NotEnabled),
            Ok(_) | Err(_) => {}
        }
        if attempts < timing.poll_attempts {
            sleep(timing.poll_interval);
        }
    }
    Err(ProbeError::Timeout)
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

/// Run the system probe against `/usr/bin/safaridriver`.
///
/// The probe never reads Safari's WebDriver plist, so it needs no Full Disk
/// Access grant.
#[must_use]
pub fn probe_system(timing: &ProbeTiming) -> ProbeState {
    let mut io = SystemProbeIo::new(timing.request_timeout);
    probe(&mut io, timing, &thread::sleep)
}

/// Pick a free loopback port by binding port 0 and dropping the listener
/// before the driver spawns.
fn free_loopback_port() -> Result<u16, ProbeError> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).map_err(|_| ProbeError::Start)?;
    let port = listener.local_addr().map_err(|_| ProbeError::Start)?.port();
    drop(listener);
    if port == 0 {
        return Err(ProbeError::Start);
    }
    Ok(port)
}

struct SystemProbeIo {
    program: PathBuf,
    child: Option<Child>,
    reader: Option<JoinHandle<()>>,
    stderr: Arc<Mutex<String>>,
    port: Option<u16>,
    request_timeout: Duration,
}

impl SystemProbeIo {
    fn new(request_timeout: Duration) -> Self {
        Self::with_program(request_timeout, PathBuf::from(SAFARIDRIVER_PROGRAM))
    }

    fn with_program(request_timeout: Duration, program: PathBuf) -> Self {
        Self {
            program,
            child: None,
            reader: None,
            stderr: Arc::new(Mutex::new(String::new())),
            port: None,
            request_timeout,
        }
    }

    fn spawn_driver(&mut self) -> Result<u16, ProbeError> {
        let port = free_loopback_port()?;
        self.stderr
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        let mut child = Command::new(&self.program)
            .args(["-p", &port.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| ProbeError::Start)?;
        let Some(stderr) = child.stderr.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(ProbeError::Start);
        };
        let buffer = Arc::clone(&self.stderr);
        let handle = thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                let mut guard = buffer.lock().unwrap_or_else(PoisonError::into_inner);
                if guard.len() < STDERR_LIMIT_BYTES {
                    guard.push_str(&line);
                    guard.push('\n');
                }
            }
        });
        self.child = Some(child);
        self.reader = Some(handle);
        self.port = Some(port);
        Ok(port)
    }

    fn send_request(&mut self, request: &ProbeRequest) -> Result<ProbeResponse, ProbeError> {
        if self.not_enabled_after_exit() {
            return Err(ProbeError::NotEnabled);
        }
        let port = self.port.ok_or(ProbeError::Transport)?;
        let address = SocketAddr::from(([127, 0, 0, 1], port));
        let mut stream = match TcpStream::connect_timeout(&address, self.request_timeout) {
            Ok(stream) => stream,
            Err(error) => return Err(self.classify_driver_error(&error)),
        };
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
        let mut raw = String::new();
        let io_result = stream
            .write_all(raw_request.as_bytes())
            .and_then(|()| stream.flush())
            .and_then(|()| stream.read_to_string(&mut raw));
        if let Err(error) = io_result {
            return Err(self.classify_driver_error(&error));
        }
        let Some((status, body)) = parse_http_response(&raw) else {
            return Err(if self.not_enabled_after_exit() {
                ProbeError::NotEnabled
            } else {
                ProbeError::Transport
            });
        };
        Ok(ProbeResponse { status, body })
    }

    fn classify_driver_error(&mut self, error: &std::io::Error) -> ProbeError {
        if self.not_enabled_after_exit() {
            ProbeError::NotEnabled
        } else {
            classify_io_error(error)
        }
    }

    fn not_enabled_after_exit(&mut self) -> bool {
        let exited = match self.child.as_mut() {
            Some(child) => matches!(child.try_wait(), Ok(Some(_))),
            None => false,
        };
        if !exited {
            return false;
        }
        if let Some(handle) = self.reader.take() {
            let _ = handle.join();
        }
        let text = self
            .stderr
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        is_not_enabled_stderr(&text)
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

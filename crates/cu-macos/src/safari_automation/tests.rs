// SPDX-License-Identifier: MIT

//! Unit tests for the Safari automation probe, its classifier and the O-12
//! planted-listener guard (RT113).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use mockall::predicate::eq;

use super::{
    CHECKING_LABEL, MockProbeIo, PROBE_BODY, ProbeError, ProbeRequest, ProbeResponse, ProbeState,
    ProbeTiming, STATUS_LABELS, is_not_enabled_stderr, parse_http_response, probe,
};

fn timing() -> ProbeTiming {
    ProbeTiming {
        poll_attempts: 2,
        poll_interval: Duration::from_millis(1),
        request_timeout: Duration::from_millis(1),
    }
}

fn no_sleep(_duration: Duration) {}

fn status_request() -> ProbeRequest {
    ProbeRequest::new("GET", "/status", None)
}

fn session_request() -> ProbeRequest {
    ProbeRequest::new("POST", "/session", Some(PROBE_BODY))
}

#[test]
fn probe_timeout_is_unknown_not_disabled() {
    // Arrange
    let mut io = MockProbeIo::new();
    io.expect_start_driver().times(1).returning(|| Ok(45_555));
    io.expect_request()
        .with(eq(status_request()))
        .times(1)
        .returning(|_| {
            Ok(ProbeResponse {
                status: 200,
                body: "{\"value\":{\"ready\":true}}".to_owned(),
            })
        });
    io.expect_request()
        .with(eq(session_request()))
        .times(1)
        .returning(|_| Err(ProbeError::Timeout));
    io.expect_terminate_driver().times(1).return_const(());

    // Act
    let state = probe(&mut io, &timing(), &no_sleep);

    // Assert
    assert_eq!(state, ProbeState::Unknown);
    assert_eq!(state.as_str(), "unknown");
    assert_eq!(state.label(), "Unknown");
}

#[test]
fn probe_deletes_session_and_terminates_driver() {
    // Arrange
    let mut io = MockProbeIo::new();
    io.expect_start_driver().times(1).returning(|| Ok(45_555));
    io.expect_request()
        .with(eq(status_request()))
        .times(1)
        .returning(|_| {
            Ok(ProbeResponse {
                status: 200,
                body: "{\"value\":{\"ready\":true}}".to_owned(),
            })
        });
    io.expect_request()
        .with(eq(session_request()))
        .times(1)
        .returning(|_| {
            Ok(ProbeResponse {
                status: 200,
                body: "{\"value\":{\"sessionId\":\"session-abc\"}}".to_owned(),
            })
        });
    io.expect_request()
        .with(eq(ProbeRequest::new(
            "DELETE",
            "/session/session-abc",
            None,
        )))
        .times(1)
        .returning(|_| {
            Ok(ProbeResponse {
                status: 200,
                body: "{\"value\":null}".to_owned(),
            })
        });
    io.expect_terminate_driver().times(1).return_const(());

    // Act
    let state = probe(&mut io, &timing(), &no_sleep);

    // Assert
    assert_eq!(state, ProbeState::Enabled);
    assert_eq!(state.as_str(), "enabled");
    assert_eq!(state.label(), "Enabled");
}

#[test]
fn probe_gate_message_is_disabled() {
    // Arrange
    let mut io = MockProbeIo::new();
    io.expect_start_driver().times(1).returning(|| Ok(45_555));
    io.expect_request()
        .with(eq(status_request()))
        .times(1)
        .returning(|_| {
            Ok(ProbeResponse {
                status: 200,
                body: "{\"value\":{\"ready\":true}}".to_owned(),
            })
        });
    io.expect_request()
        .with(eq(session_request()))
        .times(1)
        .returning(|_| {
            Ok(ProbeResponse {
                status: 500,
                body: "{\"value\":{\"error\":\"session not created\",\"message\":\"Could not create a new session because 'Allow remote automation' is not enabled\"}}".to_owned(),
            })
        });
    io.expect_terminate_driver().times(1).return_const(());

    // Act
    let state = probe(&mut io, &timing(), &no_sleep);

    // Assert
    assert_eq!(state, ProbeState::Disabled);
    assert_eq!(state.as_str(), "disabled");
}

#[test]
fn probe_other_error_is_unknown() {
    // Arrange
    let mut io = MockProbeIo::new();
    io.expect_start_driver().times(1).returning(|| Ok(45_555));
    io.expect_request()
        .with(eq(status_request()))
        .times(1)
        .returning(|_| {
            Ok(ProbeResponse {
                status: 200,
                body: "{}".to_owned(),
            })
        });
    io.expect_request()
        .with(eq(session_request()))
        .times(1)
        .returning(|_| {
            Ok(ProbeResponse {
                status: 500,
                body: "{\"value\":{\"error\":\"session not created\",\"message\":\"other\"}}"
                    .to_owned(),
            })
        });
    io.expect_terminate_driver().times(1).return_const(());

    // Act
    let state = probe(&mut io, &timing(), &no_sleep);

    // Assert
    assert_eq!(state, ProbeState::Unknown);
}

#[test]
fn probe_start_failure_is_unknown() {
    // Arrange
    let mut io = MockProbeIo::new();
    io.expect_start_driver()
        .times(1)
        .returning(|| Err(ProbeError::Start));

    // Act
    let state = probe(&mut io, &timing(), &no_sleep);

    // Assert
    assert_eq!(state, ProbeState::Unknown);
}

#[test]
fn probe_start_not_enabled_is_disabled() {
    // Arrange
    let mut io = MockProbeIo::new();
    io.expect_start_driver()
        .times(1)
        .returning(|| Err(ProbeError::NotEnabled));

    // Act
    let state = probe(&mut io, &timing(), &no_sleep);

    // Assert
    assert_eq!(state, ProbeState::Disabled);
    assert_eq!(state.label(), "Disabled");
}

#[test]
fn probe_not_enabled_during_status_poll_is_disabled() {
    // Arrange
    let mut io = MockProbeIo::new();
    io.expect_start_driver().times(1).returning(|| Ok(45_555));
    io.expect_request()
        .with(eq(status_request()))
        .times(1)
        .returning(|_| Err(ProbeError::NotEnabled));
    io.expect_terminate_driver().times(1).return_const(());

    // Act
    let state = probe(&mut io, &timing(), &no_sleep);

    // Assert
    assert_eq!(state, ProbeState::Disabled);
}

#[test]
fn probe_not_enabled_on_session_is_disabled() {
    // Arrange
    let mut io = MockProbeIo::new();
    io.expect_start_driver().times(1).returning(|| Ok(45_555));
    io.expect_request()
        .with(eq(status_request()))
        .times(1)
        .returning(|_| {
            Ok(ProbeResponse {
                status: 200,
                body: "{\"value\":{\"ready\":true}}".to_owned(),
            })
        });
    io.expect_request()
        .with(eq(session_request()))
        .times(1)
        .returning(|_| Err(ProbeError::NotEnabled));
    io.expect_terminate_driver().times(1).return_const(());

    // Act
    let state = probe(&mut io, &timing(), &no_sleep);

    // Assert
    assert_eq!(state, ProbeState::Disabled);
}

#[test]
fn probe_status_poll_exhaustion_is_unknown() {
    // Arrange
    let mut io = MockProbeIo::new();
    io.expect_start_driver().times(1).returning(|| Ok(45_555));
    io.expect_request()
        .with(eq(status_request()))
        .times(2)
        .returning(|_| Err(ProbeError::Transport));
    io.expect_terminate_driver().times(1).return_const(());

    // Act
    let state = probe(&mut io, &timing(), &no_sleep);

    // Assert
    assert_eq!(state, ProbeState::Unknown);
}

#[test]
fn probe_2xx_without_session_id_is_unknown() {
    // Arrange
    let mut io = MockProbeIo::new();
    io.expect_start_driver().times(1).returning(|| Ok(45_555));
    io.expect_request()
        .with(eq(status_request()))
        .times(1)
        .returning(|_| {
            Ok(ProbeResponse {
                status: 200,
                body: "{}".to_owned(),
            })
        });
    io.expect_request()
        .with(eq(session_request()))
        .times(1)
        .returning(|_| {
            Ok(ProbeResponse {
                status: 200,
                body: "{\"value\":{\"sessionId\":\"\"}}".to_owned(),
            })
        });
    io.expect_terminate_driver().times(1).return_const(());

    // Act
    let state = probe(&mut io, &timing(), &no_sleep);

    // Assert
    assert_eq!(state, ProbeState::Unknown);
}

#[test]
fn probe_status_labels_cover_five_strings() {
    assert_eq!(CHECKING_LABEL, "Checking…");
    assert_eq!(STATUS_LABELS[0], "Not verified");
    assert_eq!(STATUS_LABELS[4], "Unknown");
    assert_eq!(ProbeState::NotVerified.as_str(), "not_verified");
    assert_eq!(ProbeState::Disabled.label(), "Disabled");
    assert_eq!(ProbeState::Enabled.label(), "Enabled");
    assert_eq!(ProbeState::Unknown.label(), "Unknown");
    assert_eq!(
        PROBE_BODY,
        "{\"capabilities\":{\"alwaysMatch\":{\"browserName\":\"safari\"}}}"
    );
}

#[test]
fn probe_is_not_enabled_stderr_classifies_driver_messages() {
    assert!(is_not_enabled_stderr(
        "Could not launch the Safari app because it is not configured correctly."
    ));
    assert!(is_not_enabled_stderr(
        "Pass the '--enable' flag to safaridriver to enable automation."
    ));
    assert!(is_not_enabled_stderr(
        "safaridriver: authentication is required"
    ));
    assert!(is_not_enabled_stderr(
        "Allow remote automation is not enabled."
    ));
    assert!(!is_not_enabled_stderr("starting without a port"));
    assert!(!is_not_enabled_stderr("Address already in use"));
    assert!(!is_not_enabled_stderr(""));
}

#[test]
fn probe_parse_http_response_splits_status_and_body() {
    assert_eq!(
        parse_http_response("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}"),
        Some((200, "{}".to_owned()))
    );
    assert_eq!(parse_http_response("not http"), None);
    assert_eq!(
        parse_http_response("HTTP/1.1 200 OK"),
        Some((200, String::new()))
    );
    assert_eq!(parse_http_response("HTTP/1.1 abc OK\r\n\r\n"), None);
}

fn function_block<'a>(source: &'a str, signature: &str) -> Option<&'a str> {
    let start = source.find(signature)?;
    let open = start + source[start..].find('{')?;
    let mut depth = 0_usize;
    for (offset, character) in source[open..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return source.get(open..=open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

fn strip_line_comments(source: &str) -> String {
    source
        .lines()
        .map(|line| line.split_once("//").map_or(line, |(code, _)| code))
        .collect::<Vec<_>>()
        .join("\n")
}

fn scan_listener_tokens(source: &str) -> Result<(), String> {
    let code = strip_line_comments(source);
    let allowed = function_block(&code, "fn free_loopback_port(");
    let outside = match allowed {
        Some(block) => code.replacen(block, "", 1),
        None => code.clone(),
    };
    for token in ["TcpListener", "UdpSocket", "NWListener"] {
        if outside.contains(token) {
            return Err(format!("forbidden listener token: {token}"));
        }
    }
    if let Some(block) = allowed {
        for token in ["UdpSocket", "NWListener"] {
            if block.contains(token) {
                return Err(format!("forbidden listener token: {token}"));
            }
        }
        for forbidden in ["accept", "incoming", "set_nonblocking", "try_clone"] {
            if block.contains(forbidden) {
                return Err(format!(
                    "the free-port probe must drop its listener instead of serving: {forbidden}"
                ));
            }
        }
        if !block.contains("TcpListener::bind((\"127.0.0.1\", 0))") {
            return Err("TcpListener outside the ephemeral free-port probe".to_owned());
        }
    }
    Ok(())
}

#[test]
fn probe_module_has_no_planted_listener() {
    // O-12: the module-level allow covers TcpStream and one dropped free-port TcpListener;
    // a planted listener outside `free_loopback_port` fails the scan.
    let planted = "use std::net::TcpListener;";
    assert_eq!(
        scan_listener_tokens(planted),
        Err("forbidden listener token: TcpListener".to_owned())
    );
    let source = include_str!("../safari_automation.rs");
    assert_eq!(scan_listener_tokens(source), Ok(()));
    assert_eq!(scan_listener_tokens("use std::net::TcpStream;"), Ok(()));
    assert!(source.contains("RD-15"), "the single allow cites RD-15");
    assert!(
        !source.contains("com.apple.Safari.plist") && !source.contains("plist_hint"),
        "the probe must not read the Safari plist"
    );
}

#[test]
fn probe_system_io_request_without_driver_is_transport() {
    let temp = tempfile::tempdir().expect("tempdir");
    let mut io =
        super::SystemProbeIo::with_program(Duration::from_millis(1), temp.path().join("unused"));
    let result = super::ProbeIo::request(&mut io, ProbeRequest::new("GET", "/status", None));
    assert_eq!(result, Err(ProbeError::Transport));
    super::ProbeIo::terminate_driver(&mut io);
}

#[test]
fn probe_system_io_spawn_failure_reports_start_error() {
    let mut io = super::SystemProbeIo::with_program(
        Duration::from_millis(1),
        std::path::PathBuf::from("/nonexistent/anton-cu-safaridriver"),
    );
    let result = super::ProbeIo::start_driver(&mut io);
    assert_eq!(result, Err(ProbeError::Start));
    super::ProbeIo::terminate_driver(&mut io);
}

#[test]
fn probe_classify_io_error_maps_timeouts_and_transport() {
    let timed_out = std::io::Error::new(std::io::ErrorKind::TimedOut, "timeout");
    let would_block = std::io::Error::new(std::io::ErrorKind::WouldBlock, "block");
    let other = std::io::Error::new(std::io::ErrorKind::ConnectionRefused, "refused");
    assert_eq!(super::classify_io_error(&timed_out), ProbeError::Timeout);
    assert_eq!(super::classify_io_error(&would_block), ProbeError::Timeout);
    assert_eq!(super::classify_io_error(&other), ProbeError::Transport);
}

#[test]
fn probe_session_id_and_gate_reject_invalid_bodies() {
    assert_eq!(
        super::session_id("{\"sessionId\":\"top-level\"}"),
        Some("top-level".to_owned())
    );
    assert_eq!(super::session_id("{\"value\":{\"sessionId\":7}}"), None);
    assert_eq!(super::session_id("not json"), None);
    assert!(!super::is_allow_remote_automation_gate("not json"));
    assert!(!super::is_allow_remote_automation_gate(
        "{\"value\":{\"error\":\"other\",\"message\":\"Allow remote automation\"}}"
    ));
    assert!(!super::is_allow_remote_automation_gate(
        "{\"value\":{\"error\":\"session not created\"}}"
    ));
}

#[test]
fn probe_free_loopback_port_returns_a_bindable_port() -> Result<(), Box<dyn std::error::Error>> {
    let port = super::free_loopback_port().map_err(|error| format!("{error:?}"))?;
    assert_ne!(port, 0);
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    assert_eq!(listener.local_addr()?.port(), port);
    Ok(())
}

fn write_fixture_script(
    path: &std::path::Path,
    body: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::write(path, body)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

fn wait_for_file(path: &std::path::Path) -> Option<String> {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if let Ok(text) = std::fs::read_to_string(path) {
            if !text.is_empty() {
                return Some(text);
            }
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn respond_fixture(mut stream: TcpStream) -> Result<(), String> {
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(|error| error.to_string())?;
    let mut reader = BufReader::new(stream.try_clone().map_err(|error| error.to_string())?);
    let mut request_line = String::new();
    reader
        .read_line(&mut request_line)
        .map_err(|error| error.to_string())?;
    let mut content_length = 0_usize;
    loop {
        let mut line = String::new();
        let read = reader
            .read_line(&mut line)
            .map_err(|error| error.to_string())?;
        if read == 0 {
            break;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some(value) = trimmed.strip_prefix("Content-Length:") {
            content_length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0_u8; content_length];
    if content_length > 0 {
        reader
            .read_exact(&mut body)
            .map_err(|error| error.to_string())?;
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default();
    let path = parts.next().unwrap_or_default();
    if method == "POST" && !String::from_utf8_lossy(&body).contains("browserName") {
        return Err("POST body lacks browserName".to_owned());
    }
    let body_json = match (method, path) {
        ("GET", "/status") => "{\"value\":{\"ready\":true}}",
        ("POST", "/session") => "{\"value\":{\"sessionId\":\"fixture-session\"}}",
        ("DELETE", "/session/fixture-session") => "{\"value\":null}",
        _ => "",
    };
    let status = if body_json.is_empty() {
        "404 Not Found"
    } else {
        "200 OK"
    };
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body_json}",
        body_json.len()
    );
    stream
        .write_all(response.as_bytes())
        .map_err(|error| error.to_string())?;
    stream.flush().map_err(|error| error.to_string())
}

fn serve_fixture(listener: TcpListener, stop: Arc<AtomicBool>) -> Result<usize, String> {
    listener
        .set_nonblocking(true)
        .map_err(|error| error.to_string())?;
    let mut served = 0_usize;
    while served < 3 && !stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                stream
                    .set_nonblocking(false)
                    .map_err(|error| error.to_string())?;
                respond_fixture(stream)?;
                served += 1;
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::yield_now();
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(served)
}

#[test]
fn probe_system_io_spawn_uses_explicit_loopback_port() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let args_path = temp.path().join("args.txt");
    let script = temp.path().join("driver.sh");
    write_fixture_script(
        &script,
        &format!(
            "#!/bin/sh\nprintf '%s' \"$*\" > '{}'\nexec sleep 30\n",
            args_path.display()
        ),
    )?;
    let mut io = super::SystemProbeIo::with_program(Duration::from_secs(1), script);

    // Act
    let port = super::ProbeIo::start_driver(&mut io).map_err(|error| format!("{error:?}"))?;
    let args = wait_for_file(&args_path);

    // Assert
    assert_ne!(port, 0);
    assert_eq!(args.as_deref(), Some(format!("-p {port}").as_str()));
    super::ProbeIo::terminate_driver(&mut io);
    let after = super::ProbeIo::request(&mut io, ProbeRequest::new("GET", "/status", None));
    assert_eq!(after, Err(ProbeError::Transport));
    Ok(())
}

#[test]
fn probe_system_io_not_enabled_stderr_returns_disabled() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let script = temp.path().join("not-enabled.sh");
    write_fixture_script(
        &script,
        "#!/bin/sh\necho \"Could not launch the Safari app because it is not configured correctly.\" >&2\nexit 1\n",
    )?;
    let mut io = super::SystemProbeIo::with_program(Duration::from_millis(200), script);
    let timing = ProbeTiming {
        poll_attempts: 200,
        poll_interval: Duration::from_millis(10),
        request_timeout: Duration::from_millis(200),
    };

    // Act
    let state = probe(&mut io, &timing, &std::thread::sleep);

    // Assert
    assert_eq!(state, ProbeState::Disabled);
    let after = super::ProbeIo::request(&mut io, ProbeRequest::new("GET", "/status", None));
    assert_eq!(after, Err(ProbeError::Transport));
    Ok(())
}

#[test]
fn probe_system_io_end_to_end_with_fixture_client() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let script = temp.path().join("driver.sh");
    write_fixture_script(&script, "#!/bin/sh\nexec sleep 30\n")?;
    let mut io = super::SystemProbeIo::with_program(Duration::from_secs(2), script);
    let port = super::ProbeIo::start_driver(&mut io).map_err(|error| format!("{error:?}"))?;
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = Arc::clone(&stop);
    let handle = std::thread::spawn(move || serve_fixture(listener, stop_thread));
    let timing = ProbeTiming {
        poll_attempts: 2,
        poll_interval: Duration::ZERO,
        request_timeout: Duration::from_secs(2),
    };

    // Act
    let state = super::probe_started(&mut io, &timing, &no_sleep);
    stop.store(true, Ordering::SeqCst);
    let served = handle
        .join()
        .expect("responder join")
        .expect("responder result");
    super::ProbeIo::terminate_driver(&mut io);
    let after = super::ProbeIo::request(&mut io, ProbeRequest::new("GET", "/status", None));

    // Assert
    assert_eq!(state, ProbeState::Enabled);
    assert_eq!(served, 3);
    assert_eq!(after, Err(ProbeError::Transport));
    Ok(())
}

fn accept_and_close(listener: TcpListener) -> std::io::Result<()> {
    let (mut stream, _) = listener.accept()?;
    let mut buffer = [0_u8; 4096];
    let _ = stream.read(&mut buffer)?;
    Ok(())
}

#[test]
fn probe_system_io_rejects_empty_http_response() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let port = listener.local_addr()?.port();
    let handle = std::thread::spawn(move || accept_and_close(listener));
    let mut io =
        super::SystemProbeIo::with_program(Duration::from_secs(1), temp.path().join("unused"));
    io.port = Some(port);
    let result = super::ProbeIo::request(&mut io, ProbeRequest::new("GET", "/status", None));
    handle.join().expect("responder join")?;
    assert_eq!(result, Err(ProbeError::Transport));
    Ok(())
}

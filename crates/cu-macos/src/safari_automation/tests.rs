// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the Safari automation probe, its classifier and the O-12
//! planted-listener guard (RT113).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use mockall::predicate::eq;

use super::{
    CHECKING_LABEL, MockProbeIo, PROBE_BODY, ProbeError, ProbeRequest, ProbeResponse, ProbeState,
    ProbeTiming, STATUS_LABELS, parse_http_response, parse_port_line, probe, probe_system,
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
fn probe_missing_plist_is_not_verified() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home)?;

    // Act
    let state = probe_system(&home, &timing());

    // Assert
    assert_eq!(state, ProbeState::NotVerified);
    assert_eq!(state.label(), "Not verified");
    Ok(())
}

#[test]
fn probe_false_plist_is_not_verified() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::tempdir()?;
    let home = temp.path().join("home");
    let dir = home.join("Library/WebDriver");
    std::fs::create_dir_all(&dir)?;
    let bytes = crate::ffi::plist_set_bool(None, "AllowRemoteAutomation", false)
        .ok_or("plist creation failed")?;
    std::fs::write(dir.join("com.apple.Safari.plist"), bytes)?;

    // Act
    let state = probe_system(&home, &timing());

    // Assert
    assert_eq!(state, ProbeState::NotVerified);
    Ok(())
}

#[test]
fn probe_timeout_is_unknown_not_disabled() {
    // Arrange
    let mut io = MockProbeIo::new();
    io.expect_plist_hint().times(1).return_const(Some(true));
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
    io.expect_plist_hint().times(1).return_const(Some(true));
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
    io.expect_plist_hint().times(1).return_const(Some(true));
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
    io.expect_plist_hint().times(1).return_const(Some(true));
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
    io.expect_plist_hint().times(1).return_const(Some(true));
    io.expect_start_driver()
        .times(1)
        .returning(|| Err(ProbeError::Start));

    // Act
    let state = probe(&mut io, &timing(), &no_sleep);

    // Assert
    assert_eq!(state, ProbeState::Unknown);
}

#[test]
fn probe_status_poll_exhaustion_is_unknown() {
    // Arrange
    let mut io = MockProbeIo::new();
    io.expect_plist_hint().times(1).return_const(Some(true));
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
    io.expect_plist_hint().times(1).return_const(Some(true));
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
fn probe_parse_port_line_handles_valid_and_invalid_lines() {
    assert_eq!(
        parse_port_line("Server started on port 53521"),
        Some(53_521)
    );
    assert_eq!(parse_port_line("listening on PORT=4460"), Some(4460));
    assert_eq!(parse_port_line("port 0"), None);
    assert_eq!(parse_port_line("no number here"), None);
    assert_eq!(parse_port_line("port 99999999"), None);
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

fn scan_listener_tokens(source: &str) -> Result<(), String> {
    for token in ["TcpListener", "UdpSocket", "NWListener"] {
        if source.contains(token) {
            return Err(format!("forbidden listener token: {token}"));
        }
    }
    Ok(())
}

#[test]
fn probe_module_has_no_planted_listener() {
    // O-12: the module-level allow covers TcpStream only; a planted listener fails the scan.
    let planted = "use std::net::TcpListener;";
    assert_eq!(
        scan_listener_tokens(planted),
        Err("forbidden listener token: TcpListener".to_owned())
    );
    let source = include_str!("../safari_automation.rs");
    assert_eq!(scan_listener_tokens(source), Ok(()));
    assert_eq!(scan_listener_tokens("use std::net::TcpStream;"), Ok(()));
    assert!(source.contains("RD-15"), "the single allow cites RD-15");
}

#[test]
fn probe_system_io_plist_hint_reads_missing_false_true_and_invalid()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let plist = temp.path().join("com.apple.Safari.plist");
    let mut missing = super::SystemProbeIo::new(plist.clone(), Duration::from_millis(1));
    assert_eq!(super::ProbeIo::plist_hint(&mut missing), None);
    let false_bytes =
        crate::ffi::plist_set_bool(None, "AllowRemoteAutomation", false).ok_or("false plist")?;
    std::fs::write(&plist, false_bytes)?;
    assert_eq!(super::ProbeIo::plist_hint(&mut missing), Some(false));
    let true_bytes =
        crate::ffi::plist_set_bool(None, "AllowRemoteAutomation", true).ok_or("true plist")?;
    std::fs::write(&plist, true_bytes)?;
    assert_eq!(super::ProbeIo::plist_hint(&mut missing), Some(true));
    std::fs::write(&plist, b"broken")?;
    assert_eq!(super::ProbeIo::plist_hint(&mut missing), None);
    Ok(())
}

#[test]
fn probe_system_io_request_without_driver_is_transport() {
    let temp = tempfile::tempdir().expect("tempdir");
    let mut io = super::SystemProbeIo::new(temp.path().join("plist"), Duration::from_millis(1));
    let result = super::ProbeIo::request(&mut io, ProbeRequest::new("GET", "/status", None));
    assert_eq!(result, Err(ProbeError::Transport));
    super::ProbeIo::terminate_driver(&mut io);
}

#[test]
fn probe_system_io_spawn_failure_reports_start_error() {
    let temp = tempfile::tempdir().expect("tempdir");
    let mut io = super::SystemProbeIo::with_program(
        temp.path().join("plist"),
        Duration::from_millis(1),
        std::path::PathBuf::from("/nonexistent/anton-cu-safaridriver"),
    );
    let result = super::ProbeIo::start_driver(&mut io);
    assert_eq!(result, Err(ProbeError::Start));
    super::ProbeIo::terminate_driver(&mut io);
}

#[test]
fn probe_wait_for_port_reads_port_and_reports_timeout_and_disconnect() {
    let (sender, receiver) = std::sync::mpsc::channel::<String>();
    sender.send("stderr chatter".to_owned()).expect("send");
    sender
        .send("listening on port 4567".to_owned())
        .expect("send");
    drop(sender);
    assert_eq!(
        super::wait_for_port(&receiver, Duration::from_millis(50)),
        Some(4567)
    );
    let (sender, receiver) = std::sync::mpsc::channel::<String>();
    assert_eq!(super::wait_for_port(&receiver, Duration::ZERO), None);
    drop(sender);
    assert_eq!(
        super::wait_for_port(&receiver, Duration::from_millis(50)),
        None
    );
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

fn write_fixture_script(
    path: &std::path::Path,
    body: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::write(path, body)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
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
fn probe_system_io_end_to_end_with_fixture_driver() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let port = listener.local_addr()?.port();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = Arc::clone(&stop);
    let handle = std::thread::spawn(move || serve_fixture(listener, stop_thread));
    let script = temp.path().join("driver.sh");
    write_fixture_script(
        &script,
        &format!("#!/bin/sh\necho \"listening on port {port}\" >&2\nexec sleep 30\n"),
    )?;
    let plist = temp.path().join("com.apple.Safari.plist");
    let plist_bytes =
        crate::ffi::plist_set_bool(None, "AllowRemoteAutomation", true).ok_or("plist")?;
    std::fs::write(&plist, plist_bytes)?;
    let mut io = super::SystemProbeIo::with_config(
        plist,
        Duration::from_secs(2),
        script,
        Duration::from_secs(1),
    );
    let timing = ProbeTiming {
        poll_attempts: 2,
        poll_interval: Duration::ZERO,
        request_timeout: Duration::from_secs(2),
    };
    let state = probe(&mut io, &timing, &no_sleep);
    stop.store(true, Ordering::SeqCst);
    let served = handle
        .join()
        .expect("responder join")
        .expect("responder result");
    let after = super::ProbeIo::request(&mut io, ProbeRequest::new("GET", "/status", None));
    assert_eq!(state, ProbeState::Enabled);
    assert_eq!(served, 3);
    assert_eq!(after, Err(ProbeError::Transport));
    Ok(())
}

#[test]
fn probe_system_io_times_out_when_driver_never_prints_port()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let script = temp.path().join("no-port.sh");
    write_fixture_script(
        &script,
        "#!/bin/sh\necho \"starting without a port\" >&2\nexec sleep 30\n",
    )?;
    let mut io = super::SystemProbeIo::with_config(
        temp.path().join("plist"),
        Duration::from_millis(20),
        script,
        Duration::from_millis(20),
    );
    let result = super::ProbeIo::start_driver(&mut io);
    super::ProbeIo::terminate_driver(&mut io);
    assert_eq!(result, Err(ProbeError::Start));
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
    let mut io = super::SystemProbeIo::with_config(
        temp.path().join("plist"),
        Duration::from_secs(1),
        temp.path().join("unused"),
        Duration::from_millis(50),
    );
    io.port = Some(port);
    let result = super::ProbeIo::request(&mut io, ProbeRequest::new("GET", "/status", None));
    handle.join().expect("responder join")?;
    assert_eq!(result, Err(ProbeError::Transport));
    Ok(())
}

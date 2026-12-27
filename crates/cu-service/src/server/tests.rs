// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the server lines, the token bootstrap and the error text.

use std::collections::VecDeque;
use std::io;
use std::io::{Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use cu_core::clock::{Clock, MockClock};
use cu_core::paths::{DATA_DIR_ENV, InstallPaths, PathsError};
use cu_core::platform::{
    AppEntry, AppId, AppLabel, MockProcessAndWindows, PlatformError, PlatformWindow,
    ProcessAndWindows, SupplementalWindow,
};
use cu_core::record::RECORDINGS_DIR;
use cu_core::record::event::{EventApp, EventKind, EventSource, RecordedEvent, TargetIdentity};
use cu_core::record::secure_input::{MockSecureInputProbe, SecureInputProbe};
use cu_core::record::source::{EventSink, MockRecordingSource, RecordingSource};
use cu_core::record::store::JSONLStore;
use cu_core::test_platform::TestPlatform;
use cu_core::tools::system_state::SubscriptionOwner;
use cu_core::uds::approval::ApprovalSecret;
use cu_core::uds::conn::{Connection, SendError};
use cu_core::uds::frame::FrameCodec;
use cu_core::uds::menu::SharedMenuOwners;
use cu_core::uds::token::{Token, TokenError};
use cu_macos::codesign::{PeerRejection, PeerTier, PeerVerdict};
use cu_macos::lock::SingleInstanceLock;
use serde_json::{Value, json};

use cu_service::admin::{PreviewReply, PreviewState, PreviewStore};
use cu_service::lifecycle::NoRecordingHook;
use cu_service::recording::RecordingCoordinator;
use cu_service::watchdog::{
    RebindReason, SharedWatchdogStatus, TickOutcome, Watchdog, WatchdogStatus, socket_identity,
};

use crate::handlers::{EngineState, HandlerPlatform, SharedInputState, SharedSystemStateRegistry};

use super::{
    ConnectionInputs, ConnectionSendLock, Lifecycle, LockedWriter, SOCKET_MODE, START_LINE,
    ServerError, ServerInfo, TEST_APPROVAL_TEXT, TEST_STOP, acquire_instance_lock, bind,
    ensure_approval, ensure_token, remove_runtime_socket, run, run_connections,
    run_connections_with_gate, serve, serve_with_registry, serve_with_state, sync_watchdog,
};

/// Return the permission bits of `path`.
fn mode_of(path: &std::path::Path) -> Result<u32, Box<dyn std::error::Error>> {
    let metadata = std::fs::metadata(path)?;
    Ok(metadata.permissions().mode() & 0o777)
}

fn test_approval() -> Result<ApprovalSecret, Box<dyn std::error::Error>> {
    Ok(ApprovalSecret::parse(TEST_APPROVAL_TEXT.as_bytes())?)
}

#[test]
fn test_server_start_line_is_exact() {
    // Arrange
    let expected = "anton-cu runtime: listening on UDS\n";

    // Act
    let line = START_LINE;

    // Assert
    assert_eq!(line, expected);
    assert_eq!(line.len(), 35);
}

#[test]
fn test_server_socket_mode_is_0600() {
    assert_eq!(SOCKET_MODE, 0o600);
}

#[test]
fn test_server_info_default_has_a_64_hex_service_identity() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let expected = cu_core::uds::handshake::executable_sha256()
        .ok_or_else(|| io::Error::other("no executable digest"))?;

    // Act
    let info = ServerInfo::default();
    let identity = info
        .service_identity
        .ok_or_else(|| io::Error::other("no service identity"))?;

    // Assert
    assert_eq!(identity.len(), 64);
    assert!(identity.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_eq!(identity, expected);
    Ok(())
}

#[test]
fn test_server_ensure_token_creates_0600_token() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());

    // Act
    let token = ensure_token(&paths)?;
    let mode = mode_of(&paths.runtime_token())?;

    // Assert
    assert_eq!(token.as_bytes().len(), 36);
    assert_eq!(mode, 0o600);
    Ok(())
}

#[test]
fn test_server_ensure_token_reuses_existing_token() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let first = ensure_token(&paths)?;

    // Act
    let second = ensure_token(&paths)?;

    // Assert
    assert_eq!(first.as_bytes(), second.as_bytes());
    Ok(())
}

#[test]
fn test_server_ensure_token_refuses_wrong_mode() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    ensure_token(&paths)?;
    let mode = 0o644;
    std::fs::set_permissions(paths.runtime_token(), std::fs::Permissions::from_mode(mode))?;

    // Act
    let result = ensure_token(&paths);

    // Assert
    assert_eq!(
        result,
        Err(ServerError::Paths(PathsError::TokenMode { mode }))
    );
    Ok(())
}

#[test]
fn test_server_ensure_approval_creates_0600_secret() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());

    // Act
    let secret = ensure_approval(&paths)?;
    let mode = mode_of(&paths.runtime_approval())?;

    // Assert
    assert_eq!(secret.as_bytes().len(), 36);
    assert_eq!(mode, 0o600);
    Ok(())
}

#[test]
fn test_server_ensure_approval_reuses_existing_secret() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let first = ensure_approval(&paths)?;

    // Act
    let second = ensure_approval(&paths)?;

    // Assert
    assert_eq!(first.as_bytes(), second.as_bytes());
    Ok(())
}

#[test]
fn test_server_ensure_approval_refuses_wrong_mode() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    ensure_approval(&paths)?;
    let mode = 0o644;
    std::fs::set_permissions(
        paths.runtime_approval(),
        std::fs::Permissions::from_mode(mode),
    )?;

    // Act
    let result = ensure_approval(&paths);

    // Assert
    assert_eq!(
        result,
        Err(ServerError::Paths(PathsError::ApprovalMode { mode }))
    );
    Ok(())
}

#[test]
fn test_server_ensure_approval_is_distinct_from_the_token() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());

    // Act
    let token = ensure_token(&paths)?;
    let approval = ensure_approval(&paths)?;

    // Assert
    assert_ne!(approval.as_bytes(), token.as_bytes());
    assert_eq!(mode_of(&paths.runtime_approval())?, 0o600);
    Ok(())
}

#[test]
fn test_server_ensure_approval_returns_paths_error_when_the_root_is_a_file()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let base = tempfile::TempDir::new()?;
    let file = base.path().join("state");
    std::fs::write(&file, b"not a directory")?;
    let paths = InstallPaths::new(&file);

    // Act
    let result = ensure_approval(&paths);

    // Assert
    assert_eq!(
        result,
        Err(ServerError::Paths(PathsError::Io(
            io::ErrorKind::AlreadyExists
        )))
    );
    Ok(())
}

#[test]
fn test_server_error_display_returns_each_message() {
    assert_eq!(
        ServerError::Paths(PathsError::MissingRoot).to_string(),
        "the service state failed: the state root does not exist"
    );
    assert_eq!(
        ServerError::Token(TokenError::NotUuid).to_string(),
        "the runtime token is invalid: the token is not a UUID in 8-4-4-4-12 form"
    );
    assert_eq!(
        ServerError::Io(io::ErrorKind::PermissionDenied).to_string(),
        "a server socket operation failed: PermissionDenied"
    );
    assert_eq!(
        ServerError::Signals(22).to_string(),
        "installing the shutdown signal handler failed: errno 22"
    );
}

/// The runtime token that the test hello frame presents.
const TOKEN_TEXT: &str = "01234567-89ab-cdef-0123-456789abcdef";

/// Build a valid `hello` body for `token`.
fn hello_body_for(token: &str) -> String {
    format!(
        r#"{{"type":"hello","id":1,"protocol":"{}","versions":[1],"token":"{}"}}"#,
        crate::dispatch::PROTOCOL,
        token
    )
}

/// Build a valid `hello` body for the test token.
fn hello_body() -> String {
    hello_body_for(TOKEN_TEXT)
}

/// A writer that fails every write with `WriteZero`.
struct BrokenWriter;

impl io::Write for BrokenWriter {
    fn write(&mut self, _buffer: &[u8]) -> io::Result<usize> {
        Err(io::Error::from(io::ErrorKind::WriteZero))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A writer that records bytes and signals on the first write.
struct SignalWriter {
    signal: Option<mpsc::Sender<()>>,
    bytes: Vec<u8>,
}

impl io::Write for SignalWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.bytes.extend_from_slice(buffer);
        if let Some(signal) = self.signal.take() {
            let _ = signal.send(());
        }
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn test_server_from_token_error_wraps_the_error() {
    // Arrange
    let error = TokenError::NotUuid;

    // Act
    let wrapped = ServerError::from(error);

    // Assert
    assert_eq!(wrapped, ServerError::Token(TokenError::NotUuid));
}

#[test]
fn test_server_bind_creates_a_0600_socket() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());

    // Act
    let listener = bind(&paths)?;
    let mode = mode_of(&paths.runtime_socket())?;

    // Assert
    assert_eq!(mode, SOCKET_MODE);
    drop(listener);
    Ok(())
}

#[test]
fn test_server_bind_replaces_a_stale_socket_file() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    paths.ensure_root()?;
    std::fs::write(paths.runtime_socket(), b"stale")?;

    // Act
    let listener = bind(&paths)?;
    let mode = mode_of(&paths.runtime_socket())?;

    // Assert
    assert_eq!(mode, SOCKET_MODE);
    drop(listener);
    Ok(())
}

#[test]
fn test_server_bind_returns_paths_error_when_the_root_is_a_file()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let file = root.path().join("state");
    std::fs::write(&file, b"not a directory")?;
    let paths = InstallPaths::new(&file);

    // Act
    let result = bind(&paths);

    // Assert
    assert!(matches!(result, Err(ServerError::Paths(_))));
    Ok(())
}

#[test]
fn test_server_bind_returns_io_error_when_the_socket_path_is_a_directory()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    paths.ensure_root()?;
    std::fs::create_dir(paths.runtime_socket())?;

    // Act
    let result = bind(&paths);

    // Assert
    assert!(matches!(result, Err(ServerError::Io(_))));
    Ok(())
}

#[test]
fn test_server_serve_replies_to_hello_then_returns_on_eof() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let token = Token::parse(TOKEN_TEXT.as_bytes())?;
    let (mut client, server) = UnixStream::pair()?;
    client.write_all(&FrameCodec::encode(hello_body().as_bytes())?)?;
    client.shutdown(Shutdown::Write)?;
    let mut out: Vec<u8> = Vec::new();

    // Act
    let result = serve(
        server,
        &token,
        &MockProcessAndWindows::new(),
        &ServerInfo::default(),
        &mut out,
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(out, Vec::<u8>::new());
    let reply = Connection::new(client).read_frame()?;
    let value: Value = serde_json::from_slice(&reply)?;
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["id"], json!(1));
    Ok(())
}

#[test]
fn test_server_serve_sends_a_reply_then_closes_on_an_unknown_type()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let token = Token::parse(TOKEN_TEXT.as_bytes())?;
    let (mut client, server) = UnixStream::pair()?;
    client.write_all(&FrameCodec::encode(br#"{"type":"bogus","id":2}"#)?)?;
    let mut out: Vec<u8> = Vec::new();

    // Act
    let result = serve(
        server,
        &token,
        &MockProcessAndWindows::new(),
        &ServerInfo::default(),
        &mut out,
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(out, Vec::<u8>::new());
    let reply = Connection::new(client).read_frame()?;
    let value: Value = serde_json::from_slice(&reply)?;
    assert_eq!(value["error_code"], json!("invalid_request"));
    Ok(())
}

#[test]
fn test_server_serve_closes_without_a_reply_on_a_malformed_body()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let token = Token::parse(TOKEN_TEXT.as_bytes())?;
    let (mut client, server) = UnixStream::pair()?;
    client.write_all(&FrameCodec::encode(b"not json")?)?;
    let mut out: Vec<u8> = Vec::new();

    // Act
    let result = serve(
        server,
        &token,
        &MockProcessAndWindows::new(),
        &ServerInfo::default(),
        &mut out,
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(out, Vec::<u8>::new());
    Ok(())
}

#[test]
fn test_server_serve_returns_ok_when_the_peer_closes_before_the_send()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let token = Token::parse(TOKEN_TEXT.as_bytes())?;
    let (mut client, server) = UnixStream::pair()?;
    client.write_all(&FrameCodec::encode(hello_body().as_bytes())?)?;
    drop(client);
    let mut out: Vec<u8> = Vec::new();

    // Act
    let result = serve(
        server,
        &token,
        &MockProcessAndWindows::new(),
        &ServerInfo::default(),
        &mut out,
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(out, Vec::<u8>::new());
    Ok(())
}

#[test]
fn test_server_run_returns_io_error_when_the_start_line_write_fails()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let mut out = BrokenWriter;

    // Act
    let result = run(
        &paths,
        &MockProcessAndWindows::new(),
        &ServerInfo::default(),
        &mut out,
    );

    // Assert
    assert_eq!(result, Err(ServerError::Io(io::ErrorKind::WriteZero)));
    Ok(())
}

#[test]
fn test_server_run_connections_accepts_and_serves_one_client()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let socket = paths.runtime_socket();
    let (sender, receiver) = mpsc::channel();
    let mut out = SignalWriter {
        signal: Some(sender),
        bytes: Vec::new(),
    };
    std::thread::scope(|scope| -> Result<(), Box<dyn std::error::Error>> {
        let out_ref = &mut out;
        let paths_ref = &paths;
        let handle = scope.spawn(move || {
            let gate = |_stream: &UnixStream| PeerVerdict::Accepted(PeerTier::Admin);
            run_connections_with_gate(
                paths_ref,
                &MockProcessAndWindows::new(),
                &ServerInfo::default(),
                out_ref,
                1,
                &gate,
                Lifecycle {
                    stop: &TEST_STOP,
                    hook: &mut NoRecordingHook,
                },
            )
        });
        receiver.recv()?;
        let mut client = UnixStream::connect(&socket)?;
        client.write_all(&FrameCodec::encode(b"not json")?)?;
        drop(client);
        let joined = handle
            .join()
            .map_err(|_| io::Error::other("the server thread panicked"))?;
        joined?;
        Ok(())
    })?;

    // Assert
    assert!(out.bytes.starts_with(START_LINE.as_bytes()));
    Ok(())
}

#[test]
fn test_server_ensure_token_creates_root_and_token_on_first_run()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let base = tempfile::TempDir::new()?;
    let nested = base.path().join("nested").join("state");
    let paths = InstallPaths::resolve(
        |name| (name == DATA_DIR_ENV).then(|| nested.display().to_string()),
        base.path(),
    );

    // Act
    let token = ensure_token(&paths)?;

    // Assert
    assert_eq!(mode_of(paths.state_root())?, 0o700);
    assert_eq!(mode_of(&paths.runtime_token())?, 0o600);
    assert_eq!(token.as_bytes().len(), 36);
    Ok(())
}

#[test]
fn test_server_bind_creates_a_0600_lock() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());

    // Act
    let listener = bind(&paths)?;
    let mode = mode_of(&paths.runtime_lock())?;

    // Assert
    assert_eq!(mode, 0o600);
    drop(listener);
    Ok(())
}

#[test]
fn test_server_bind_returns_paths_error_when_the_lock_path_is_a_directory()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    paths.ensure_root()?;
    std::fs::create_dir(paths.runtime_lock())?;

    // Act
    let result = bind(&paths);

    // Assert
    assert!(matches!(
        result,
        Err(ServerError::Paths(PathsError::Io(
            io::ErrorKind::IsADirectory
        )))
    ));
    Ok(())
}

#[test]
fn test_server_run_connections_serves_an_active_client_while_another_is_idle()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let socket = paths.runtime_socket();
    let apps = MockProcessAndWindows::new();
    let info = ServerInfo::default();
    let (sender, receiver) = mpsc::channel();
    let mut out = SignalWriter {
        signal: Some(sender),
        bytes: Vec::new(),
    };

    // Act
    let reply = std::thread::scope(|scope| -> Result<Value, Box<dyn std::error::Error>> {
        let out_ref = &mut out;
        let paths_ref = &paths;
        let apps_ref = &apps;
        let info_ref = &info;
        let handle = scope.spawn(move || {
            let gate = |_stream: &UnixStream| PeerVerdict::Accepted(PeerTier::Admin);
            run_connections_with_gate(
                paths_ref,
                apps_ref,
                info_ref,
                out_ref,
                2,
                &gate,
                Lifecycle {
                    stop: &TEST_STOP,
                    hook: &mut NoRecordingHook,
                },
            )
        });
        receiver.recv()?;
        let token = std::fs::read_to_string(paths.runtime_token())?;
        let idle = UnixStream::connect(&socket)?;
        let mut active = UnixStream::connect(&socket)?;
        active.write_all(&FrameCodec::encode(hello_body_for(&token).as_bytes())?)?;
        active.shutdown(Shutdown::Write)?;
        let hello = Connection::new(&mut active).read_frame()?;
        drop(idle);
        let joined = handle
            .join()
            .map_err(|_| io::Error::other("the server thread panicked"))?;
        joined?;
        let value: Value = serde_json::from_slice(&hello)?;
        Ok(value)
    })?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply["id"], json!(1));
    assert!(out.bytes.starts_with(START_LINE.as_bytes()));
    let token = std::fs::read_to_string(paths.runtime_token())?;
    let approval = std::fs::read_to_string(paths.runtime_approval())?;
    assert_eq!(mode_of(&paths.runtime_approval())?, 0o600);
    assert_eq!(approval.len(), 36);
    assert!(cu_core::uds::is_uuid(&approval));
    assert_ne!(approval, token);
    Ok(())
}

/// The number of applications that make the `list_apps` reply fill the socket.
const STALL_APP_COUNT: usize = 10_000;

#[test]
fn test_server_serve_writes_the_stall_line_when_a_send_blocks()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let token = Token::parse(TOKEN_TEXT.as_bytes())?;
    let mut apps = MockProcessAndWindows::new();
    apps.expect_list_apps()
        .with(mockall::predicate::eq(false))
        .times(1)
        .returning(|_| {
            Ok((0..STALL_APP_COUNT)
                .map(|index| {
                    AppEntry::new(format!("App{index}"), format!("com.example.app{index}"), 1)
                })
                .collect())
        });
    let info = ServerInfo::default();
    let (mut client, server) = UnixStream::pair()?;

    // Act
    let bytes = std::thread::scope(|scope| -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let handle = scope.spawn(|| {
            let mut bytes = Vec::new();
            let result = serve(server, &token, &apps, &info, &mut bytes);
            (result, bytes)
        });
        client.write_all(&FrameCodec::encode(hello_body().as_bytes())?)?;
        let hello = Connection::new(&mut client).read_frame()?;
        let reply: Value = serde_json::from_slice(&hello)?;
        let session_id = reply["session_id"]
            .as_str()
            .ok_or_else(|| io::Error::other("the hello reply has no session_id"))?;
        let invoke = format!(
            r#"{{"type":"invoke","id":2,"request_id":"r1","session_id":"{session_id}","method":"list_apps","deadline_ms":1000,"arguments":{{}}}}"#
        );
        client.write_all(&FrameCodec::encode(invoke.as_bytes())?)?;
        let joined = handle
            .join()
            .map_err(|_| io::Error::other("the server thread panicked"))?;
        let (result, bytes) = joined;
        result?;
        Ok(bytes)
    })?;

    // Assert
    assert_eq!(
        bytes,
        b"anton-cu runtime: dropping stalled client (send blocked >2s)\n".to_vec()
    );
    Ok(())
}

#[test]
fn test_server_locked_writer_writes_and_flushes() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let out = Mutex::new(Vec::<u8>::new());
    let mut writer = LockedWriter { out: &out };

    // Act
    writer.write_all(b"stall")?;
    writer.flush()?;
    let bytes = match out.lock() {
        Ok(guard) => guard.clone(),
        Err(_) => return Err(io::Error::other("the output lock is poisoned").into()),
    };

    // Assert
    assert_eq!(bytes, b"stall".to_vec());
    Ok(())
}

#[test]
fn test_server_locked_writer_recovers_after_poisoned_output_lock()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let out = Mutex::new(Vec::<u8>::new());
    let poisoned = std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            let _guard = out
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            panic!("poison the output lock");
        });
        handle.join().is_err()
    });
    assert!(poisoned, "the helper thread poisons the output lock");
    let mut writer = LockedWriter { out: &out };

    // Act
    writer.write_all(b"after-poison")?;
    writer.flush()?;
    let bytes = out
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();

    // Assert
    assert_eq!(bytes, b"after-poison".to_vec());
    Ok(())
}

fn flatten_send(
    result: Result<Result<(), SendError>, ServerError>,
) -> Result<(), Box<dyn std::error::Error>> {
    result??;
    Ok(())
}

#[test]
fn test_server_connection_send_lock_serialises_whole_frames()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let (client, server) = UnixStream::pair()?;
    let lock = std::sync::Arc::new(ConnectionSendLock::new(server));
    let mut reader = Connection::new(client);

    // Act
    let (first, second) = std::thread::scope(|scope| -> Result<_, Box<dyn std::error::Error>> {
        let first_lock = std::sync::Arc::clone(&lock);
        let second_lock = std::sync::Arc::clone(&lock);
        let first = scope.spawn(move || first_lock.send(b"first-frame"));
        let second = scope.spawn(move || second_lock.send(b"second-frame"));
        let first = first
            .join()
            .map_err(|_| io::Error::other("first sender panicked"))?;
        let second = second
            .join()
            .map_err(|_| io::Error::other("second sender panicked"))?;
        Ok((first, second))
    })?;
    flatten_send(first)?;
    flatten_send(second)?;
    let mut received = vec![reader.read_frame()?, reader.read_frame()?];
    received.sort();

    // Assert
    assert_eq!(
        received,
        vec![b"first-frame".to_vec(), b"second-frame".to_vec()]
    );
    Ok(())
}

#[test]
fn test_server_ensure_token_returns_paths_error_when_the_root_is_a_file()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let base = tempfile::TempDir::new()?;
    let file = base.path().join("state");
    std::fs::write(&file, b"not a directory")?;
    let paths = InstallPaths::new(&file);

    // Act
    let result = ensure_token(&paths);

    // Assert
    assert_eq!(
        result,
        Err(ServerError::Paths(PathsError::Io(
            io::ErrorKind::AlreadyExists
        )))
    );
    Ok(())
}

fn send_json(stream: &mut UnixStream, value: &Value) -> Result<(), Box<dyn std::error::Error>> {
    let frame = FrameCodec::encode(&serde_json::to_vec(value)?)?;
    stream.write_all(&frame)?;
    Ok(())
}

fn read_json(stream: &mut UnixStream) -> Result<Value, Box<dyn std::error::Error>> {
    let body = Connection::new(stream).read_frame()?;
    Ok(serde_json::from_slice(&body)?)
}

fn hello_and_subscribe(
    stream: &mut UnixStream,
) -> Result<(String, String, String), Box<dyn std::error::Error>> {
    send_json(
        stream,
        &json!({
            "type": "hello",
            "id": 1,
            "protocol": crate::dispatch::PROTOCOL,
            "versions": [1],
            "token": TOKEN_TEXT,
        }),
    )?;
    let hello = read_json(stream)?;
    let session_id = hello["session_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("the hello reply has no session_id"))?
        .to_owned();
    let context = hello["observation_context"]
        .as_str()
        .ok_or_else(|| io::Error::other("the hello reply has no observation_context"))?
        .to_owned();
    send_json(
        stream,
        &json!({
            "type": "invoke",
            "id": 2,
            "request_id": "req-sub",
            "session_id": session_id,
            "method": "subscribe_system_state",
            "approval_token": TEST_APPROVAL_TEXT,
            "arguments": {},
            "deadline_ms": 1000,
        }),
    )?;
    let reply = read_json(stream)?;
    let subscription_id = reply["value"]["subscription_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("the subscribe reply has no subscription_id"))?
        .to_owned();
    Ok((session_id, context, subscription_id))
}

#[test]
fn test_server_serve_with_registry_releases_owner_on_close_and_keeps_other_owner()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let token = Token::parse(TOKEN_TEXT.as_bytes())?;
    let info = ServerInfo::default();
    let apps = TestPlatform::new();
    let shared = SharedSystemStateRegistry::new();
    let (mut client_a, server_a) = UnixStream::pair()?;
    let (mut client_b, server_b) = UnixStream::pair()?;

    // Act
    std::thread::scope(|scope| -> Result<(), Box<dyn std::error::Error>> {
        let token_ref = &token;
        let info_ref = &info;
        let apps_ref = &apps;
        let shared_a = shared.clone();
        let shared_b = shared.clone();
        let handle_a = scope.spawn(move || {
            let mut out = Vec::new();
            let result = serve_with_registry(
                server_a,
                token_ref,
                apps_ref,
                info_ref,
                &mut out,
                shared_a,
                PreviewStore::new(),
            );
            (result, out)
        });
        let handle_b = scope.spawn(move || {
            let mut out = Vec::new();
            let result = serve_with_registry(
                server_b,
                token_ref,
                apps_ref,
                info_ref,
                &mut out,
                shared_b,
                PreviewStore::new(),
            );
            (result, out)
        });
        let (session_a, _context_a, _id_a) = hello_and_subscribe(&mut client_a)?;
        let (session_b, context_b, id_b) = hello_and_subscribe(&mut client_b)?;
        assert_eq!(shared.lock().subscription_count(), 2);
        assert_eq!(shared.lock().active_observer_count(), 1);

        client_a.shutdown(Shutdown::Both)?;
        drop(client_a);
        let (result_a, _out_a) = handle_a
            .join()
            .map_err(|_| io::Error::other("the first connection thread panicked"))?;
        result_a?;
        let after_a_subscriptions = shared.lock().subscription_count();
        let after_a_observers = shared.lock().active_observer_count();
        let after_a = (after_a_subscriptions, after_a_observers);
        let owner_b = SubscriptionOwner {
            observation_context: context_b,
            connection_id: session_b,
        };
        let still_b = shared.lock().get(&owner_b, &id_b);
        client_b.shutdown(Shutdown::Both)?;
        drop(client_b);
        let (result_b, _out_b) = handle_b
            .join()
            .map_err(|_| io::Error::other("the second connection thread panicked"))?;
        result_b?;
        let after_b_subscriptions = shared.lock().subscription_count();
        let after_b_observers = shared.lock().active_observer_count();
        let after_b = (after_b_subscriptions, after_b_observers);

        // Assert
        assert_eq!((after_a.0, after_a.1), (1, 1));
        assert_eq!(still_b.map(|state| state.frontmost.pid), Ok(Some(42)));
        assert_eq!((after_b.0, after_b.1), (0, 0));
        assert_eq!(session_a.len(), 36);
        Ok(())
    })?;
    Ok(())
}

#[test]
fn test_server_serve_with_registry_releases_owner_on_malformed_frame()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let token = Token::parse(TOKEN_TEXT.as_bytes())?;
    let info = ServerInfo::default();
    let apps = TestPlatform::new();
    let shared = SharedSystemStateRegistry::new();
    let (mut client, server) = UnixStream::pair()?;

    // Act
    let count_after = std::thread::scope(|scope| -> Result<usize, Box<dyn std::error::Error>> {
        let token_ref = &token;
        let info_ref = &info;
        let apps_ref = &apps;
        let shared_thread = shared.clone();
        let handle = scope.spawn(move || {
            let mut out = Vec::new();
            let result = serve_with_registry(
                server,
                token_ref,
                apps_ref,
                info_ref,
                &mut out,
                shared_thread,
                PreviewStore::new(),
            );
            (result, out)
        });
        let (_session, _context, _id) = hello_and_subscribe(&mut client)?;
        assert_eq!(shared.lock().subscription_count(), 1);
        client.write_all(&FrameCodec::encode(b"not json")?)?;
        let (result, _out) = handle
            .join()
            .map_err(|_| io::Error::other("the connection thread panicked"))?;
        result?;
        Ok(shared.lock().subscription_count())
    })?;

    // Assert
    assert_eq!(count_after, 0);
    Ok(())
}

#[test]
fn test_server_preview_frame_is_shared_across_connections() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let token = Token::parse(TOKEN_TEXT.as_bytes())?;
    let info = ServerInfo::default();
    let apps = TestPlatform::new();
    let preview = PreviewStore::shared();
    let approval = test_approval()?;
    let (mut client_a, server_a) = UnixStream::pair()?;
    let (mut client_b, server_b) = UnixStream::pair()?;
    let frame = vec![0xFF, 0xD8, 0x42];

    // Act
    let reply = std::thread::scope(|scope| -> Result<Value, Box<dyn std::error::Error>> {
        let token_ref = &token;
        let approval_ref = &approval;
        let info_ref = &info;
        let apps_ref = &apps;
        let preview_a = preview.clone();
        let preview_b = preview.clone();
        let handle_a = scope.spawn(move || {
            let mut out = Vec::new();
            let result = serve_with_registry(
                server_a,
                token_ref,
                apps_ref,
                info_ref,
                &mut out,
                SharedSystemStateRegistry::new(),
                preview_a,
            );
            (result, out)
        });
        let handle_b = scope.spawn(move || {
            let mut out = Vec::new();
            let mut state = EngineState::with_shared(SharedSystemStateRegistry::new(), preview_b);
            state.peer_tier = PeerTier::Admin;
            let result = serve_with_state(
                server_b,
                ConnectionInputs {
                    token: token_ref,
                    approval: approval_ref,
                    info: info_ref,
                    stop: &TEST_STOP,
                },
                apps_ref,
                &mut out,
                state,
            );
            (result, out)
        });
        send_json(
            &mut client_a,
            &json!({
                "type": "hello",
                "id": 1,
                "protocol": crate::dispatch::PROTOCOL,
                "versions": [1],
                "token": TOKEN_TEXT,
            }),
        )?;
        let hello_a = read_json(&mut client_a)?;
        let session_a = hello_a["session_id"]
            .as_str()
            .ok_or_else(|| io::Error::other("the hello reply has no session_id"))?
            .to_owned();
        preview.start_session(&session_a);
        assert!(preview.put_frame(&session_a, frame.clone()));
        send_json(
            &mut client_b,
            &json!({
                "type": "hello",
                "id": 2,
                "protocol": crate::dispatch::PROTOCOL,
                "versions": [1],
                "token": TOKEN_TEXT,
            }),
        )?;
        let hello_b = read_json(&mut client_b)?;
        let session_b = hello_b["session_id"]
            .as_str()
            .ok_or_else(|| io::Error::other("the hello reply has no session_id"))?
            .to_owned();
        send_json(
            &mut client_b,
            &json!({
                "type": "admin",
                "id": 3,
                "admin_version": 1,
                "op": "preview.get",
                "session_id": session_b,
                "args": {"session_id": session_a},
            }),
        )?;
        let reply = read_json(&mut client_b)?;
        client_a.shutdown(Shutdown::Both)?;
        client_b.shutdown(Shutdown::Both)?;
        let (result_a, _out_a) = handle_a
            .join()
            .map_err(|_| io::Error::other("the first connection thread panicked"))?;
        result_a?;
        let (result_b, _out_b) = handle_b
            .join()
            .map_err(|_| io::Error::other("the second connection thread panicked"))?;
        result_b?;
        Ok(reply)
    })?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply["value"]["state"], json!("live"));
    assert_eq!(
        reply["value"]["frame_base64"],
        json!(cu_core::attachment::encode_base64(&frame))
    );
    Ok(())
}

#[test]
fn test_server_run_connections_rejects_peer_uid_with_log_and_no_reply()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let socket = paths.runtime_socket();
    let (sender, receiver) = mpsc::channel();
    let mut out = SignalWriter {
        signal: Some(sender),
        bytes: Vec::new(),
    };

    // Act
    let read = std::thread::scope(|scope| -> Result<usize, Box<dyn std::error::Error>> {
        let out_ref = &mut out;
        let paths_ref = &paths;
        let handle = scope.spawn(move || {
            let gate = |_stream: &UnixStream| PeerVerdict::Rejected(PeerRejection::Uid(4242));
            run_connections_with_gate(
                paths_ref,
                &MockProcessAndWindows::new(),
                &ServerInfo::default(),
                out_ref,
                1,
                &gate,
                Lifecycle {
                    stop: &TEST_STOP,
                    hook: &mut NoRecordingHook,
                },
            )
        });
        receiver.recv()?;
        let mut client = UnixStream::connect(&socket)?;
        let mut buffer = [0_u8; 1];
        let read = client.read(&mut buffer)?;
        let joined = handle
            .join()
            .map_err(|_| io::Error::other("the server thread panicked"))?;
        joined?;
        Ok(read)
    })?;

    // Assert
    assert_eq!(read, 0);
    assert_eq!(
        out.bytes,
        format!("{START_LINE}anton-cu runtime: rejected peer uid=4242\n").into_bytes()
    );
    Ok(())
}

#[test]
fn test_server_run_connections_rejects_peer_identity_with_log_and_no_reply()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let socket = paths.runtime_socket();
    let (sender, receiver) = mpsc::channel();
    let mut out = SignalWriter {
        signal: Some(sender),
        bytes: Vec::new(),
    };

    // Act
    let read = std::thread::scope(|scope| -> Result<usize, Box<dyn std::error::Error>> {
        let out_ref = &mut out;
        let paths_ref = &paths;
        let handle = scope.spawn(move || {
            let gate = |_stream: &UnixStream| PeerVerdict::Rejected(PeerRejection::Identity);
            run_connections_with_gate(
                paths_ref,
                &MockProcessAndWindows::new(),
                &ServerInfo::default(),
                out_ref,
                1,
                &gate,
                Lifecycle {
                    stop: &TEST_STOP,
                    hook: &mut NoRecordingHook,
                },
            )
        });
        receiver.recv()?;
        let mut client = UnixStream::connect(&socket)?;
        let mut buffer = [0_u8; 1];
        let read = client.read(&mut buffer)?;
        let joined = handle
            .join()
            .map_err(|_| io::Error::other("the server thread panicked"))?;
        joined?;
        Ok(read)
    })?;

    // Assert
    assert_eq!(read, 0);
    assert_eq!(
        out.bytes,
        format!("{START_LINE}anton-cu runtime: rejected peer identity\n").into_bytes()
    );
    Ok(())
}

fn preview_reply_for_tier(tier: PeerTier) -> Result<Value, Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let socket = paths.runtime_socket();
    let (sender, receiver) = mpsc::channel();
    let mut out = SignalWriter {
        signal: Some(sender),
        bytes: Vec::new(),
    };
    std::thread::scope(|scope| -> Result<Value, Box<dyn std::error::Error>> {
        let out_ref = &mut out;
        let paths_ref = &paths;
        let handle = scope.spawn(move || {
            let gate = move |_stream: &UnixStream| PeerVerdict::Accepted(tier);
            run_connections_with_gate(
                paths_ref,
                &MockProcessAndWindows::new(),
                &ServerInfo::default(),
                out_ref,
                1,
                &gate,
                Lifecycle {
                    stop: &TEST_STOP,
                    hook: &mut NoRecordingHook,
                },
            )
        });
        receiver.recv()?;
        let token = std::fs::read_to_string(paths.runtime_token())?;
        let mut client = UnixStream::connect(&socket)?;
        send_json(
            &mut client,
            &json!({
                "type": "hello",
                "id": 1,
                "protocol": crate::dispatch::PROTOCOL,
                "versions": [1],
                "token": token,
            }),
        )?;
        let hello = read_json(&mut client)?;
        let session_id = hello["session_id"]
            .as_str()
            .ok_or_else(|| io::Error::other("the hello reply has no session_id"))?
            .to_owned();
        send_json(
            &mut client,
            &json!({
                "type": "admin",
                "id": 2,
                "admin_version": 1,
                "op": "preview.get",
                "session_id": session_id,
                "args": {},
            }),
        )?;
        let reply = read_json(&mut client)?;
        client.shutdown(Shutdown::Both)?;
        let joined = handle
            .join()
            .map_err(|_| io::Error::other("the server thread panicked"))?;
        joined?;
        Ok(reply)
    })
}

#[test]
fn test_server_gate_admin_tier_admits_admin_ops() -> Result<(), Box<dyn std::error::Error>> {
    // Act
    let reply = preview_reply_for_tier(PeerTier::Admin)?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply["value"]["ok"], json!(true));
    assert_eq!(reply["value"]["state"], json!("waiting"));
    Ok(())
}

#[test]
fn test_server_gate_tool_tier_refuses_admin_ops() -> Result<(), Box<dyn std::error::Error>> {
    // Act
    let reply = preview_reply_for_tier(PeerTier::Tool)?;

    // Assert
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error_code"], json!("unauthorized"));
    assert_eq!(
        reply["error"],
        json!("admin requests require an admin-tier peer")
    );
    Ok(())
}

#[test]
fn test_server_preview_frame_never_reaches_stderr() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let token = Token::parse(TOKEN_TEXT.as_bytes())?;
    let info = ServerInfo::default();
    let apps = TestPlatform::new();
    let preview = PreviewStore::shared();
    let approval = test_approval()?;
    let frame = vec![0xFF, 0xD8, 0x42, 0x19];
    preview.start_session("preview-session");
    assert!(preview.put_frame("preview-session", frame.clone()));
    let mut state = EngineState::with_shared(SharedSystemStateRegistry::new(), preview);
    state.peer_tier = PeerTier::Admin;
    let (mut client, server) = UnixStream::pair()?;

    // Act
    let (reply, out) = std::thread::scope(
        |scope| -> Result<(Value, Vec<u8>), Box<dyn std::error::Error>> {
            let token_ref = &token;
            let approval_ref = &approval;
            let info_ref = &info;
            let apps_ref = &apps;
            let handle = scope.spawn(move || {
                let mut out = Vec::new();
                let result = serve_with_state(
                    server,
                    ConnectionInputs {
                        token: token_ref,
                        approval: approval_ref,
                        info: info_ref,
                        stop: &TEST_STOP,
                    },
                    apps_ref,
                    &mut out,
                    state,
                );
                (result, out)
            });
            send_json(
                &mut client,
                &json!({
                    "type": "hello",
                    "id": 1,
                    "protocol": crate::dispatch::PROTOCOL,
                    "versions": [1],
                    "token": TOKEN_TEXT,
                }),
            )?;
            let hello = read_json(&mut client)?;
            let session_id = hello["session_id"]
                .as_str()
                .ok_or_else(|| io::Error::other("the hello reply has no session_id"))?
                .to_owned();
            send_json(
                &mut client,
                &json!({
                    "type": "admin",
                    "id": 2,
                    "admin_version": 1,
                    "op": "preview.get",
                    "session_id": session_id,
                    "args": {"session_id": "preview-session"},
                }),
            )?;
            let reply = read_json(&mut client)?;
            client.shutdown(Shutdown::Both)?;
            let (result, out) = handle
                .join()
                .map_err(|_| io::Error::other("the connection thread panicked"))?;
            result?;
            Ok((reply, out))
        },
    )?;

    // Assert
    assert_eq!(reply["value"]["state"], json!("live"));
    assert_eq!(
        reply["value"]["frame_base64"],
        json!(cu_core::attachment::encode_base64(&frame))
    );
    assert_eq!(out, Vec::<u8>::new());
    Ok(())
}

#[test]
fn test_server_run_connections_uses_the_codesign_gate() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let socket = paths.runtime_socket();
    let (sender, receiver) = mpsc::channel();
    let mut out = SignalWriter {
        signal: Some(sender),
        bytes: Vec::new(),
    };
    let read = std::thread::scope(|scope| -> Result<usize, Box<dyn std::error::Error>> {
        let out_ref = &mut out;
        let paths_ref = &paths;
        let handle = scope.spawn(move || {
            run_connections(
                paths_ref,
                &MockProcessAndWindows::new(),
                &ServerInfo::default(),
                out_ref,
                1,
                Lifecycle {
                    stop: &TEST_STOP,
                    hook: &mut NoRecordingHook,
                },
            )
        });
        receiver.recv()?;
        let mut client = UnixStream::connect(&socket)?;
        let mut buffer = [0_u8; 1];
        let read = client.read(&mut buffer)?;
        let joined = handle
            .join()
            .map_err(|_| io::Error::other("the server thread panicked"))?;
        joined?;
        Ok(read)
    })?;

    // Assert: the unsigned test peer is rejected with the log line and no reply.
    assert_eq!(read, 0);
    assert_eq!(
        out.bytes,
        format!("{START_LINE}anton-cu runtime: rejected peer identity\n").into_bytes()
    );
    Ok(())
}

mod lifecycle_platform {
    use super::*;

    mockall::mock! {
        pub Platform {}
        impl ProcessAndWindows for Platform {
            fn running_apps(&self) -> Result<Vec<AppId>, PlatformError>;
            fn list_apps(&self, running_only: bool) -> Result<Vec<AppEntry>, PlatformError>;
            fn windows(&self) -> Result<Vec<PlatformWindow>, PlatformError>;
            fn supplemental_windows(
                &self,
                pid: i32,
                timeout_seconds: f32,
            ) -> Result<Vec<SupplementalWindow>, PlatformError>;
            fn app_label(&self, pid: i32) -> Option<AppLabel>;
            fn launch_app(
                &self,
                app: &str,
                timeout: Duration,
            ) -> Result<Option<i32>, PlatformError>;
            fn frontmost_pid(&self) -> Option<i32>;
            fn activate_application(
                &self,
                pid: i32,
                window_id: Option<u32>,
            ) -> Result<(), PlatformError>;
        }
        impl HandlerPlatform for Platform {
            fn clock<'a>(&'a self) -> Option<&'a dyn Clock>;
        }
    }
}

use lifecycle_platform::MockPlatform as MockLifecyclePlatform;

static SERVER_LIFECYCLE_CLOCK: OnceLock<MockClock> = OnceLock::new();

fn server_lifecycle_clock() -> &'static MockClock {
    SERVER_LIFECYCLE_CLOCK.get_or_init(|| {
        let mut clock = MockClock::new();
        let ticks: Arc<Mutex<VecDeque<Duration>>> = Arc::new(Mutex::new(VecDeque::from([
            Duration::ZERO,
            Duration::from_millis(500),
            Duration::from_millis(500),
        ])));
        clock.expect_now().times(3).returning(move || {
            let mut guard = match ticks.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.pop_front().unwrap_or(Duration::from_millis(500))
        });
        clock
    })
}

#[test]
fn test_server_serve_with_state_writes_the_expiry_interruption_line()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let token = Token::parse(TOKEN_TEXT.as_bytes())?;
    let info = ServerInfo::default();
    let _clock = server_lifecycle_clock();
    let mut platform = MockLifecyclePlatform::new();
    platform.expect_clock().times(2).returning(|| {
        SERVER_LIFECYCLE_CLOCK
            .get()
            .map(|clock| clock as &dyn Clock)
    });
    platform
        .expect_list_apps()
        .with(mockall::predicate::eq(false))
        .times(1)
        .returning(|_| Ok(vec![AppEntry::new("Ada", "com.example.ada", 42)]));
    let (mut client, server) = UnixStream::pair()?;
    let state = EngineState::default();
    let approval = test_approval()?;

    // Act
    let (reply, out) = std::thread::scope(
        |scope| -> Result<(Value, Vec<u8>), Box<dyn std::error::Error>> {
            let token_ref = &token;
            let approval_ref = &approval;
            let info_ref = &info;
            let platform_ref = &platform;
            let handle = scope.spawn(move || {
                let mut out = Vec::new();
                let result = serve_with_state(
                    server,
                    ConnectionInputs {
                        token: token_ref,
                        approval: approval_ref,
                        info: info_ref,
                        stop: &TEST_STOP,
                    },
                    platform_ref,
                    &mut out,
                    state,
                );
                (result, out)
            });
            send_json(
                &mut client,
                &json!({
                    "type": "hello",
                    "id": 1,
                    "protocol": crate::dispatch::PROTOCOL,
                    "versions": [1],
                    "token": TOKEN_TEXT,
                }),
            )?;
            let hello = read_json(&mut client)?;
            let session_id = hello["session_id"]
                .as_str()
                .ok_or_else(|| io::Error::other("the hello reply has no session_id"))?
                .to_owned();
            send_json(
                &mut client,
                &json!({
                    "type": "invoke",
                    "id": 2,
                    "request_id": "req-expire",
                    "session_id": session_id,
                    "method": "list_apps",
                    "arguments": {},
                    "deadline_ms": 100,
                }),
            )?;
            let reply = read_json(&mut client)?;
            client.shutdown(Shutdown::Both)?;
            let (result, out) = handle
                .join()
                .map_err(|_| io::Error::other("the connection thread panicked"))?;
            result?;
            Ok((reply, out))
        },
    )?;

    // Assert
    assert_eq!(reply["id"], json!(2));
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["request_id"], json!("req-expire"));
    assert_eq!(reply["error_code"], json!("deadline_exceeded"));
    assert_eq!(
        reply["error"],
        json!("runtime request deadline exceeded; if input started, re-observe before retrying")
    );
    assert_eq!(reply["error"].as_str().map(str::len), Some(79));
    let text = String::from_utf8(out)?;
    assert_eq!(text.matches('\n').count(), 1);
    let line: Value = serde_json::from_str(&text)?;
    assert_eq!(line["request_id"], json!("req-expire"));
    assert_eq!(line["method"], json!("list_apps"));
    assert_eq!(line["error_code"], json!("deadline_exceeded"));
    Ok(())
}

#[test]
fn test_server_serve_with_state_releases_the_owned_menu_token_on_close()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let token = Token::parse(TOKEN_TEXT.as_bytes())?;
    let menu_owners = SharedMenuOwners::new();
    let state = EngineState::with_shared_input(
        SharedSystemStateRegistry::new(),
        PreviewStore::new(),
        SharedInputState::new(),
    )
    .with_menu_owners(menu_owners.clone());
    let (mut client, server) = UnixStream::pair()?;
    let hello = json!({
        "type": "hello",
        "id": 1,
        "protocol": "ANTON-CU-UDS-1",
        "versions": [1],
        "token": TOKEN_TEXT,
        "observation_context": "8421F7FB-16EA-4E68-81F9-ED13EFBE45A1",
        "recording_task_id": "0F0E0D0C-0B0A-4908-8706-050403020100",
        "context_menu_owner": "create",
    });
    client.write_all(&FrameCodec::encode(serde_json::to_vec(&hello)?.as_slice())?)?;
    client.shutdown(Shutdown::Write)?;
    let mut out: Vec<u8> = Vec::new();
    let approval = test_approval()?;

    // Act
    let result = serve_with_state(
        server,
        ConnectionInputs {
            token: &token,
            approval: &approval,
            info: &ServerInfo::default(),
            stop: &TEST_STOP,
        },
        &MockProcessAndWindows::new(),
        &mut out,
        state,
    );

    // Assert
    assert_eq!(result, Ok(()));
    let reply = Connection::new(client).read_frame()?;
    let value: Value = serde_json::from_slice(&reply)?;
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["context_menu_owner"].as_str().map(str::len), Some(72));
    assert!(
        menu_owners.is_empty(),
        "logical close removed the owned token"
    );
    Ok(())
}

fn watchdog_clock_sequence(values: Vec<u64>) -> MockClock {
    let calls = values.len();
    let ticks: Arc<Mutex<VecDeque<Duration>>> = Arc::new(Mutex::new(
        values.into_iter().map(Duration::from_millis).collect(),
    ));
    let mut clock = MockClock::new();
    clock.expect_now().times(calls).returning(move || {
        let mut guard = match ticks.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.pop_front().unwrap_or(Duration::MAX)
    });
    clock
}

#[test]
fn test_server_sync_watchdog_not_due_keeps_listening() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let mut listener = bind(&paths)?;
    let socket_path = paths.runtime_socket();
    let mut identity = socket_identity(&socket_path)?;
    let clock = watchdog_clock_sequence(vec![0, 1_000]);
    let mut watchdog = Watchdog::new(&clock);
    let shared = SharedWatchdogStatus::new(watchdog.arm());

    // Act
    let outcome = sync_watchdog(&mut watchdog, &mut listener, &paths, &mut identity, &shared);

    // Assert
    assert_eq!(outcome, TickOutcome::Idle);
    assert_eq!(watchdog.status(), WatchdogStatus::Listening);
    assert_eq!(shared.get(), WatchdogStatus::Listening);
    Ok(())
}

#[test]
fn test_server_sync_watchdog_path_missing_schedules_rebind_and_updates_shared()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let mut listener = bind(&paths)?;
    let socket_path = paths.runtime_socket();
    let mut identity = socket_identity(&socket_path)?;
    std::fs::remove_file(&socket_path)?;
    let clock = watchdog_clock_sequence(vec![0, 15_000]);
    let mut watchdog = Watchdog::new(&clock);
    let shared = SharedWatchdogStatus::new(watchdog.arm());

    // Act
    let outcome = sync_watchdog(&mut watchdog, &mut listener, &paths, &mut identity, &shared);

    // Assert
    assert_eq!(
        outcome,
        TickOutcome::Rebind {
            reason: RebindReason::PathMissingOrReplaced,
            delay: Duration::from_millis(500),
        }
    );
    assert_eq!(watchdog.status(), WatchdogStatus::Rebinding);
    assert_eq!(
        watchdog.last_reason(),
        Some(RebindReason::PathMissingOrReplaced)
    );
    assert_eq!(shared.get(), WatchdogStatus::Rebinding);
    Ok(())
}

#[test]
fn test_server_sync_watchdog_rebinds_after_backoff_and_restores_listening()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let mut listener = bind(&paths)?;
    let socket_path = paths.runtime_socket();
    let mut identity = socket_identity(&socket_path)?;
    std::fs::remove_file(&socket_path)?;
    let clock = watchdog_clock_sequence(vec![0, 15_000, 15_500]);
    let mut watchdog = Watchdog::new(&clock);
    let shared = SharedWatchdogStatus::new(watchdog.arm());
    let first = sync_watchdog(&mut watchdog, &mut listener, &paths, &mut identity, &shared);

    // Act
    let second = sync_watchdog(&mut watchdog, &mut listener, &paths, &mut identity, &shared);
    let rebound_identity = socket_identity(&socket_path)?;
    let connected = UnixStream::connect(&socket_path).map(|_| ());

    // Assert
    assert_eq!(
        first,
        TickOutcome::Rebind {
            reason: RebindReason::PathMissingOrReplaced,
            delay: Duration::from_millis(500),
        }
    );
    assert_eq!(second, TickOutcome::Listening);
    assert_eq!(watchdog.status(), WatchdogStatus::Listening);
    assert_eq!(watchdog.retry(), 0);
    assert_eq!(watchdog.last_reason(), None);
    assert_eq!(shared.get(), WatchdogStatus::Listening);
    assert_eq!(identity, rebound_identity);
    assert!(socket_path.exists(), "the rebound socket path exists");
    assert!(matches!(connected, Ok(())));
    Ok(())
}

#[test]
fn test_server_sync_watchdog_rebind_failure_keeps_rebinding_with_next_backoff()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let mut listener = bind(&paths)?;
    let socket_path = paths.runtime_socket();
    let mut identity = socket_identity(&socket_path)?;
    std::fs::remove_file(&socket_path)?;
    std::fs::create_dir(&socket_path)?;
    let clock = watchdog_clock_sequence(vec![0, 15_000, 15_500]);
    let mut watchdog = Watchdog::new(&clock);
    let shared = SharedWatchdogStatus::new(watchdog.arm());
    let first = sync_watchdog(&mut watchdog, &mut listener, &paths, &mut identity, &shared);

    // Act
    let second = sync_watchdog(&mut watchdog, &mut listener, &paths, &mut identity, &shared);

    // Assert
    assert_eq!(
        first,
        TickOutcome::Rebind {
            reason: RebindReason::PathMissingOrReplaced,
            delay: Duration::from_millis(500),
        }
    );
    assert_eq!(
        second,
        TickOutcome::Rebind {
            reason: RebindReason::PathMissingOrReplaced,
            delay: Duration::from_millis(1_000),
        }
    );
    assert_eq!(watchdog.retry(), 2);
    assert_eq!(watchdog.status(), WatchdogStatus::Rebinding);
    assert_eq!(shared.get(), WatchdogStatus::Rebinding);
    Ok(())
}

fn admin_status_reply_for_connections() -> Result<Value, Box<dyn std::error::Error>> {
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let socket = paths.runtime_socket();
    let (sender, receiver) = mpsc::channel();
    let mut out = SignalWriter {
        signal: Some(sender),
        bytes: Vec::new(),
    };
    std::thread::scope(|scope| -> Result<Value, Box<dyn std::error::Error>> {
        let out_ref = &mut out;
        let paths_ref = &paths;
        let handle = scope.spawn(move || {
            let gate = move |_stream: &UnixStream| PeerVerdict::Accepted(PeerTier::Admin);
            run_connections_with_gate(
                paths_ref,
                &MockProcessAndWindows::new(),
                &ServerInfo::default(),
                out_ref,
                1,
                &gate,
                Lifecycle {
                    stop: &TEST_STOP,
                    hook: &mut NoRecordingHook,
                },
            )
        });
        receiver.recv()?;
        let token = std::fs::read_to_string(paths.runtime_token())?;
        let mut client = UnixStream::connect(&socket)?;
        send_json(
            &mut client,
            &json!({
                "type": "hello",
                "id": 1,
                "protocol": crate::dispatch::PROTOCOL,
                "versions": [1],
                "token": token,
            }),
        )?;
        let hello = read_json(&mut client)?;
        let session_id = hello["session_id"]
            .as_str()
            .ok_or_else(|| io::Error::other("the hello reply has no session_id"))?
            .to_owned();
        send_json(
            &mut client,
            &json!({
                "type": "admin",
                "id": 2,
                "admin_version": 1,
                "op": "status.get",
                "session_id": session_id,
                "args": {},
            }),
        )?;
        let reply = read_json(&mut client)?;
        client.shutdown(Shutdown::Both)?;
        let joined = handle
            .join()
            .map_err(|_| io::Error::other("the server thread panicked"))?;
        joined?;
        Ok(reply)
    })
}

#[test]
fn test_server_run_connections_status_get_reports_watchdog_listening()
-> Result<(), Box<dyn std::error::Error>> {
    // Act
    let reply = admin_status_reply_for_connections()?;

    // Assert
    assert_eq!(reply["ok"], json!(true));
    assert_eq!(reply["value"]["status"], json!("listening"));
    Ok(())
}

mod lifecycle_hook {
    use cu_service::lifecycle::LifecycleHook;

    mockall::mock! {
        pub Hook {}
        impl LifecycleHook for Hook {
            fn on_startup(&mut self);
            fn on_shutdown(&mut self);
        }
    }
}

use lifecycle_hook::MockHook;

#[test]
fn test_server_error_already_running_display() {
    // Act
    let message = ServerError::AlreadyRunning.to_string();

    // Assert
    assert_eq!(
        message,
        "already running: the single-instance lock is held by another instance"
    );
}

#[test]
fn test_server_acquire_instance_lock_maps_held_to_already_running()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    paths.ensure_root()?;
    let _held = SingleInstanceLock::acquire(&paths.runtime_lock())?;

    // Act
    let result = acquire_instance_lock(&paths).err();

    // Assert
    assert_eq!(result, Some(ServerError::AlreadyRunning));
    Ok(())
}

#[test]
fn test_server_acquire_instance_lock_maps_io_kind() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    paths.ensure_root()?;
    std::fs::create_dir(paths.runtime_lock())?;

    // Act
    let result = acquire_instance_lock(&paths).err();

    // Assert
    assert_eq!(result, Some(ServerError::Io(io::ErrorKind::IsADirectory)));
    Ok(())
}

#[test]
fn test_server_already_running_when_lock_is_held() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    paths.ensure_root()?;
    let _held = SingleInstanceLock::acquire(&paths.runtime_lock())?;
    let stop = AtomicBool::new(false);
    let gate = |_stream: &UnixStream| PeerVerdict::Accepted(PeerTier::Admin);
    let mut out: Vec<u8> = Vec::new();

    // Act
    let result = run_connections_with_gate(
        &paths,
        &MockProcessAndWindows::new(),
        &ServerInfo::default(),
        &mut out,
        1,
        &gate,
        Lifecycle {
            stop: &stop,
            hook: &mut NoRecordingHook,
        },
    );

    // Assert
    assert_eq!(result, Err(ServerError::AlreadyRunning));
    assert_eq!(out, Vec::<u8>::new());
    assert!(!paths.runtime_token().exists());
    Ok(())
}

#[test]
fn test_server_stop_flag_removes_socket_and_releases_lock() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let socket = paths.runtime_socket();
    let stop = AtomicBool::new(false);
    let (sender, receiver) = mpsc::channel();
    let mut out = SignalWriter {
        signal: Some(sender),
        bytes: Vec::new(),
    };

    // Act
    let socket_present = std::thread::scope(|scope| -> Result<bool, Box<dyn std::error::Error>> {
        let out_ref = &mut out;
        let paths_ref = &paths;
        let stop_ref = &stop;
        let handle = scope.spawn(move || {
            let gate = |_stream: &UnixStream| PeerVerdict::Accepted(PeerTier::Admin);
            run_connections_with_gate(
                paths_ref,
                &MockProcessAndWindows::new(),
                &ServerInfo::default(),
                out_ref,
                usize::MAX,
                &gate,
                Lifecycle {
                    stop: stop_ref,
                    hook: &mut NoRecordingHook,
                },
            )
        });
        receiver.recv()?;
        let socket_present = socket.exists();
        stop.store(true, Ordering::SeqCst);
        let joined = handle
            .join()
            .map_err(|_| io::Error::other("the server thread panicked"))?;
        joined?;
        Ok(socket_present)
    })?;

    // Assert
    assert!(socket_present, "the socket exists before stop");
    assert!(!socket.exists(), "shutdown removes the socket path");
    let reacquired = SingleInstanceLock::acquire(&paths.runtime_lock()).map(|_lock| ());
    assert_eq!(reacquired, Ok(()));
    Ok(())
}

#[test]
fn test_server_hook_receives_startup_then_shutdown() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let stop = AtomicBool::new(false);
    let mut hook = MockHook::new();
    let mut sequence = mockall::Sequence::new();
    hook.expect_on_startup()
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|| ());
    hook.expect_on_shutdown()
        .times(1)
        .in_sequence(&mut sequence)
        .returning(|| ());
    let (sender, receiver) = mpsc::channel();
    let mut out = SignalWriter {
        signal: Some(sender),
        bytes: Vec::new(),
    };

    // Act
    std::thread::scope(|scope| -> Result<(), Box<dyn std::error::Error>> {
        let out_ref = &mut out;
        let paths_ref = &paths;
        let stop_ref = &stop;
        let hook_ref = &mut hook;
        let handle = scope.spawn(move || {
            let gate = |_stream: &UnixStream| PeerVerdict::Accepted(PeerTier::Admin);
            run_connections_with_gate(
                paths_ref,
                &MockProcessAndWindows::new(),
                &ServerInfo::default(),
                out_ref,
                usize::MAX,
                &gate,
                Lifecycle {
                    stop: stop_ref,
                    hook: hook_ref,
                },
            )
        });
        receiver.recv()?;
        stop.store(true, Ordering::SeqCst);
        let joined = handle
            .join()
            .map_err(|_| io::Error::other("the server thread panicked"))?;
        joined?;
        Ok(())
    })?;

    // Assert
    hook.checkpoint();
    Ok(())
}

#[test]
fn test_server_connection_thread_notices_stop_and_closes() -> Result<(), Box<dyn std::error::Error>>
{
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    let socket = paths.runtime_socket();
    let stop = AtomicBool::new(false);
    let (sender, receiver) = mpsc::channel();
    let mut out = SignalWriter {
        signal: Some(sender),
        bytes: Vec::new(),
    };

    // Act
    std::thread::scope(|scope| -> Result<(), Box<dyn std::error::Error>> {
        let out_ref = &mut out;
        let paths_ref = &paths;
        let stop_ref = &stop;
        let handle = scope.spawn(move || {
            let gate = |_stream: &UnixStream| PeerVerdict::Accepted(PeerTier::Admin);
            run_connections_with_gate(
                paths_ref,
                &MockProcessAndWindows::new(),
                &ServerInfo::default(),
                out_ref,
                usize::MAX,
                &gate,
                Lifecycle {
                    stop: stop_ref,
                    hook: &mut NoRecordingHook,
                },
            )
        });
        receiver.recv()?;
        let token = std::fs::read_to_string(paths.runtime_token())?;
        let mut client = UnixStream::connect(&socket)?;
        send_json(
            &mut client,
            &json!({
                "type": "hello",
                "id": 1,
                "protocol": crate::dispatch::PROTOCOL,
                "versions": [1],
                "token": token,
            }),
        )?;
        let hello = read_json(&mut client)?;
        assert_eq!(hello["ok"], json!(true));
        stop.store(true, Ordering::SeqCst);
        let joined = handle
            .join()
            .map_err(|_| io::Error::other("the server thread panicked"))?;
        joined?;
        let mut byte = [0_u8; 1];
        let read = client.read(&mut byte)?;

        // Assert
        assert_eq!(read, 0, "stop closes the idle connection");
        Ok(())
    })?;
    Ok(())
}

#[test]
fn test_server_serve_with_state_stops_on_pending_when_stop_is_set()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let token = Token::parse(TOKEN_TEXT.as_bytes())?;
    let approval = test_approval()?;
    let (client, server) = UnixStream::pair()?;
    server.set_nonblocking(true)?;
    let stop = AtomicBool::new(true);
    let mut out: Vec<u8> = Vec::new();

    // Act
    let result = serve_with_state(
        server,
        ConnectionInputs {
            token: &token,
            approval: &approval,
            info: &ServerInfo::default(),
            stop: &stop,
        },
        &MockProcessAndWindows::new(),
        &mut out,
        EngineState::default(),
    );

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(out, Vec::<u8>::new());
    drop(client);
    Ok(())
}

#[test]
fn test_server_remove_runtime_socket_removes_the_socket_path()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    paths.ensure_root()?;
    std::fs::write(paths.runtime_socket(), b"stale")?;

    // Act
    remove_runtime_socket(&paths)?;

    // Assert
    assert!(!paths.runtime_socket().exists());
    Ok(())
}

#[test]
fn test_server_remove_runtime_socket_ignores_a_missing_path()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());

    // Act
    let result = remove_runtime_socket(&paths);

    // Assert
    assert_eq!(result, Ok(()));
    Ok(())
}

#[test]
fn test_server_remove_runtime_socket_returns_io_error_for_other_failures()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let paths = InstallPaths::new(root.path());
    paths.ensure_root()?;
    std::fs::create_dir(paths.runtime_socket())?;

    // Act
    let result = remove_runtime_socket(&paths);

    // Assert
    assert!(matches!(result, Err(ServerError::Io(_))));
    Ok(())
}

struct RecordingPlatform {
    clock: Arc<dyn Clock + Send + Sync>,
    sink_slot: Arc<Mutex<Option<EventSink>>>,
    probe: Option<Arc<dyn SecureInputProbe>>,
}

impl ProcessAndWindows for RecordingPlatform {
    fn running_apps(&self) -> Result<Vec<AppId>, PlatformError> {
        Ok(Vec::new())
    }

    fn list_apps(&self, _running_only: bool) -> Result<Vec<AppEntry>, PlatformError> {
        Ok(Vec::new())
    }

    fn windows(&self) -> Result<Vec<PlatformWindow>, PlatformError> {
        Ok(Vec::new())
    }

    fn supplemental_windows(
        &self,
        _pid: i32,
        _timeout_seconds: f32,
    ) -> Result<Vec<SupplementalWindow>, PlatformError> {
        Ok(Vec::new())
    }

    fn app_label(&self, _pid: i32) -> Option<AppLabel> {
        None
    }

    fn launch_app(&self, _app: &str, _timeout: Duration) -> Result<Option<i32>, PlatformError> {
        Ok(None)
    }

    fn frontmost_pid(&self) -> Option<i32> {
        Some(7)
    }

    fn activate_application(
        &self,
        _pid: i32,
        _window_id: Option<u32>,
    ) -> Result<(), PlatformError> {
        Ok(())
    }
}

impl HandlerPlatform for RecordingPlatform {
    fn recording_clock(&self) -> Option<Arc<dyn Clock + Send + Sync>> {
        Some(Arc::clone(&self.clock))
    }

    fn recording_source(&self) -> Option<Box<dyn RecordingSource + Send>> {
        let slot = Arc::clone(&self.sink_slot);
        let stop_slot = Arc::clone(&self.sink_slot);
        let mut source = MockRecordingSource::new();
        source
            .expect_arm()
            .with(mockall::predicate::always())
            .times(1)
            .returning(move |sink| {
                *slot
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(sink);
            });
        source.expect_start().times(1).returning(|| Ok(()));
        source.expect_stop().times(1).returning(move || {
            let _ = stop_slot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take();
        });
        Some(Box::new(source))
    }

    fn secure_input_probe(&self) -> Option<Arc<dyn SecureInputProbe>> {
        self.probe.clone()
    }
}

#[test]
fn test_server_recording_coordinator_wires_live_source_and_secure_probe()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange: a platform that supplies a live source and a secure-input probe.
    let temp = tempfile::TempDir::new()?;
    let root = temp.path().join("state");
    let paths = InstallPaths::new(&root);
    let mut clock = MockClock::new();
    clock
        .expect_now()
        .times(3)
        .returning(|| Duration::from_millis(1000));
    let mut probe = MockSecureInputProbe::new();
    probe.expect_owner_pid().times(1).return_const(Some(7));
    let sink_slot = Arc::new(Mutex::new(None));
    let platform = RecordingPlatform {
        clock: Arc::new(clock),
        sink_slot: Arc::clone(&sink_slot),
        probe: Some(Arc::new(probe)),
    };
    let coordinator = platform
        .recording_coordinator(paths.state_root().join(RECORDINGS_DIR))
        .ok_or_else(|| io::Error::other("recording coordinator missing"))?;
    let token = Token::parse(TOKEN_TEXT.as_bytes())?;
    let approval = test_approval()?;
    let mut state = EngineState::default().with_recording(Some(coordinator));
    state.peer_tier = PeerTier::Admin;
    let (mut client, server) = UnixStream::pair()?;

    // Act: a service-level recording.start writes events from the live source.
    let (session_id, stop_reply) = std::thread::scope(
        |scope| -> Result<(String, Value), Box<dyn std::error::Error>> {
            let token_ref = &token;
            let approval_ref = &approval;
            let platform_ref = &platform;
            let handle = scope.spawn(move || {
                let mut out = Vec::new();
                let result = serve_with_state(
                    server,
                    ConnectionInputs {
                        token: token_ref,
                        approval: approval_ref,
                        info: &ServerInfo::default(),
                        stop: &TEST_STOP,
                    },
                    platform_ref,
                    &mut out,
                    state,
                );
                (result, out)
            });
            send_json(
                &mut client,
                &json!({
                    "type": "hello",
                    "id": 1,
                    "protocol": crate::dispatch::PROTOCOL,
                    "versions": [1],
                    "token": TOKEN_TEXT,
                }),
            )?;
            let hello = read_json(&mut client)?;
            let service_session = hello["session_id"]
                .as_str()
                .ok_or_else(|| io::Error::other("the hello reply has no session_id"))?
                .to_owned();
            send_json(
                &mut client,
                &json!({
                    "type": "admin",
                    "id": 2,
                    "admin_version": 1,
                    "op": "recording.start",
                    "session_id": service_session,
                    "args": {"consent": true},
                }),
            )?;
            let started = read_json(&mut client)?;
            let recording_session = started["value"]["session_id"]
                .as_str()
                .ok_or_else(|| io::Error::other("the start reply has no session_id"))?
                .to_owned();
            let sink = sink_slot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take()
                .ok_or_else(|| io::Error::other("the source was not armed"))?;
            let mut event =
                RecordedEvent::new(EventKind::KeyboardTextInput, EventSource::EventTap, 5);
            event.target = Some(TargetIdentity {
                pid: Some(7),
                ..TargetIdentity::default()
            });
            event.app = Some(EventApp {
                bundle_identifier: Some("com.example.app".to_owned()),
                name: None,
            });
            event.value = Some("hunter2".to_owned());
            event.key = Some("h".to_owned());
            sink.send(event)
                .map_err(|_| io::Error::other("sink closed"))?;
            drop(sink);
            send_json(
                &mut client,
                &json!({
                    "type": "admin",
                    "id": 3,
                    "admin_version": 1,
                    "op": "recording.stop",
                    "session_id": service_session,
                    "args": {"session_id": recording_session},
                }),
            )?;
            let stop_reply = read_json(&mut client)?;
            client.shutdown(Shutdown::Both)?;
            let (result, _out) = handle
                .join()
                .map_err(|_| io::Error::other("the connection thread panicked"))?;
            result?;
            Ok((recording_session, stop_reply))
        },
    )?;

    // Assert: the live event is stored with secureInput and no text.
    let events_url = paths
        .state_root()
        .join(RECORDINGS_DIR)
        .join(&session_id)
        .join("events.jsonl");
    let events = JSONLStore::new(&events_url).read_all()?;
    assert_eq!(stop_reply["value"]["ok"], json!(true));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, EventKind::KeyboardTextInput);
    assert_eq!(events[0].secure_input, Some(true));
    assert_eq!(events[0].value, None);
    assert_eq!(events[0].key, None);
    assert_eq!(
        events[0]
            .app
            .as_ref()
            .and_then(|app| app.bundle_identifier.as_deref()),
        Some("com.example.app")
    );
    Ok(())
}

#[test]
fn test_server_connection_preview_store_derives_from_coordinator_or_shared()
-> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let temp = tempfile::TempDir::new()?;
    let coordinator = RecordingCoordinator::new(
        temp.path().join(RECORDINGS_DIR),
        Arc::new(TestPlatform::new()),
    );
    let store = coordinator.preview_store();
    store.start_session("live");
    assert!(store.put_frame("live", vec![0xFF, 0xD8]));

    // Act
    let derived = super::connection_preview_store(Some(&coordinator));
    let shared = super::connection_preview_store(None);

    // Assert
    assert_eq!(derived.live_session_count(), 1);
    assert_eq!(
        derived.preview_get(Some("live"), &|| true),
        Ok(PreviewReply {
            state: PreviewState::Live,
            frame_jpeg: Some(vec![0xFF, 0xD8]),
        })
    );
    assert_eq!(shared.live_session_count(), 0);
    Ok(())
}

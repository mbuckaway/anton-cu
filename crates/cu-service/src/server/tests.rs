// SPDX-License-Identifier: LicenseRef-Proprietary

//! Unit tests for the server lines, the token bootstrap and the error text.

use std::io;
use std::io::Write;
use std::net::Shutdown;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::sync::mpsc;

use cu_core::paths::{InstallPaths, PathsError};
use cu_core::platform::MockAppLister;
use cu_core::uds::conn::Connection;
use cu_core::uds::frame::FrameCodec;
use cu_core::uds::token::{Token, TokenError};
use serde_json::{Value, json};

use super::{
    SOCKET_MODE, START_LINE, ServerError, ServerInfo, bind, ensure_token, run, run_connections,
    serve,
};

/// Return the permission bits of `path`.
fn mode_of(path: &std::path::Path) -> Result<u32, Box<dyn std::error::Error>> {
    let metadata = std::fs::metadata(path)?;
    Ok(metadata.permissions().mode() & 0o777)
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
}

/// The runtime token that the test hello frame presents.
const TOKEN_TEXT: &str = "01234567-89ab-cdef-0123-456789abcdef";

/// Build a valid `hello` body for the test token.
fn hello_body() -> String {
    format!(
        r#"{{"type":"hello","id":1,"protocol":"{}","versions":[1],"token":"{}"}}"#,
        crate::dispatch::PROTOCOL,
        TOKEN_TEXT
    )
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
        &MockAppLister::new(),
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
        &MockAppLister::new(),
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
        &MockAppLister::new(),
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
        &MockAppLister::new(),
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
        &MockAppLister::new(),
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
        let handle = scope.spawn(|| {
            run_connections(
                &paths,
                &MockAppLister::new(),
                &ServerInfo::default(),
                &mut out,
                1,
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

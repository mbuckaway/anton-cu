// SPDX-License-Identifier: LicenseRef-Proprietary

//! The UDS listener and the per-connection loop.
//!
//! The server binds `runtime.sock`, sets its mode to 0600 and writes the start
//! line to the caller's stderr value. It accepts one connection per readiness
//! event and reads one 64 KiB chunk per event through
//! [`cu_core::uds::conn::Connection`] (`DESIGN.md` §6.1).

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};

use cu_core::paths::{InstallPaths, PathsError};
use cu_core::platform::AppLister;
use cu_core::uds::conn::{Connection, STALL_LINE, SendError};
use cu_core::uds::token::{Token, TokenError};

use crate::dispatch;

/// The start line that the server writes to stderr before it accepts.
pub const START_LINE: &str = "anton-cu runtime: listening on UDS\n";

/// The mode of the runtime socket: only the user may read or write it.
pub const SOCKET_MODE: u32 = 0o600;

/// The version that the runtime reports in the handshake.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerInfo {
    /// The runtime crate version.
    pub runtime_version: &'static str,
}

impl Default for ServerInfo {
    fn default() -> Self {
        Self {
            runtime_version: env!("CARGO_PKG_VERSION"),
        }
    }
}

/// Bind the runtime socket, write the start line and serve connections.
///
/// # Errors
///
/// Return [`ServerError`] when the state root, the token or the socket fails.
pub fn run(
    paths: &InstallPaths,
    apps: &impl AppLister,
    info: &ServerInfo,
    out: &mut impl Write,
) -> Result<(), ServerError> {
    run_connections(paths, apps, info, out, usize::MAX)
}

/// Bind, announce and serve at most `limit` connections.
///
/// # Errors
///
/// Return [`ServerError`] when the state root, the token or the socket fails.
fn run_connections(
    paths: &InstallPaths,
    apps: &impl AppLister,
    info: &ServerInfo,
    out: &mut impl Write,
    limit: usize,
) -> Result<(), ServerError> {
    let token = ensure_token(paths)?;
    let listener = bind(paths)?;
    out.write_all(START_LINE.as_bytes())
        .map_err(ServerError::from_io)?;
    out.flush().map_err(ServerError::from_io)?;
    for _ in 0..limit {
        let (stream, _address) = listener.accept().map_err(ServerError::from_io)?;
        serve(stream, &token, apps, info, out)?;
    }
    Ok(())
}

/// Bind and chmod the runtime socket.
///
/// # Errors
///
/// Return [`ServerError`] when the root or the socket cannot be prepared.
fn bind(paths: &InstallPaths) -> Result<UnixListener, ServerError> {
    paths.ensure_root()?;
    let path = paths.runtime_socket();
    match fs::remove_file(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(ServerError::from_io(error)),
    }
    let listener = UnixListener::bind(&path).map_err(ServerError::from_io)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(SOCKET_MODE))
        .map_err(ServerError::from_io)?;
    Ok(listener)
}

/// Read the runtime token or create it with mode 0600.
///
/// # Errors
///
/// Return [`ServerError`] when the token cannot be read, created or written.
pub(crate) fn ensure_token(paths: &InstallPaths) -> Result<Token, ServerError> {
    match paths.read_token() {
        Ok(token) => Ok(token),
        Err(PathsError::Io(io::ErrorKind::NotFound)) => {
            let token = Token::new();
            paths.write_token(&token)?;
            Ok(token)
        }
        Err(error) => Err(ServerError::Paths(error)),
    }
}

/// Serve one accepted connection until it closes or a send stalls.
///
/// # Errors
///
/// Return [`ServerError::Io`] when a socket mode cannot be changed.
fn serve(
    stream: UnixStream,
    token: &Token,
    apps: &impl AppLister,
    info: &ServerInfo,
    out: &mut impl Write,
) -> Result<(), ServerError> {
    let mut connection = Connection::new(stream);
    let mut session = dispatch::Session::new(token.as_bytes(), info);
    loop {
        let Ok(body) = connection.read_frame() else {
            return Ok(());
        };
        let outcome = dispatch::handle(&mut session, &body, apps);
        let Some(reply) = outcome.reply else {
            if outcome.close {
                return Ok(());
            }
            continue;
        };
        connection
            .io_mut()
            .set_nonblocking(true)
            .map_err(ServerError::from_io)?;
        let sent = connection.send(&reply);
        if let Err(SendError::Stalled) = sent {
            out.write_all(STALL_LINE.as_bytes())
                .map_err(ServerError::from_io)?;
            out.flush().map_err(ServerError::from_io)?;
            return Ok(());
        }
        connection
            .io_mut()
            .set_nonblocking(false)
            .map_err(ServerError::from_io)?;
        if sent.is_err() {
            return Ok(());
        }
        if outcome.close {
            return Ok(());
        }
    }
}

/// A typed server failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerError {
    /// The state path failed.
    Paths(PathsError),
    /// The runtime token failed.
    Token(TokenError),
    /// A socket operation failed.
    Io(io::ErrorKind),
}

impl ServerError {
    /// Map an I/O failure to its error kind.
    fn from_io(error: io::Error) -> Self {
        Self::Io(error.kind())
    }
}

impl From<PathsError> for ServerError {
    fn from(error: PathsError) -> Self {
        Self::Paths(error)
    }
}

impl From<TokenError> for ServerError {
    fn from(error: TokenError) -> Self {
        Self::Token(error)
    }
}

impl fmt::Display for ServerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Paths(error) => write!(formatter, "the service state failed: {error}"),
            Self::Token(error) => write!(formatter, "the runtime token is invalid: {error}"),
            Self::Io(kind) => write!(formatter, "a server socket operation failed: {kind:?}"),
        }
    }
}

impl std::error::Error for ServerError {}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: MIT

//! Parse and dispatch the `anton-cu` subcommands and tool client.

use std::fmt;
use std::io::{BufRead, ErrorKind, IsTerminal, Write};
use std::path::Path;

use clap::Parser;
use cu_core::paths::InstallPaths;
use cu_core::update::UpdateError;
use cu_service::mcp::client::{ClientError, UdsClient};
use cu_service::update::UpdateOutcome;

use crate::handlers::HandlerPlatform;
use crate::server::{self, ServerError};

pub mod command;
pub mod dispatch;

#[cfg(test)]
mod tests;

/// The flag that asks the binary to print its package version.
pub const VERSION_FLAG: &str = "--version";

/// The version banner printed by `--version`, ending with a newline.
pub const VERSION_BANNER: &str = concat!(env!("CARGO_PKG_VERSION"), "\n");

/// The process exit code for success, help and version.
pub const EXIT_OK: u8 = 0;

/// The process exit code for a runtime failure.
pub const EXIT_FAILURE: u8 = 1;

/// The process exit code for a command-line usage failure.
pub const EXIT_USAGE: u8 = 2;

/// Report whether the command line starts with the version flag.
#[must_use]
pub fn version_requested(args: &[String]) -> bool {
    args.first().is_some_and(|name| name == VERSION_FLAG)
}

/// Return the version banner, including its trailing newline.
#[must_use]
pub fn version_banner() -> &'static str {
    VERSION_BANNER
}

/// Parse the command line into the clap tree.
///
/// # Errors
///
/// Return the clap parse, help or version error.
pub fn parse_cli(args: &[String]) -> Result<command::Cli, clap::Error> {
    command::Cli::try_parse_from(std::iter::once("anton-cu".to_owned()).chain(args.iter().cloned()))
}

/// A typed command failure.
#[derive(Debug, PartialEq, Eq)]
pub enum RunError {
    /// The service failed.
    Server(ServerError),
    /// The UDS client could not connect, handshake or send a request.
    Client(ClientError),
    /// The MCP front-end exited with a non-zero status.
    McpExit(u8),
    /// The update helper failed with a typed update error.
    Update(UpdateError),
    /// A write to standard output failed.
    Output(ErrorKind),
    /// A read from standard input failed.
    Input(ErrorKind),
    /// Recording consent was not granted, so nothing was forwarded.
    ConsentDenied,
    /// A tool result reported `ok:false`.
    ToolFailed(String),
    /// An attachment could not be decoded or written.
    Attachment(String),
    /// A command line, including a session line, could not be parsed.
    Usage(String),
    /// A session line named a subcommand that session does not allow.
    SessionCommand(String),
    /// The tool arguments could not be encoded.
    ArgumentsEncode,
}

impl RunError {
    /// Return the process exit code for this failure.
    #[must_use]
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::Usage(_) => EXIT_USAGE,
            _ => EXIT_FAILURE,
        }
    }
}

impl fmt::Display for RunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Server(error) => write!(formatter, "{error}"),
            Self::Client(error) => write!(formatter, "client failed: {error}"),
            Self::McpExit(code) => write!(formatter, "mcp front-end exited with status {code}"),
            Self::Update(error) => write!(formatter, "update failed: {error}"),
            Self::Output(kind) => write!(formatter, "output failed: {kind:?}"),
            Self::Input(kind) => write!(formatter, "input failed: {kind:?}"),
            Self::ConsentDenied => {
                formatter.write_str(cu_service::mcp::recording::ERROR_CONSENT_DENIED)
            }
            Self::ToolFailed(message) => write!(formatter, "tool failed: {message}"),
            Self::Attachment(message) => write!(formatter, "attachment error: {message}"),
            Self::Usage(message) => formatter.write_str(message),
            Self::SessionCommand(message) => formatter.write_str(message),
            Self::ArgumentsEncode => formatter.write_str("could not encode the tool arguments"),
        }
    }
}

impl std::error::Error for RunError {}

/// Run the command line and return the process exit code.
pub fn entry<R: BufRead, W: Write, E: Write + Send>(
    args: Vec<String>,
    home: Option<String>,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> u8 {
    let is_tty = std::io::stdin().is_terminal();
    entry_with(
        args,
        home,
        is_tty,
        stdin,
        stdout,
        stderr,
        cu_core::config::env_value,
    )
}

/// Run the command line with an injected environment lookup and TTY flag.
pub fn entry_with<R: BufRead, W: Write, E: Write + Send>(
    args: Vec<String>,
    home: Option<String>,
    is_tty: bool,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
    lookup: impl FnOnce(&str) -> Option<String>,
) -> u8 {
    if version_requested(&args) {
        return write_version(stdout, stderr);
    }
    let cli = match parse_cli(&args) {
        Ok(cli) => cli,
        Err(error) => return write_clap_error(&error, stdout, stderr),
    };
    let home = match home {
        Some(home) if !home.is_empty() => home,
        _ => {
            let _ = writeln!(stderr, "the HOME environment variable is not set");
            return EXIT_FAILURE;
        }
    };
    match dispatch_cli(&cli, &home, is_tty, stdin, stdout, stderr, lookup) {
        Ok(()) => EXIT_OK,
        Err(error) => {
            let _ = writeln!(stderr, "{error}");
            error.exit_code()
        }
    }
}

/// Write the package version banner.
fn write_version<W: Write, E: Write>(stdout: &mut W, stderr: &mut E) -> u8 {
    match stdout.write_all(version_banner().as_bytes()) {
        Ok(()) => EXIT_OK,
        Err(error) => {
            let _ = writeln!(stderr, "failed to write the version: {:?}", error.kind());
            EXIT_FAILURE
        }
    }
}

/// Write one clap error or help text to its stream.
fn write_clap_error<W: Write, E: Write>(error: &clap::Error, stdout: &mut W, stderr: &mut E) -> u8 {
    let text = error.to_string();
    let written = if error.use_stderr() {
        stderr
            .write_all(text.as_bytes())
            .and_then(|()| stderr.flush())
    } else {
        stdout
            .write_all(text.as_bytes())
            .and_then(|()| stdout.flush())
    };
    if written.is_err() {
        return EXIT_FAILURE;
    }
    u8::try_from(error.exit_code()).unwrap_or(EXIT_FAILURE)
}

/// Dispatch one parsed command.
fn dispatch_cli<R: BufRead, W: Write, E: Write + Send>(
    cli: &command::Cli,
    home: &str,
    is_tty: bool,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
    lookup: impl FnOnce(&str) -> Option<String>,
) -> Result<(), RunError> {
    match &cli.command {
        command::Command::Service => serve(home, stderr).map_err(RunError::Server),
        command::Command::Mcp => run_mcp(home, lookup, stdin, stdout, stderr),
        command::Command::Update => run_update(home, stdout),
        command::Command::Session => {
            let mut client = connect_client(home, lookup)?;
            let mut io = dispatch::Io {
                stdin,
                stdout,
                stderr,
                is_tty,
            };
            dispatch::run_session(&cli.common(), &mut client, &mut io)
        }
        selected => {
            let mut client = connect_client(home, lookup)?;
            let mut io = dispatch::Io {
                stdin,
                stdout,
                stderr,
                is_tty,
            };
            let mut state = dispatch::SessionState::default();
            dispatch::execute_tool(selected, &cli.common(), &mut client, &mut state, &mut io)
        }
    }
}

/// Connect the one-session UDS client for `home`.
fn connect_client(
    home: &str,
    lookup: impl FnOnce(&str) -> Option<String>,
) -> Result<UdsClient, RunError> {
    let paths = InstallPaths::resolve(lookup, Path::new(home));
    UdsClient::connect(&paths).map_err(RunError::Client)
}

/// Serve one command verb from an explicit home directory.
fn serve<E: Write + Send>(home: &str, stderr: &mut E) -> Result<(), ServerError> {
    let paths = InstallPaths::resolve(cu_core::config::env_value, Path::new(home));
    let apps = cu_macos::apps::MacApps::new(home);
    let mut out = cu_service::bootstrap::SharedWriter::new(stderr);
    let executable = std::env::current_exe().unwrap_or_default();
    let bootstrap = cu_service::bootstrap::BootstrapHook::new(
        paths.clone(),
        cu_macos::launchd::LaunchAgent::system(),
        out.clone(),
    )
    .with_executable(executable);
    let recording =
        apps.recording_coordinator(paths.state_root().join(cu_core::record::RECORDINGS_DIR));
    let mut hooks = cu_service::lifecycle::LifecycleHooks::new()
        .with(Box::new(bootstrap))
        .with(Box::new(
            cu_service::lifecycle::ClipboardRestoreHook::system(),
        ));
    if let Some(coordinator) = recording {
        hooks = hooks.with(Box::new(cu_service::recording::RecordingHook::new(
            coordinator,
        )));
    }
    server::run_with_hook(
        &paths,
        &apps,
        &server::ServerInfo::default(),
        &mut out,
        &mut hooks,
    )
}

/// Run the MCP stdio front-end over the runtime UDS client.
fn run_mcp<R: BufRead, W: Write, E: Write + Send>(
    home: &str,
    lookup: impl FnOnce(&str) -> Option<String>,
    stdin: &mut R,
    stdout: &mut W,
    stderr: &mut E,
) -> Result<(), RunError> {
    let paths = InstallPaths::resolve(lookup, Path::new(home));
    let mut client = UdsClient::connect(&paths).map_err(RunError::Client)?;
    let code = cu_service::mcp::server::run(stdin, stdout, stderr, &mut client);
    if code == cu_service::mcp::server::EXIT_OK {
        Ok(())
    } else {
        Err(RunError::McpExit(code))
    }
}

/// Run the short-lived update helper for `home`.
fn run_update<W: Write>(home: &str, stdout: &mut W) -> Result<(), RunError> {
    finish_update(cu_service::update::run_update(home), stdout)
}

/// Write the helper result line and map a failure to the process error.
pub(crate) fn finish_update<W: Write>(
    result: Result<UpdateOutcome, UpdateError>,
    stdout: &mut W,
) -> Result<(), RunError> {
    cu_service::update::write_update_result(stdout, &result)
        .map_err(|error| RunError::Output(error.kind()))?;
    match result {
        Ok(_) => Ok(()),
        Err(error) => Err(RunError::Update(error)),
    }
}

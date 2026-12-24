// SPDX-License-Identifier: LicenseRef-Proprietary

//! Parse and dispatch the `anton-cu` command verbs.

use std::fmt;
use std::io::ErrorKind;

use cu_core::update::UpdateError;

use crate::server::ServerError;

/// The flag that asks the binary to print its package version.
const VERSION_FLAG: &str = "--version";

/// The version banner printed by `--version`, ending with a newline.
const VERSION_BANNER: &str = concat!(env!("CARGO_PKG_VERSION"), "\n");

/// Report whether the command line starts with the version flag.
pub fn version_requested(args: &[String]) -> bool {
    args.first().is_some_and(|name| name == VERSION_FLAG)
}

/// Return the version banner, including its trailing newline.
pub fn version_banner() -> &'static str {
    VERSION_BANNER
}

/// Name one command verb of the `anton-cu` binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    /// Run the per-user service.
    Service,
    /// Serve the MCP stdio front-end.
    Mcp,
    /// Run the prepared-update helper.
    Update,
}

impl fmt::Display for Verb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Service => f.write_str("service"),
            Self::Mcp => f.write_str("mcp"),
            Self::Update => f.write_str("update"),
        }
    }
}

/// Report why a command verb did not run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerbError {
    /// The command line held no verb.
    Missing,
    /// The command line held a verb that the binary does not know.
    Unknown(String),
}

impl fmt::Display for VerbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => f.write_str("missing command verb; use service, mcp or update"),
            Self::Unknown(name) => write!(f, "unknown command verb: {name}"),
        }
    }
}

impl std::error::Error for VerbError {}

/// Parse the first argument as a command verb.
///
/// # Errors
///
/// Return [`VerbError::Missing`] when no argument is given, and
/// [`VerbError::Unknown`] when the argument is not `service`, `mcp` or
/// `update`.
pub fn parse<I>(args: I) -> Result<Verb, VerbError>
where
    I: IntoIterator<Item = String>,
{
    let Some(name) = args.into_iter().next() else {
        return Err(VerbError::Missing);
    };
    match name.as_str() {
        "service" => Ok(Verb::Service),
        "mcp" => Ok(Verb::Mcp),
        "update" => Ok(Verb::Update),
        _ => Err(VerbError::Unknown(name)),
    }
}

/// Run one command verb.
///
/// The `serve` value starts the service, the `mcp` value runs the MCP stdio
/// front-end, and the `update` value runs the prepared-update helper.
///
/// # Errors
///
/// Return [`RunError::Verb`] for a missing or unknown verb,
/// [`RunError::Server`] when the service fails, and the handler error when a
/// front-end or the update helper fails.
pub fn run<I>(
    args: I,
    serve: impl FnOnce() -> Result<(), ServerError>,
    mcp: impl FnOnce() -> Result<(), RunError>,
    update: impl FnOnce() -> Result<(), RunError>,
) -> Result<(), RunError>
where
    I: IntoIterator<Item = String>,
{
    let verb = parse(args)?;
    match verb {
        Verb::Service => serve().map_err(RunError::Server),
        Verb::Mcp => mcp(),
        Verb::Update => update(),
    }
}

/// A typed command failure.
#[derive(Debug, PartialEq, Eq)]
pub enum RunError {
    /// The command line or the verb handler failed.
    Verb(VerbError),
    /// The service failed.
    Server(ServerError),
    /// The MCP client could not connect or handshake.
    McpClient(cu_service::mcp::client::ClientError),
    /// The MCP front-end exited with a non-zero status.
    McpExit(u8),
    /// The update helper failed with a typed update error.
    Update(UpdateError),
    /// The update helper could not write its result line.
    Output(ErrorKind),
}

impl From<VerbError> for RunError {
    fn from(error: VerbError) -> Self {
        Self::Verb(error)
    }
}

impl fmt::Display for RunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Verb(error) => write!(formatter, "{error}"),
            Self::Server(error) => write!(formatter, "{error}"),
            Self::McpClient(error) => write!(formatter, "mcp client failed: {error}"),
            Self::McpExit(code) => write!(formatter, "mcp front-end exited with status {code}"),
            Self::Update(error) => write!(formatter, "update failed: {error}"),
            Self::Output(kind) => {
                write!(formatter, "failed to write the update result: {kind:?}")
            }
        }
    }
}

impl std::error::Error for RunError {}

#[cfg(test)]
mod tests;

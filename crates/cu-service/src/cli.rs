// SPDX-License-Identifier: LicenseRef-Proprietary

//! Parse and dispatch the `anton-cu` command verbs.

use std::fmt;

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
    /// Check for and stage an update.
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
    /// The binary knows the verb but has no handler for it yet.
    Unimplemented(Verb),
}

impl fmt::Display for VerbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => f.write_str("missing command verb; use service, mcp or update"),
            Self::Unknown(name) => write!(f, "unknown command verb: {name}"),
            Self::Unimplemented(verb) => write!(f, "command verb not implemented: {verb}"),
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
/// The `serve` value starts the service. The `mcp` and `update` handlers land
/// in a later epic.
///
/// # Errors
///
/// Return [`RunError::Verb`] for a missing or unknown verb and for an
/// unimplemented one, and [`RunError::Server`] when the service fails.
pub fn run<I>(args: I, serve: impl FnOnce() -> Result<(), ServerError>) -> Result<(), RunError>
where
    I: IntoIterator<Item = String>,
{
    let verb = parse(args)?;
    match verb {
        Verb::Service => serve().map_err(RunError::Server),
        Verb::Mcp | Verb::Update => Err(RunError::Verb(VerbError::Unimplemented(verb))),
    }
}

/// A typed command failure.
#[derive(Debug, PartialEq, Eq)]
pub enum RunError {
    /// The command line or the verb handler failed.
    Verb(VerbError),
    /// The service failed.
    Server(ServerError),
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
        }
    }
}

impl std::error::Error for RunError {}

#[cfg(test)]
mod tests;

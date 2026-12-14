// SPDX-License-Identifier: LicenseRef-Proprietary

//! Parse and dispatch the `anton-cu` command verbs.

use std::fmt;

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
/// # Errors
///
/// Return [`VerbError::Unimplemented`] for every verb until its handler lands.
pub fn run(verb: Verb) -> Result<(), VerbError> {
    Err(VerbError::Unimplemented(verb))
}

#[cfg(test)]
mod tests;

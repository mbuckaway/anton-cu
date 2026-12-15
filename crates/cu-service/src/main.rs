// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `anton-cu` binary entry point.

#![forbid(unsafe_code)]
#![deny(clippy::disallowed_types)]

use std::fmt;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use cu_core::paths::InstallPaths;

mod cli;
mod dispatch;
mod handlers;
mod server;

#[cfg(test)]
mod tests;

fn main() -> ExitCode {
    let mut stderr = std::io::stderr();
    let result = home_from(std::env::var("HOME").ok()).and_then(|home| {
        cli::run(std::env::args().skip(1), || serve(&home, &mut stderr)).map_err(StartupError::Run)
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if writeln!(stderr, "{error}").is_err() {
                return ExitCode::FAILURE;
            }
            ExitCode::FAILURE
        }
    }
}

/// Serve one command verb from an explicit home directory.
fn serve(home: &str, stderr: &mut (impl Write + Send)) -> Result<(), server::ServerError> {
    let paths = InstallPaths::resolve(|name| std::env::var(name).ok(), Path::new(home));
    let apps = cu_macos::apps::MacApps::new(home);
    server::run(&paths, &apps, &server::ServerInfo::default(), stderr)
}

/// Select the home directory, or refuse when the environment has none.
fn home_from(value: Option<String>) -> Result<String, StartupError> {
    match value {
        Some(home) if !home.is_empty() => Ok(home),
        _ => Err(StartupError::HomeUnset),
    }
}

/// Report why the binary could not start or run a verb.
#[derive(Debug, PartialEq, Eq)]
enum StartupError {
    /// The process environment has no `HOME`, so no absolute state root exists.
    HomeUnset,
    /// The command verb failed.
    Run(cli::RunError),
}

impl fmt::Display for StartupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HomeUnset => formatter.write_str("the HOME environment variable is not set"),
            Self::Run(error) => write!(formatter, "{error}"),
        }
    }
}

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `anton-cu` binary entry point.

#![forbid(unsafe_code)]
#![deny(clippy::disallowed_types)]

use std::fmt;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use cu_core::paths::InstallPaths;
use cu_core::update::UpdateError;
use cu_service::update::UpdateOutcome;

use crate::handlers::HandlerPlatform;

mod cli;
mod dispatch;
mod handlers;
mod server;

#[cfg(test)]
mod tests;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut stderr = std::io::stderr();
    let result = start(
        args,
        cu_core::config::env_value("HOME"),
        &mut std::io::stdout(),
        |home, args| {
            let mut stdout = std::io::stdout();
            cli::run(
                args,
                || serve(&home, &mut stderr),
                || run_mcp(&home),
                || run_update(&home, &mut stdout),
            )
        },
    );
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

/// Run the command line against an explicit environment and output stream.
///
/// `--version` writes the package version to `stdout` and succeeds without a
/// home directory. Every other command line follows the normal start-up path.
fn start<W, S>(
    args: Vec<String>,
    home: Option<String>,
    stdout: &mut W,
    serve: S,
) -> Result<(), StartupError>
where
    W: Write,
    S: FnOnce(String, Vec<String>) -> Result<(), cli::RunError>,
{
    if cli::version_requested(&args) {
        return stdout
            .write_all(cli::version_banner().as_bytes())
            .map_err(|error| StartupError::Output(error.kind()));
    }
    let home = home_from(home)?;
    serve(home, args).map_err(StartupError::Run)
}

/// Serve one command verb from an explicit home directory.
fn serve(home: &str, stderr: &mut (impl Write + Send)) -> Result<(), server::ServerError> {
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
fn run_mcp(home: &str) -> Result<(), cli::RunError> {
    run_mcp_with_env(home, cu_core::config::env_value)
}

/// Run the short-lived update helper for `home`.
fn run_update(home: &str, stdout: &mut impl Write) -> Result<(), cli::RunError> {
    finish_update(cu_service::update::run_update(home), stdout)
}

/// Write the helper result line and map a failure to the process error.
fn finish_update(
    result: Result<UpdateOutcome, UpdateError>,
    stdout: &mut impl Write,
) -> Result<(), cli::RunError> {
    cu_service::update::write_update_result(stdout, &result)
        .map_err(|error| cli::RunError::Output(error.kind()))?;
    match result {
        Ok(_) => Ok(()),
        Err(error) => Err(cli::RunError::Update(error)),
    }
}

/// Run the MCP stdio front-end with an injected environment lookup.
fn run_mcp_with_env(
    home: &str,
    lookup: impl FnOnce(&str) -> Option<String>,
) -> Result<(), cli::RunError> {
    let paths = InstallPaths::resolve(lookup, Path::new(home));
    let mut client =
        cu_service::mcp::client::UdsClient::connect(&paths).map_err(cli::RunError::McpClient)?;
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut stderr = std::io::stderr();
    let code = cu_service::mcp::server::run(stdin.lock(), &mut stdout, &mut stderr, &mut client);
    if code == cu_service::mcp::server::EXIT_OK {
        Ok(())
    } else {
        Err(cli::RunError::McpExit(code))
    }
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
    /// The version banner could not be written to standard output.
    Output(std::io::ErrorKind),
    /// The command verb failed.
    Run(cli::RunError),
}

impl fmt::Display for StartupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HomeUnset => formatter.write_str("the HOME environment variable is not set"),
            Self::Output(kind) => write!(formatter, "failed to write the version: {kind:?}"),
            Self::Run(error) => write!(formatter, "{error}"),
        }
    }
}

// SPDX-License-Identifier: MIT

//! The `anton-cu` binary entry point.

#![forbid(unsafe_code)]
#![deny(clippy::disallowed_types)]

use std::process::ExitCode;

mod cli;
mod dispatch;
mod handlers;
mod server;

#[cfg(test)]
mod tests;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(cli::entry(
        args,
        cu_core::config::env_value("HOME"),
        &mut std::io::stdin().lock(),
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    ))
}

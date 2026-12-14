// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `anton-cu` binary entry point.

#![forbid(unsafe_code)]

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use cu_core::paths::InstallPaths;

mod cli;
mod dispatch;
mod server;

fn main() -> ExitCode {
    let mut stderr = std::io::stderr();
    let result = cli::run(std::env::args().skip(1), || {
        let home = std::env::var("HOME").unwrap_or_default();
        let paths = InstallPaths::resolve(|name| std::env::var(name).ok(), Path::new(&home));
        let apps = cu_macos::apps::MacApps::new(&home);
        server::run(&paths, &apps, &server::ServerInfo::default(), &mut stderr)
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

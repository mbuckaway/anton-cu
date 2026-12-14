// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `anton-cu` binary entry point.

mod cli;

fn main() -> Result<(), cli::VerbError> {
    let verb = cli::parse(std::env::args().skip(1))?;
    cli::run(verb)
}

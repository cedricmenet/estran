//! The `cargo estran` subcommand.
//!
//! Version 0.0.0 reserves the name on crates.io. The command analyses
//! nothing yet: it says so and exits with a failure status, so that nobody
//! mistakes it for a successful check.

use std::process::ExitCode;

fn main() -> ExitCode {
    eprintln!(
        "cargo-estran {}: nothing is implemented yet. This release only reserves the name, \
         and no code was analysed.\nFollow the development at {}",
        env!("CARGO_PKG_VERSION"),
        env!("CARGO_PKG_REPOSITORY")
    );
    ExitCode::from(2)
}

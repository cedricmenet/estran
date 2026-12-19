//! The `cargo estran` subcommand.

use std::process::ExitCode;

fn main() -> ExitCode {
    eprintln!(
        "estran {}: the analysis is not implemented yet (step 0).",
        env!("CARGO_PKG_VERSION")
    );
    ExitCode::from(2)
}

//! `ignibyte`, the command an agent builds a Laravel Rust app through.
//!
//! Each capability an app has is made by a recipe, `ignibyte make:<id>`, and
//! regenerated from its spec; the agent edits only the seams a recipe leaves
//! (CONSTITUTION §20). The command has no recipe yet: it prints its name and
//! version.

use std::process::ExitCode;

// TICKET-003 brings the engine and the first recipes.
fn main() -> ExitCode {
    println!("ignibyte {}", env!("CARGO_PKG_VERSION"));
    ExitCode::SUCCESS
}

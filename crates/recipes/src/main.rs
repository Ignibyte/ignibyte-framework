//! `ignibyte`, the command an agent builds a Laravel Rust app through.

use std::process::ExitCode;

fn main() -> ExitCode {
    ignibyte_recipes::run(std::env::args_os())
}

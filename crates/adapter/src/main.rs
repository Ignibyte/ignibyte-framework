//! `ignibyte-adapter` reads one `ignibyte.request/1` from its standard input and prints one
//! `ignibyte.response/1`. What the programs it starts say goes to the error stream.

use std::io;
use std::io::Read;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Arg;
use clap::Command;
use clap::value_parser;
use ignibyte_adapter::MOST;
use ignibyte_adapter::answer;

/// The exit code of a call with no answer to give.
const REFUSED: u8 = 2;

fn main() -> ExitCode {
    let matches = match command().try_get_matches() {
        Ok(matches) => matches,
        Err(error) => {
            // Nothing is left to say it with, when the terminal is gone.
            let _ = error.print();
            return ExitCode::from(if error.use_stderr() { REFUSED } else { 0 });
        }
    };
    let prefix = matches
        .get_one::<PathBuf>("prefix")
        .cloned()
        .unwrap_or_default();
    let mut request = Vec::new();
    // One byte more than a request has, so that a longer one is told from a whole one.
    if let Err(error) = io::stdin().take(MOST + 1).read_to_end(&mut request) {
        eprintln!("ignibyte-adapter: cannot read the request: {error}");
        return ExitCode::from(REFUSED);
    }
    let response = answer(&prefix, &request);
    let told = serde_json::to_string_pretty(&response)
        .map_err(io::Error::from)
        .and_then(|text| writeln!(io::stdout(), "{text}"));
    match told {
        Ok(()) => ExitCode::from(response.exit()),
        Err(error) => {
            eprintln!("ignibyte-adapter: cannot give the answer: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The command line.
fn command() -> Command {
    Command::new("ignibyte-adapter")
        .about(
            "Answers one JSON request about a project of the Rust engine, with the programs of \
             the release it is recorded with.",
        )
        .version(env!("CARGO_PKG_VERSION"))
        .arg(
            Arg::new("prefix")
                .long("prefix")
                .required(true)
                .value_parser(value_parser!(PathBuf))
                .help("The folder of the releases. There is no other, and no default"),
        )
}

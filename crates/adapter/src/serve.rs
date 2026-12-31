//! One request read from the standard input, and its answer printed.

use std::io;
use std::io::Read;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use crate::operation::answer;
use crate::request::MOST;

/// The exit code of a call with no answer to give.
const REFUSED: u8 = 2;

/// Answers the one request on the standard input by the releases in the folder `prefix`, and
/// gives the code to end with. What the programs it starts say goes to the error stream.
#[must_use]
pub fn serve(prefix: &Path) -> ExitCode {
    let mut request = Vec::new();
    // One byte more than a request has, so that a longer one is told from a whole one.
    if let Err(error) = io::stdin().take(MOST + 1).read_to_end(&mut request) {
        eprintln!("ignibyte-adapter: cannot read the request: {error}");
        return ExitCode::from(REFUSED);
    }
    let response = answer(prefix, &request);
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

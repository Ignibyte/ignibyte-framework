//! One request read from the standard input, and its answer printed.

use std::io;
use std::io::Read;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use crate::operation::answer;
use crate::report::Response;
use crate::request::MOST;

/// The exit code of a call with no answer to give.
const REFUSED: u8 = 2;

/// Answers the one request on the standard input by the releases in the folder `prefix`, and
/// gives the code to end with. What the programs it starts say goes to the error stream.
#[must_use]
pub fn serve(prefix: &Path) -> ExitCode {
    match given() {
        Ok(request) => tell(&answer(prefix, &request)),
        Err(error) => {
            eprintln!("ignibyte-adapter: cannot read the request: {error}");
            ExitCode::from(REFUSED)
        }
    }
}

/// The request on the standard input, as it came. One that is longer than any is has one byte
/// more than the longest, so that it is told from a whole one.
///
/// # Errors
///
/// What reading it fails with.
pub fn given() -> io::Result<Vec<u8>> {
    let mut request = Vec::new();
    io::stdin().take(MOST + 1).read_to_end(&mut request)?;
    Ok(request)
}

/// Prints `response`, and gives the code to end with.
#[must_use]
pub fn tell(response: &Response) -> ExitCode {
    let told = serde_json::to_string_pretty(response)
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

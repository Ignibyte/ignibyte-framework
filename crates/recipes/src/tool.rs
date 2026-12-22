//! The programs a command runs in the app: cargo, npm, and the app's own
//! binary.

use std::path::Path;
use std::process::Command;

use crate::error::Error;
use crate::scenarios::clock;

/// Runs `program` in the app at `root`, with `environment` beside this
/// process's own and its output to this process's.
///
/// # Errors
///
/// [`Error::Refused`] naming the command, and never `environment`, when it
/// cannot be run or fails.
pub(crate) fn run(
    root: &Path,
    program: &str,
    arguments: &[&str],
    environment: &[(&str, &str)],
) -> Result<(), Error> {
    let command = format!("{program} {}", arguments.join(" "));
    let status = Command::new(program)
        .args(arguments)
        // A clock is one round's, which names it: none is taken from whoever runs this.
        .env_remove(clock::SOCKET)
        .envs(environment.iter().copied())
        .current_dir(root)
        .status()
        .map_err(|error| Error::Refused(format!("`{command}` cannot be run: {error}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Refused(format!("`{command}` failed ({status})")))
    }
}

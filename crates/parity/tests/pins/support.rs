//! What the pins share.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

/// The crate's own folder.
pub(crate) const CRATE: &str = env!("CARGO_MANIFEST_DIR");

/// The exit code of a refusal.
const REFUSED: i32 = 2;

/// The mode of a folder that is its owner's alone.
const OWNER: u32 = 0o700;

/// What a program answered.
#[derive(Debug)]
pub(crate) struct Answer {
    /// Its exit code, or none when a signal ended it.
    pub(crate) code: Option<i32>,
    /// What it printed.
    pub(crate) said: String,
    /// What it printed as a fault.
    pub(crate) fault: String,
}

impl Answer {
    /// The answer, when it is exit 0, and else its fault.
    pub(crate) fn done(self) -> Result<Self, String> {
        if self.code == Some(0) {
            Ok(self)
        } else {
            Err(format!("it must answer 0, and was {self:?}"))
        }
    }
}

/// Runs the built `ignibyte-parity` in `folder`.
pub(crate) fn parity(folder: &Path, arguments: &[&OsStr]) -> Result<Answer, String> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ignibyte-parity"));
    command.args(arguments).current_dir(folder);
    answer(command)
}

/// Runs git in `folder`, which must answer 0.
pub(crate) fn git(folder: &Path, arguments: &[&str]) -> Result<Answer, String> {
    let mut command = Command::new("git");
    command.args(arguments).current_dir(folder);
    answer(command)?.done()
}

/// What `command` answers.
pub(crate) fn answer(mut command: Command) -> Result<Answer, String> {
    let output = command
        .output()
        .map_err(|error| format!("cannot run {command:?}: {error}"))?;
    Ok(Answer {
        code: output.status.code(),
        said: String::from_utf8_lossy(&output.stdout).into_owned(),
        fault: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// A new empty folder `name` in cargo's scratch folder, its owner's alone.
pub(crate) fn scratch(name: &str) -> Result<PathBuf, String> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if folder.exists() {
        fs::remove_dir_all(&folder).map_err(|error| fault(&folder, &error))?;
    }
    made(&folder)?;
    Ok(folder)
}

/// Makes `folder`, its owner's alone.
pub(crate) fn made(folder: &Path) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|error| fault(folder, &error))?;
    allowed(folder, OWNER)
}

/// Gives `path` the mode `mode`.
pub(crate) fn allowed(path: &Path, mode: u32) -> Result<(), String> {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(|error| fault(path, &error))
}

/// The text of `path`.
pub(crate) fn text(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| fault(path, &error))
}

/// Writes `text` to `path`, and makes its folders.
pub(crate) fn put(path: &Path, text: &str) -> Result<(), String> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|error| fault(folder, &error))?;
    }
    fs::write(path, text).map_err(|error| fault(path, &error))
}

/// Holds the committed file at `path` to `found`, or writes it when `IGNIBYTE_GOLDEN` is
/// `write`.
pub(crate) fn held(path: &Path, found: &str) -> Result<(), String> {
    if env::var("IGNIBYTE_GOLDEN").is_ok_and(|mode| mode == "write") {
        return put(path, found);
    }
    let expected = text(path)?;
    if expected == found {
        return Ok(());
    }
    let mut lines = expected.lines().zip(found.lines()).enumerate();
    let place = match lines.find(|(_, (expected, found))| expected != found) {
        Some((line, (expected, found))) => {
            format!("line {}: expected `{expected}`, found `{found}`", line + 1)
        }
        None => "one is longer than the other".to_owned(),
    };
    Err(format!(
        "{} is not what `ignibyte-parity` gives now. {place}. If the change is meant, write it \
         with IGNIBYTE_GOLDEN=write cargo test -p ignibyte-parity, and review the diff",
        path.display()
    ))
}

/// Holds a refusal to its words: exit 2, no word of any case, and `says` in the fault.
pub(crate) fn refused(name: &str, answer: &Answer, says: &str) -> Result<(), String> {
    let is_refused = answer.code == Some(REFUSED) && answer.said.is_empty();
    if is_refused && answer.fault.contains(says) {
        return Ok(());
    }
    Err(format!(
        "`{name}` must be refused with exit {REFUSED}, no word of any case, and `{says}`; it \
         was {answer:?}"
    ))
}

/// The fault of the file `path`.
pub(crate) fn fault(path: &Path, error: &io::Error) -> String {
    format!("{}: {error}", path.display())
}

//! What the pins share: the committed files, and how one is held.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

/// The file `path` of this crate.
pub(crate) fn file(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

/// The text of the file `path` of this crate.
pub(crate) fn read(path: &str) -> Result<String, String> {
    fs::read_to_string(file(path)).map_err(|error| format!("cannot read {path}: {error}"))
}

/// Holds `found` to the committed file `path`, or writes it there when
/// `IGNIBYTE_GOLDEN` is `write`.
pub(crate) fn hold(path: &str, found: &str) -> Result<(), String> {
    if std::env::var("IGNIBYTE_GOLDEN").as_deref() == Ok("write") {
        return fs::write(file(path), found)
            .map_err(|error| format!("cannot write {path}: {error}"));
    }
    let wanted = read(path)?;
    if wanted == found {
        return Ok(());
    }
    let at = wanted
        .lines()
        .zip(found.lines())
        .position(|(left, right)| left != right)
        .unwrap_or_else(|| wanted.lines().count().min(found.lines().count()));
    Err(format!(
        "{path} is not what the rebuild gives: line {} is `{}`, and the rebuild's `{}`; `just \
         goldens` rewrites it, for review",
        at + 1,
        wanted.lines().nth(at).unwrap_or_default(),
        found.lines().nth(at).unwrap_or_default()
    ))
}

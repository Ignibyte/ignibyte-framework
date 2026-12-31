//! A starter that the caller gives, held to its own folder: the release copies it, and copies
//! what is behind a link as if it were there.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use ignibyte_project::Refusal;
use ignibyte_project::Word;

/// What the release leaves out of its copy, by its name at any depth.
const LEFT: [&str; 4] = [".git", "target", "node_modules", ".env"];

/// Refuses the starter `folder` when the copy of it would take in what is not of it, or not end.
///
/// # Errors
///
/// `unsafe-path` for a link that leads out of it or nowhere, for a folder that holds itself by
/// one and for what is neither a file nor a folder, and `unreadable`.
pub(super) fn held(folder: &Path) -> Result<(), Refusal> {
    let top = folder.canonicalize().map_err(Refusal::io("find", folder))?;
    walk(&top, &top, &mut Vec::new())
}

/// Holds what is in `folder` to `top`, through each link as the copy goes. `above` are the
/// folders it was reached by. Both are without links.
fn walk(top: &Path, folder: &Path, above: &mut Vec<PathBuf>) -> Result<(), Refusal> {
    above.push(folder.to_owned());
    for entry in fs::read_dir(folder).map_err(Refusal::io("read", folder))? {
        let entry = entry.map_err(Refusal::io("read", folder))?;
        if LEFT.iter().any(|left| entry.file_name() == *left) {
            continue;
        }
        let path = entry.path();
        let to = path.canonicalize().ok().filter(|to| to.starts_with(top));
        let Some(to) = to else {
            return Err(unsafe_path(&path, "leads out of the starter, or nowhere"));
        };
        if above.contains(&to) {
            return Err(unsafe_path(&path, "is a folder that holds itself"));
        }
        let its = fs::symlink_metadata(&to).map_err(Refusal::io("look at", &to))?;
        if its.is_dir() {
            walk(top, &to, above)?;
        } else if !its.is_file() {
            return Err(unsafe_path(&path, "is neither a file nor a folder"));
        }
    }
    above.pop();
    Ok(())
}

/// The refusal of `path`, which `is` what cannot be copied.
fn unsafe_path(path: &Path, is: &str) -> Refusal {
    Refusal::new(
        Word::UnsafePath,
        format!(
            "{} {is}, and the release copies the whole starter; give a checkout without it",
            path.display()
        ),
    )
}

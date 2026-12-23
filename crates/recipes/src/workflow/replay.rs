//! What `ignibyte regenerate` writes on the commit a run begins from. An app an
//! older `ignibyte` made is brought up to date so, and nothing of the change is
//! in it, since the commit holds none of it. A file is held to it by its path
//! and its text. A migration is named by the second it was written in, which
//! no replay can write again: it is held by its folder, its name, its text and
//! its place in the order.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::engine;
use crate::engine::Mode;
use crate::entity;
use crate::entity::Drops;
use crate::error::Error;
use crate::rules;
use crate::workflow::git;

/// The app's changed files, held to a replay of `ignibyte regenerate`.
#[derive(Debug, Default)]
pub(crate) struct Replay {
    /// Those that are what the replay writes.
    pub(crate) taken: BTreeSet<String>,
    /// The migrations the replay writes and the app has not, each by its
    /// folder and its name, with `…` for its version.
    pub(crate) missing: Vec<String>,
}

/// Holds `paths`, the files of the app at `root` that differ from the commit
/// `base`, to what this `ignibyte` writes in the app as `base` has it.
///
/// # Errors
///
/// What git and the files return. An app that cannot be regenerated at `base`
/// has nothing taken and nothing missing.
pub(crate) fn replay(root: &Path, base: &str, paths: &[String]) -> Result<Replay, Error> {
    if paths.is_empty() {
        return Ok(Replay::default());
    }
    let folder = git::folder(root)?.join(format!("ignibyte-base-{}", std::process::id()));
    let outcome =
        git::copy(root, base, &["."], &folder).and_then(|()| compared(root, &folder, paths));
    let _ = fs::remove_dir_all(&folder);
    outcome
}

/// [`replay`], in `folder`, a copy of the app as the commit has it.
fn compared(root: &Path, folder: &Path, paths: &[String]) -> Result<Replay, Error> {
    let before: BTreeSet<String> = entity::migrations(folder)?.into_iter().collect();
    let newest = entity::newest(folder)?;
    if entity::regenerate(folder, Drops::Refused, None, Mode::Write).is_err() {
        return Ok(Replay::default());
    }
    let after = entity::migrations(folder)?;
    let mut wanted: Vec<Migration<'_>> = after
        .iter()
        .filter(|path| !before.contains(*path))
        .filter_map(|path| Migration::of(path))
        .collect();
    wanted.sort_by_key(|one| one.version);
    let (new, others): (Vec<&String>, Vec<&String>) = paths.iter().partition(|path| {
        !before.contains(*path)
            && Migration::of(path).is_some_and(|new| wanted.iter().any(|one| one.is_as(&new)))
    });
    let new: Vec<Migration<'_>> = new
        .into_iter()
        .filter_map(|path| Migration::of(path))
        .collect();

    let mut out = migrated(root, folder, newest.as_deref(), &wanted, &new)?;
    for path in others {
        if is_same(root, path, folder, path)? {
            out.taken.insert(path.clone());
        }
    }
    Ok(out)
}

/// Holds `new`, the app's new migrations of the names the replay wrote, to
/// `wanted`, the replay's in their order. `newest` is the stem of the newest
/// migration there was before.
fn migrated(
    root: &Path,
    folder: &Path,
    newest: Option<&str>,
    wanted: &[Migration<'_>],
    new: &[Migration<'_>],
) -> Result<Replay, Error> {
    let mut out = Replay::default();
    let mut order = Vec::new();
    for one in wanted {
        let found: Vec<&Migration<'_>> = new.iter().filter(|new| one.is_as(new)).collect();
        match found.as_slice() {
            [] => out.missing.push(format!("{}/…{}", one.folder, one.name)),
            [found] => {
                order.push(found.version);
                if rules::version(Some(found.version), newest).is_ok()
                    && is_same(root, found.path, folder, one.path)?
                {
                    out.taken.insert(found.path.to_owned());
                }
            }
            // Which of them is the recipe's cannot be told.
            [_, _, ..] => {}
        }
    }
    // One may need what the one before it made, and no single one is misplaced.
    if !order.is_sorted_by(|earlier, later| earlier < later) {
        out.taken.clear();
    }
    Ok(out)
}

/// Whether the file `path` under `root` is there and holds what `other` under
/// `folder` does.
fn is_same(root: &Path, path: &str, folder: &Path, other: &str) -> Result<bool, Error> {
    let wanted = engine::read(&folder.join(other))?;
    Ok(wanted.is_some() && engine::read(&root.join(path))? == wanted)
}

/// A migration's path, in its parts.
#[derive(Debug)]
struct Migration<'path> {
    /// The path in the app.
    path: &'path str,
    /// The folder it is in, the app's or a module's.
    folder: &'path str,
    /// Its version, as it is written.
    version: &'path str,
    /// What follows the version, `_create_tasks_table.rs`.
    name: &'path str,
}

impl<'path> Migration<'path> {
    /// The parts of `path`; none when its file's name is no longer than a
    /// version.
    fn of(path: &'path str) -> Option<Self> {
        let (folder, file) = path.rsplit_once('/')?;
        let (version, name) = rules::versioned(file)?;
        Some(Self {
            path,
            folder,
            version,
            name,
        })
    }

    /// Whether `other` is this migration, at whatever version.
    fn is_as(&self, other: &Self) -> bool {
        self.folder == other.folder && self.name == other.name
    }
}

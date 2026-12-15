//! The written set: every file the recipes write into an app, each with
//! its recipe and who owns it. The scaffold detector holds an app's folders
//! to it.
//!
//! Nothing records what was run, so the set is found the way `ignibyte
//! regenerate --check` finds its plan: from the specs in `entities/`, the
//! shell's layout and each crud's generated file. A migration is not in
//! it, since its path holds the time it was made.

use std::collections::BTreeMap;
use std::path::Path;
use std::path::PathBuf;

use crate::catalog::Kind;
use crate::entity;
use crate::error::Error;

/// A file the recipes write into an app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    /// The path in the app.
    pub path: PathBuf,
    /// Who owns the file once it is written.
    pub kind: Kind,
    /// The recipe that writes it.
    pub recipe: String,
}

/// Every file the recipes write into the app at `root`, in path order. A
/// file with several parts, a region and a wire say, is listed once, as
/// its first.
///
/// # Errors
///
/// What `ignibyte regenerate --check` returns before it compares:
/// [`Error::Specs`] for a spec that is refused, [`Error::Io`] for a file
/// that cannot be read, and [`Error::Recipe`] for a broken recipe.
pub fn written(root: &Path) -> Result<Vec<Written>, Error> {
    let mut by_path: BTreeMap<PathBuf, Written> = BTreeMap::new();
    for planned in entity::planned(root)? {
        let path = PathBuf::from(&planned.path);
        by_path.entry(path.clone()).or_insert(Written {
            path,
            kind: planned.kind,
            recipe: planned.recipe,
        });
    }
    Ok(by_path.into_values().collect())
}

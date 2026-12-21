//! The written set: every file the recipes write into an app, each with
//! its recipe and who owns it. The scaffold detector holds an app's folders
//! to it.
//!
//! Nothing records what was run, so the set is found the way `ignibyte
//! regenerate --check` finds its plan: from the specs in `entities/`, the
//! shell's layout and each crud's generated file. A migration is not in
//! it, since its path holds the time it was made.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::Path;
use std::path::PathBuf;

use crate::catalog::Kind;
use crate::engine;
use crate::entity;
use crate::error::Error;
use crate::module;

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

/// The folders, from an app's root, in which every file is a recipe's
/// output. The scaffold detector judges each file in them, and `regenerate`
/// deletes a generated one that no recipe plans any more.
pub const FOLDERS: [&str; 40] = [
    "actions",
    "blocks",
    "calculators",
    "components",
    "entities",
    "exports",
    "feeds",
    "layouts",
    "pages",
    "parts",
    "product",
    "resources/views/components",
    "resources/views/errors",
    "resources/views/layouts",
    "resources/views/mail",
    "resources/views/page",
    "resources/views/pages",
    "roles",
    "seeds",
    "specs",
    "src/actions",
    "src/blocks",
    "src/calculators",
    "src/checks",
    "src/crud",
    "src/exports",
    "src/feeds",
    "src/forms",
    "src/inbox",
    "src/live",
    "src/jobs",
    "src/lists",
    "src/members",
    "src/dashboards",
    "src/rows",
    "src/notifications",
    "src/roles",
    "src/seeds",
    "src/services",
    "tests/product",
];

/// The parts of a module's folder, from it, that are the recipes' alone.
pub const MODULE: [&str; 6] = [
    "Cargo.toml",
    "build.rs",
    "entities",
    "pages",
    "src/crud",
    "src/provider.rs",
];

/// What a generated file's first line starts with, after its comment marker:
/// `//`, `#`, `/*` or `{#`, one for each format the recipes write.
const HEADER: &str = " @generated";

/// The comment markers a header begins with.
const MARKERS: [&str; 4] = ["//", "#", "/*", "{#"];

/// Whether `text`, a file's, begins with an `@generated` header: a recipe
/// wrote it, and rewrites it.
pub(crate) fn is_generated(text: &str) -> bool {
    let first = text.lines().next().unwrap_or_default().trim_start();
    MARKERS.iter().any(|marker| {
        first
            .strip_prefix(marker)
            .is_some_and(|rest| rest.starts_with(HEADER))
    })
}

/// Each file of [`FOLDERS`] in the app at `root`, and of [`MODULE`] in each of
/// its modules, whose first line is an `@generated` header and that is none of
/// `planned`: a recipe wrote it, and no recipe writes it now, as when its spec
/// was deleted. A file whose name starts with `.` is not one; a seam never is.
///
/// # Errors
///
/// [`Error::Io`] when a folder or a file cannot be read.
pub(crate) fn orphans(root: &Path, planned: &BTreeSet<String>) -> Result<Vec<String>, Error> {
    let mut folders: Vec<String> = FOLDERS.iter().map(ToString::to_string).collect();
    for name in module::names(root)? {
        folders.extend(MODULE.iter().map(|part| format!("modules/{name}/{part}")));
    }
    let mut out = Vec::new();
    for folder in folders {
        let at = root.join(&folder);
        let paths = if at.is_file() {
            vec![folder]
        } else {
            engine::within(&at)?
                .into_iter()
                .map(|inside| format!("{folder}/{inside}"))
                .collect()
        };
        for path in paths {
            let hidden = path
                .rsplit('/')
                .next()
                .is_some_and(|name| name.starts_with('.'));
            if hidden || planned.contains(&path) {
                continue;
            }
            let text = engine::read(&root.join(&path))?.unwrap_or_default();
            if is_generated(&text) {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

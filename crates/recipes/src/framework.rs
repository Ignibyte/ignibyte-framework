//! The version of Laravel Rust an app stands on. The recipes write for one
//! version, so an app and its modules ask for exactly that: `ignibyte
//! regenerate` moves the line of each manifest that names an older one.

use std::path::Path;

use crate::app;
use crate::catalog;
use crate::catalog::Kind;
use crate::engine::{self, Planned};
use crate::error::Error;
use crate::module::{self, MANIFEST};

/// The framework's package.
const PACKAGE: &str = "laravel-rust";

/// The recipe that makes an app's manifest.
const RECIPE: &str = "app";

/// The version the recipes write for.
fn wanted() -> Result<String, Error> {
    Ok(app::starter(&catalog::recipe(RECIPE)?)?.framework.clone())
}

/// Each manifest of the app at `root` that names an older framework, with
/// the version the recipes write for in its place.
///
/// # Errors
///
/// [`Error::Refused`] when a manifest names a newer framework, or names one
/// otherwise than exactly; and what the files return.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    let wanted = wanted()?;
    let mut out = Vec::new();
    for path in manifests(root)? {
        let Some(text) = engine::read(&root.join(&path))? else {
            continue;
        };
        let Some(line) = text.lines().find(|line| names(line)) else {
            continue;
        };
        let Some(asked) = exact(line) else {
            return Err(Error::Refused(format!(
                "`{path}` asks for `{PACKAGE}` with `{}`; the recipes write for one version, so \
                 ask for it exactly: `version = \"={wanted}\"`",
                line.trim()
            )));
        };
        if asked == wanted {
            continue;
        }
        if parts(asked) > parts(&wanted) {
            return Err(Error::Refused(format!(
                "`{path}` asks for `{PACKAGE}` {asked}, and this `ignibyte` writes for {wanted}; \
                 use the newer `ignibyte` that wrote it"
            )));
        }
        let moved = line.replacen(&format!("\"={asked}\""), &format!("\"={wanted}\""), 1);
        out.push(Planned {
            path,
            kind: Kind::Generated,
            recipe: RECIPE.to_owned(),
            text: text.replacen(line, &moved, 1),
            region: None,
            anchor: None,
        });
    }
    Ok(out)
}

/// What is left to do once [`current`] is written; nothing when no manifest
/// is behind.
///
/// # Errors
///
/// What [`current`] returns.
pub(crate) fn moved(root: &Path) -> Result<Option<String>, Error> {
    if current(root)?.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!(
        "the app moves to `{PACKAGE}` {}: at `code`, run `cargo build`, which brings `Cargo.lock` \
         along, and mend in the app's own files what its `docs/upgrade.md` says has changed",
        wanted()?
    )))
}

/// The app's manifest, then each module's.
fn manifests(root: &Path) -> Result<Vec<String>, Error> {
    let mut out = vec![MANIFEST.to_owned()];
    for module in module::names(root)? {
        out.push(module::place(Some(&module), MANIFEST));
    }
    Ok(out)
}

/// Whether `line` of a manifest is the framework's.
fn names(line: &str) -> bool {
    line.split_once('=')
        .is_some_and(|(name, _)| name.trim() == PACKAGE)
}

/// The version `line` asks for exactly, as `0.4.0` of `"=0.4.0"`.
fn exact(line: &str) -> Option<&str> {
    let (_, after) = line.split_once("\"=")?;
    let (version, _) = after.split_once('"')?;
    parts(version).map(|_| version)
}

/// The numbers of `version`, which order as versions do.
fn parts(version: &str) -> Option<Vec<u64>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

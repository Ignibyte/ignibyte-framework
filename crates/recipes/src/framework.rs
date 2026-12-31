//! The version of Laravel Rust an app stands on. The recipes write for one
//! version, so an app and its modules ask for exactly that: `ignibyte
//! regenerate` moves each manifest that names an older one.

use std::cmp::Reverse;
use std::ops::Range;
use std::path::Path;

use toml::de::DeTable;
use toml::de::DeValue;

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

/// The package of the framework's that it asks for loosely, which an app names itself.
const VITE: &str = "laravel-vite-rust";

/// Why it does, as `ignibyte new` writes it.
const WHY: &str = "\
# The one package of the framework's that it asks for loosely. A project is recorded with the
# engine's packages of its release, so each is named exactly, and no line of ours uses this one.";

/// The keys of a dependency that take it from another place than the registry's release.
const ELSEWHERE: [&str; 6] = [
    "path",
    "git",
    "registry",
    "registry-index",
    "base",
    "workspace",
];

/// The version the recipes write for.
fn wanted() -> Result<String, Error> {
    Ok(app::starter(&catalog::recipe(RECIPE)?)?.framework.clone())
}

/// Each manifest of the app at `root` that names an older framework, with
/// the version the recipes write for in its place, and in the app's own the
/// version of the package that goes with it, which an older app may not name.
///
/// Only the entries of `[dependencies]` are read, as TOML reads them, and only
/// their versions change: a comment, another section, a line's end and what
/// the app wrote there itself stay as they are.
///
/// # Errors
///
/// [`Error::Refused`] when a manifest names a newer version of either, names
/// one otherwise than exactly, takes one from elsewhere or by another name;
/// and what the files return.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe(RECIPE)?;
    let starter = app::starter(&recipe)?;
    let mut out = Vec::new();
    for path in manifests(root)? {
        let Some(old) = engine::read(&root.join(&path))? else {
            continue;
        };
        let manifest = Manifest {
            path: &path,
            text: &old,
        };
        let Some(text) = manifest.moved(&starter.framework, &starter.vite)? else {
            continue;
        };
        if text == old {
            continue;
        }
        out.push(Planned {
            path,
            kind: Kind::Generated,
            recipe: RECIPE.to_owned(),
            text,
            region: None,
            anchor: None,
        });
    }
    Ok(out)
}

/// A manifest of the app.
#[derive(Clone, Copy)]
struct Manifest<'text> {
    /// Its path in the app.
    path: &'text str,
    /// What it says.
    text: &'text str,
}

/// Where a manifest asks for a package.
struct Asked {
    /// The version it asks for exactly.
    version: String,
    /// Where that stands in the text, its quotes included.
    at: Range<usize>,
    /// Where the whole of what is asked for ends.
    end: usize,
}

impl Manifest<'_> {
    /// It with the framework at `framework` and, in the app's own, [`VITE`] at `vite`; none
    /// when it does not name the framework.
    fn moved(self, framework: &str, vite: &str) -> Result<Option<String>, Error> {
        let Some(asked) = self.asked(PACKAGE, framework)? else {
            return Ok(None);
        };
        let version = |wanted: &str| format!("\"={wanted}\"");
        // The later place first, so that the other still stands where it was read.
        let mut edits = vec![(asked.at, version(framework))];
        if self.path == MANIFEST {
            edits.push(match self.asked(VITE, vite)? {
                Some(beside) => (beside.at, version(vite)),
                None => self.line(asked.end, &format!("{VITE} = \"={vite}\"")),
            });
        }
        edits.sort_by_key(|(at, _)| Reverse(at.start));
        let mut text = self.text.to_owned();
        for (at, new) in edits {
            let (before, after) = (text.get(..at.start), text.get(at.end..));
            let (Some(before), Some(after)) = (before, after) else {
                return Err(self.unclear(PACKAGE, framework));
            };
            // A version that is there already is left in the quotes it is in.
            if text.get(at.clone()).map(unquoted) != Some(unquoted(&new)) {
                text = format!("{before}{new}{after}");
            }
        }
        // Read again: a line put in another table than was meant is no dependency.
        let is_at = |package: &str, wanted: &str| {
            let read = Manifest {
                text: &text,
                ..self
            }
            .asked(package, wanted);
            read.map(|asked| asked.is_some_and(|asked| asked.version == wanted))
        };
        if !is_at(PACKAGE, framework)? {
            return Err(self.unclear(PACKAGE, framework));
        }
        if self.path == MANIFEST && !is_at(VITE, vite)? {
            return Err(self.unclear(VITE, vite));
        }
        Ok(Some(text))
    }

    /// Where it asks for `package`, which the recipes want at `wanted`; none when it does not.
    fn asked(self, package: &str, wanted: &str) -> Result<Option<Asked>, Error> {
        let read = DeTable::parse(self.text)
            .map_err(|error| Error::Refused(format!("`{}` cannot be read: {error}", self.path)))?;
        let table = |name: &str| read.get_ref().get(name)?.get_ref().as_table();
        let patches = table("patch").into_iter().flat_map(|all| all.values());
        let patches = patches.filter_map(|one| one.get_ref().as_table());
        if patches
            .chain(table("replace"))
            .flat_map(|all| all.iter())
            .any(|(name, its)| {
                name.get_ref().split(':').next() == Some(package) || is_of(its.get_ref(), package)
            })
        {
            return Err(self.elsewhere(package, wanted));
        }
        let Some(all) = table("dependencies") else {
            return Ok(None);
        };
        let mut others = all.iter().filter(|(name, _)| name.get_ref() != package);
        if others.any(|(_, its)| is_of(its.get_ref(), package)) {
            return Err(self.elsewhere(package, wanted));
        }
        let Some(its) = all.get(package) else {
            return Ok(None);
        };
        let version = match its.get_ref() {
            DeValue::Table(given) => {
                let is_elsewhere = given.iter().any(|(key, value)| {
                    let key = key.get_ref().as_ref();
                    ELSEWHERE.contains(&key)
                        || (key == "package" && value.get_ref().as_str() != Some(package))
                });
                if is_elsewhere {
                    return Err(self.elsewhere(package, wanted));
                }
                given.get("version")
            }
            _ => Some(its),
        };
        let asked = version.and_then(|version| Some((version.get_ref().as_str()?, version.span())));
        let Some((asked, at)) = asked else {
            return Err(self.unclear(package, wanted));
        };
        let exact = asked.strip_prefix('=');
        let Some((exact, numbers)) = exact.and_then(|exact| Some((exact, parts(exact)?))) else {
            return Err(self.unclear(package, wanted));
        };
        // Written with an escape, the text there is not the version it stands for.
        if self.text.get(at.clone()).map(unquoted) != Some(asked) {
            return Err(self.unclear(package, wanted));
        }
        if Some(numbers) > parts(wanted) {
            return Err(Error::Refused(format!(
                "`{}` asks for `{package}` {exact}, and this `ignibyte` writes for {wanted}; use \
                 the newer `ignibyte` that wrote it",
                self.path
            )));
        }
        Ok(Some(Asked {
            version: exact.to_owned(),
            end: its.span().end.max(at.end),
            at,
        }))
    }

    /// Where `line` goes, with [`WHY`] above it: under the line that `end` is in, whose own end
    /// it has.
    fn line(self, end: usize, line: &str) -> (Range<usize>, String) {
        let after = self.text.get(end..).unwrap_or_default();
        let (at, whole) = match after.find('\n') {
            Some(at) => (end + at + 1, true),
            None => (self.text.len(), false),
        };
        let is_wide = self
            .text
            .get(..at)
            .is_some_and(|before| before.ends_with("\r\n"));
        let next = if is_wide { "\r\n" } else { "\n" };
        let lines: Vec<&str> = WHY.lines().chain([line]).collect();
        let lines = lines.join(next);
        let text = if whole {
            format!("{lines}{next}")
        } else {
            format!("{next}{lines}")
        };
        (at..at, text)
    }

    /// The refusal of a `package` that is not asked for as the recipes ask for it.
    fn unclear(self, package: &str, wanted: &str) -> Error {
        Error::Refused(format!(
            "`{}` does not ask for one exact version of `{package}`; the recipes write for one, \
             so ask for it exactly, on a line under `[dependencies]`: `version = \"={wanted}\"`",
            self.path
        ))
    }

    /// The refusal of a `package` that comes from elsewhere, or by another name.
    fn elsewhere(self, package: &str, wanted: &str) -> Error {
        Error::Refused(format!(
            "`{}` takes `{package}` from another place, or by another name; the recipes write for \
             the released one, so ask for that alone: `version = \"={wanted}\"`",
            self.path
        ))
    }
}

/// Whether `its`, what a dependency is given, says that it is `package`.
fn is_of(its: &DeValue<'_>, package: &str) -> bool {
    its.get("package")
        .is_some_and(|name| name.get_ref().as_str() == Some(package))
}

/// `text` without the quotes of a TOML string.
fn unquoted(text: &str) -> &str {
    let without = |quote: char| text.strip_prefix(quote)?.strip_suffix(quote);
    without('"').or_else(|| without('\'')).unwrap_or(text)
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

/// The major, minor and patch of `version`, which order as versions do; none of anything else.
/// Cargo reads `=0.5` as every 0.5, so a version with fewer numbers is no exact one.
fn parts(version: &str) -> Option<[u64; 3]> {
    // A sign or a zero in front reads as a number too, and is no version's.
    let number = |part: &str| {
        let number: u64 = part.parse().ok()?;
        (number.to_string() == part).then_some(number)
    };
    let numbers: Option<Vec<u64>> = version.split('.').map(number).collect();
    numbers?.try_into().ok()
}

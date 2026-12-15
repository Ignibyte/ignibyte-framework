//! The `vibe` recipe and what is done with a draft: `ignibyte make:vibe`
//! begins one, `ignibyte vibe check` says what of it cannot be rebuilt, and
//! [`taken`] rebuilds it for `ignibyte make:page --vibe`.
//!
//! A draft goes by the name of its page: `vibe/Overview.tsx` is the draft of
//! `resources/js/pages/Overview.tsx`. The rules are `ignibyte-vibe`'s.

use std::path::Path;

use ignibyte_vibe::Fault;
use ignibyte_vibe::Rebuilt;
use rustal_wf::digest;
use serde::Serialize;

use crate::catalog;
use crate::crud;
use crate::engine;
use crate::engine::Mode;
use crate::error::Error;
use crate::record;
use crate::rules;
use crate::shell;
use crate::tool;

/// The folder of the drafts.
pub(crate) const FOLDER: &str = "vibe";

/// What a draft's file ends in.
const SUFFIX: &str = ".tsx";

/// The app's build, whose lint and format must leave the drafts alone.
const CONFIG: &str = "vite.config.ts";

/// The pattern by which they do.
const IGNORED: &str = "'vibe/**'";

/// What the draft's template is given.
#[derive(Debug, Serialize)]
struct View<'given> {
    /// The page's name.
    name: &'given str,
    /// Its title.
    label: String,
}

/// A draft, rebuilt.
#[derive(Debug)]
pub(crate) struct Taken {
    /// What it became.
    pub(crate) rebuilt: Rebuilt,
    /// The SHA-256 of the draft, which the page's spec carries.
    pub(crate) stamp: String,
}

/// The draft of the page `name`.
pub(crate) fn path(name: &str) -> String {
    format!("{FOLDER}/{name}{SUFFIX}")
}

/// `ignibyte make:vibe`: the draft of the page `name`, a copy of the file
/// `from` when there is one.
///
/// # Errors
///
/// [`Error::Refused`] when the app has no shell, when its lint would judge a
/// draft, when `from` is not there, and when the draft is; [`Error::Specs`]
/// when `name` is not a page's; and what [`engine::apply`] returns.
pub(crate) fn make(
    root: &Path,
    name: &str,
    from: Option<&str>,
    mode: Mode,
) -> Result<Vec<String>, Error> {
    if !shell::present(root)? {
        return Err(Error::Refused(
            "the app has no shell, whose library a draft is rebuilt from; run `ignibyte \
             make:shell` first"
                .to_owned(),
        ));
    }
    if !rules::is_pascal(name) {
        return Err(Error::Specs(vec![format!(
            "`{name}` is not a page's name: Pascal case, as `Reports` or `SalesReport`"
        )]));
    }
    let config = engine::read(&root.join(CONFIG))?.unwrap_or_default();
    if config.matches(IGNORED).count() < 2 {
        return Err(Error::Refused(format!(
            "`{CONFIG}` would judge a draft as it does the app; add {IGNORED} to the \
             `ignorePatterns` of both `lint` and `fmt`"
        )));
    }
    let recipe = catalog::recipe("vibe")?;
    let view = View {
        name,
        label: rules::sentence(&rules::snake(name)),
    };
    let mut draft = crud::rendered(&recipe, recipe.output("draft")?, &[("name", name)], &view)?;
    if let Some(from) = from {
        draft.text = engine::read(Path::new(from))?
            .ok_or_else(|| Error::Refused(format!("there is no file `{from}`")))?;
    }
    let plan = [draft];
    record::absent(root, &format!("make:vibe {name}"), &plan)?;
    engine::apply(root, &plan, mode)
}

/// The draft of the page `name`, rebuilt.
///
/// # Errors
///
/// [`Error::Refused`] when there is no such draft, and [`Error::Drafts`] with
/// each line of it that cannot be rebuilt.
pub(crate) fn taken(root: &Path, name: &str) -> Result<Taken, Error> {
    let path = path(name);
    let Some(text) = engine::read(&root.join(&path))? else {
        return Err(Error::Refused(format!(
            "there is no draft `{path}`; `ignibyte make:vibe {name}` begins one, and `--from \
             <file>` takes one in"
        )));
    };
    let rebuilt = ignibyte_vibe::rebuild(&text, name)
        .map_err(|faults| Error::Drafts(told(&path, &faults)))?;
    Ok(Taken {
        rebuilt,
        stamp: digest(&text),
    })
}

/// `ignibyte vibe check`: what of the draft of the page `name`, or of every
/// draft, cannot be rebuilt, and what its page will not keep.
///
/// # Errors
///
/// [`Error::Refused`] when there is no draft, and [`Error::Drafts`] with each
/// line of any that cannot be rebuilt.
pub(crate) fn check(root: &Path, name: Option<&str>) -> Result<Vec<String>, Error> {
    let names = match name {
        Some(name) => vec![name.to_owned()],
        None => names(root)?,
    };
    if names.is_empty() {
        return Err(Error::Refused(format!(
            "there is no draft in `{FOLDER}/`; `ignibyte make:vibe <Name>` begins one"
        )));
    }
    let mut lines = Vec::new();
    let mut refused = Vec::new();
    for name in &names {
        match taken(root, name) {
            Ok(Taken { rebuilt, .. }) => {
                let parts: Vec<&str> = rebuilt
                    .parts
                    .iter()
                    .map(|part| part.name.as_str())
                    .collect();
                let lifted = if parts.is_empty() {
                    String::new()
                } else {
                    format!(", with {} as components of the app's", parts.join(", "))
                };
                lines.push(format!("{}: can be rebuilt{lifted}", path(name)));
                lines.extend(told(&path(name), &rebuilt.lost));
            }
            Err(Error::Drafts(faults)) => refused.extend(faults),
            Err(error) => return Err(error),
        }
    }
    if refused.is_empty() {
        Ok(lines)
    } else {
        Err(Error::Drafts(refused))
    }
}

/// Every draft's name, in order.
///
/// # Errors
///
/// [`Error::Io`] when the folder cannot be read.
pub(crate) fn names(root: &Path) -> Result<Vec<String>, Error> {
    engine::stems(&root.join(FOLDER), SUFFIX)
}

/// Each of `faults`, with the draft `path` it is of.
pub(crate) fn told(path: &str, faults: &[Fault]) -> Vec<String> {
    faults
        .iter()
        .map(|fault| format!("{path}:{fault}"))
        .collect()
}

/// Has the app's own formatter lay `paths` out, when the app has its
/// packages.
///
/// # Errors
///
/// What [`tool::run`] returns.
pub(crate) fn formatted(root: &Path, paths: &[String]) -> Result<(), Error> {
    if paths.is_empty() || !root.join("node_modules").is_dir() {
        return Ok(());
    }
    let mut arguments = vec!["--no-install", "vp", "fmt", "--write"];
    arguments.extend(paths.iter().map(String::as_str));
    tool::run(root, "npx", &arguments, &[])
}

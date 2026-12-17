//! The `shell` recipe: `ignibyte make:shell` writes what an app stands on:
//! how a page is drawn, the layout, sign-in, the account, home and error pages,
//! the command that makes a user, and the strict policy on every answer.
//!
//! Every file is the same for every app, but for those whose template ends in
//! `.tmpl`, which say more in an app with roles. `ignibyte regenerate` keeps the
//! files and the wires current once the command that makes a user exists.

use std::path::Path;

use serde::Serialize;

use crate::catalog::{self, Output, Recipe};
use crate::engine::{self, Mode, Planned};
use crate::error::Error;
use crate::outputs;
use crate::role;

/// The output whose file says the app has the shell.
const MARK: &str = "user-create";

/// What the name of a template ends in that is given whether the app has roles.
const GIVEN: &str = ".tmpl";

/// The file that lists the app's npm packages.
const PACKAGES: &str = "package.json";

/// What such a template is given.
#[derive(Clone, Copy, Debug, Serialize)]
struct Roles {
    /// Whether the app has roles.
    roles: bool,
}

impl Roles {
    /// Whether the app at `root` has them.
    fn of(root: &Path) -> Result<Self, Error> {
        Ok(Self {
            roles: role::present(root)?,
        })
    }
}

/// `ignibyte make:shell`: the shell's files, regions and wires.
///
/// # Errors
///
/// [`Error::Refused`] when the app has the shell already, or when a wire's
/// anchor line is missing, and what [`engine::apply`] returns.
pub(crate) fn make(root: &Path, mode: Mode) -> Result<Vec<String>, Error> {
    let recipe = catalog::recipe("shell")?;
    let mark = &recipe.output(MARK)?.path;
    if engine::read(&root.join(mark))?.is_some() {
        return Err(Error::Refused(format!(
            "`{mark}` exists, so the app has the shell; `ignibyte regenerate` brings it up to date"
        )));
    }
    engine::apply(root, &plan(&recipe, Roles::of(root)?)?, mode)
}

/// What `regenerate` writes for the shell: everything `make:shell` does when
/// the app has the shell, and nothing when it has not.
///
/// # Errors
///
/// What [`plan`] returns.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    if !present(root)? {
        return Ok(Vec::new());
    }
    plan(&catalog::recipe("shell")?, Roles::of(root)?)
}

/// The shell's console command, by its name and its file; none in an app
/// without the shell.
///
/// # Errors
///
/// What [`present`] returns, and [`Error::Recipe`] when the recipe has no
/// such file.
pub(crate) fn command(root: &Path) -> Result<Option<(&'static str, String)>, Error> {
    if !present(root)? {
        return Ok(None);
    }
    let recipe = catalog::recipe("shell")?;
    Ok(Some((
        "user:create",
        recipe.output("user-create")?.path.clone(),
    )))
}

/// Refuses unless the app's `package.json` lists every package the recipe's
/// files import.
pub(crate) fn packages(root: &Path, recipe: &Recipe) -> Result<(), Error> {
    let text = engine::read(&root.join(PACKAGES))?.unwrap_or_default();
    let listed: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| Error::Refused(format!("`{PACKAGES}` is not read: {error}")))?;
    let missing: Vec<&str> = recipe
        .packages
        .iter()
        .filter(|name| {
            !["dependencies", "devDependencies"].iter().any(|key| {
                listed
                    .get(key)
                    .and_then(|all| all.get(name.as_str()))
                    .is_some()
            })
        })
        .map(String::as_str)
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(Error::Refused(format!(
        "`{PACKAGES}` lacks {}, which the recipe `{}` imports; run `npm install {}` first",
        missing
            .iter()
            .map(|name| format!("`{name}`"))
            .collect::<Vec<_>>()
            .join(", "),
        recipe.id,
        missing.join(" ")
    )))
}

/// Whether the app at `root` has the shell.
///
/// # Errors
///
/// [`Error::Io`] when the command's file cannot be read.
pub(crate) fn present(root: &Path) -> Result<bool, Error> {
    let recipe = catalog::recipe("shell")?;
    Ok(engine::read(&root.join(&recipe.output(MARK)?.path))?.is_some())
}

/// The shell's files that read a user's role, for an app that is given its
/// first one; none in an app without the shell.
///
/// # Errors
///
/// What [`current`] returns.
pub(crate) fn with_roles(root: &Path) -> Result<Vec<Planned>, Error> {
    if !present(root)? {
        return Ok(Vec::new());
    }
    let recipe = catalog::recipe("shell")?;
    recipe
        .outputs
        .iter()
        .filter(|output| is_given(output))
        .map(|output| outputs::rendered(&recipe, output, &[], &Roles { roles: true }))
        .collect()
}

/// Whether `output` says more in an app with roles.
fn is_given(output: &Output) -> bool {
    output
        .template
        .as_ref()
        .is_some_and(|name| name.ends_with(GIVEN))
}

/// Every output of `recipe`, in an app with or without `roles`.
///
/// # Errors
///
/// What [`outputs::planned`] returns.
fn plan(recipe: &Recipe, roles: Roles) -> Result<Vec<Planned>, Error> {
    recipe
        .outputs
        .iter()
        .map(|output| {
            if is_given(output) {
                outputs::rendered(recipe, output, &[], &roles)
            } else {
                outputs::planned(recipe, output)
            }
        })
        .collect()
}

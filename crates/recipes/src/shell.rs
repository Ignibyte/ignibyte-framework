//! The `shell` recipe: `ignibyte make:shell` writes what every page of an
//! app stands on. Sign-in and sign-out through Laravel's auth, the signed-in
//! user as a shared prop, one layout with named regions, and the first
//! components of the library.
//!
//! Every file is the same for every app, so a template is written as it
//! is, and a Rust one goes through rustfmt. `ignibyte regenerate` keeps the
//! files and the wires current once the layout exists.

use std::path::Path;

use crate::catalog::{self, Kind, Output, Recipe};
use crate::engine::{self, Anchor, Mode, Planned};
use crate::error::Error;
use crate::look;
use crate::look::Look;
use crate::look::Whose;
use crate::render;
use crate::surface::Served;

/// The output whose file says the app has the shell.
const MARK: &str = "layout";

/// The file that lists the app's npm packages.
const PACKAGES: &str = "package.json";

/// `ignibyte make:shell`: the shell's files, regions and wires, with the base
/// look or one of the app's own.
///
/// # Errors
///
/// [`Error::Refused`] when the app has the shell already, when its
/// `package.json` lacks a package the library imports, or when a wire's
/// anchor line is missing, and what [`engine::apply`] returns.
pub(crate) fn make(root: &Path, look: Whose, mode: Mode) -> Result<Vec<String>, Error> {
    let recipe = catalog::recipe("shell")?;
    let mark = &recipe.output(MARK)?.path;
    if engine::read(&root.join(mark))?.is_some() {
        return Err(Error::Refused(format!(
            "`{mark}` exists, so the app has the shell; `ignibyte regenerate` brings it up to date"
        )));
    }
    packages(root, &recipe)?;
    engine::apply(root, &plan(&recipe, &Look::plain(look))?, mode)
}

/// What `regenerate` writes for the shell: everything `make:shell` does when
/// the app has the shell, and nothing when it has not.
///
/// # Errors
///
/// What [`look::current`] and [`plan`] return.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    if !present(root)? {
        return Ok(Vec::new());
    }
    let recipe = catalog::recipe("shell")?;
    let look = look::current(root, &recipe)?;
    plan(&recipe, &look)
}

/// The routes the shell writes for its pages, and the starter's home page,
/// which the shell rewrites; none in an app without the shell.
///
/// # Errors
///
/// What [`present`] returns.
pub(crate) fn served(root: &Path) -> Result<Vec<Served>, Error> {
    /// Each method, path, handler and page.
    const ROUTES: [(&str, &str, &str, &str); 4] = [
        ("GET", "/", "welcome::show", "Welcome"),
        ("GET", "/sign-in", "auth::show", "auth/SignIn"),
        ("POST", "/sign-in", "auth::store", "auth/SignIn"),
        ("GET", "/account", "account::show", "Account"),
    ];
    if !present(root)? {
        return Ok(Vec::new());
    }
    Ok(ROUTES
        .map(|(method, uri, handler, page)| Served {
            method,
            uri: uri.to_owned(),
            handler: handler.to_owned(),
            page: page.to_owned(),
        })
        .to_vec())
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
/// [`Error::Io`] when the layout's file cannot be read.
pub(crate) fn present(root: &Path) -> Result<bool, Error> {
    let recipe = catalog::recipe("shell")?;
    Ok(engine::read(&root.join(&recipe.output(MARK)?.path))?.is_some())
}

/// Every output of `recipe`, planned as `look` has it.
///
/// # Errors
///
/// [`Error::Recipe`] for an output with neither a template nor a text, and
/// what [`render::rustfmt`] returns.
fn plan(recipe: &Recipe, look: &Look) -> Result<Vec<Planned>, Error> {
    recipe
        .outputs
        .iter()
        .map(|output| look.settle(recipe, &output.id, planned(recipe, output)?))
        .collect()
}

/// One output of `recipe` that is the same for every app, planned: a
/// template written as it is (a Rust one through rustfmt), a region's
/// lines, or a wire's line with its anchor.
///
/// # Errors
///
/// [`Error::Recipe`] for an output with neither a template nor a text, and
/// what [`render::rustfmt`] returns.
pub(crate) fn planned(recipe: &Recipe, output: &Output) -> Result<Planned, Error> {
    let fault = |what: &str| {
        Error::Recipe(format!(
            "recipes/{}/recipe.toml: the output `{}` {what}",
            recipe.id, output.id
        ))
    };
    let text = match (&output.template, &output.text) {
        (Some(name), _) => {
            let text = recipe
                .template(name)
                .ok_or_else(|| fault("names a template that does not exist"))?;
            if Path::new(&output.path)
                .extension()
                .is_some_and(|extension| extension == "rs")
            {
                render::rustfmt(&output.path, text)?
            } else {
                text.to_owned()
            }
        }
        (None, Some(text)) => text.clone(),
        (None, None) => return Err(fault("has neither `template` nor `text`")),
    };
    let anchor = match (&output.before, &output.after) {
        (Some(holds), _) => Some(Anchor {
            holds: holds.clone(),
            after: false,
        }),
        (None, Some(holds)) => Some(Anchor {
            holds: holds.clone(),
            after: true,
        }),
        (None, None) => None,
    };
    if output.kind == Kind::Region && output.region.is_none() {
        return Err(fault("is a region with no `region` name"));
    }
    Ok(Planned {
        path: output.path.clone(),
        kind: output.kind,
        recipe: recipe.id.clone(),
        text,
        region: output.region.clone(),
        anchor,
    })
}

//! The `shell` recipe: `ignibyte make:shell` writes what every page of an
//! app stands on. Sign-in and sign-out through Laravel's auth, the signed-in
//! user as a shared prop, one layout with named regions, and the first
//! components of the library.
//!
//! Every file is the same for every app, so a template is written as it
//! is, and a Rust one goes through rustfmt. `ignibyte regenerate` keeps the
//! files and the wires current once the layout exists.

use std::path::Path;

use serde::Serialize;

use crate::catalog::{self, Kind, Output, Recipe};
use crate::compose;
use crate::compose::ByHand;
use crate::compose::Scope;
use crate::compose::Target;
use crate::crud;
use crate::engine::{self, Anchor, Mode, Planned};
use crate::error::Error;
use crate::icons;
use crate::library;
use crate::look;
use crate::look::Look;
use crate::look::Whose;
use crate::render;
use crate::role;
use crate::surface::Served;

/// The output whose file says the app has the shell.
const MARK: &str = "layout";

/// The file that lists the app's npm packages.
const PACKAGES: &str = "package.json";

/// The outputs that say more in an app with roles.
const ROLED: [&str; 2] = ["auth", "user-create"];

/// What their templates are given.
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
    let mut files = plan(&recipe, &Look::plain(look), Roles::of(root)?)?;
    files.extend(pages(root, &recipe, &files, ByHand::Starter)?);
    engine::apply(root, &icons::with(root, files)?, mode)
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
    let mut files = plan(&recipe, &look, Roles::of(root)?)?;
    files.extend(pages(root, &recipe, &files, ByHand::Kept)?);
    Ok(files)
}

/// The files of the look, the shell's components and its layout among them, as
/// the app has them; none in an app without the shell.
///
/// # Errors
///
/// What [`look::current`] and [`plan`] return.
pub(crate) fn library(root: &Path) -> Result<Vec<Planned>, Error> {
    if !present(root)? {
        return Ok(Vec::new());
    }
    let recipe = catalog::recipe("shell")?;
    let look = look::current(root, &recipe)?;
    recipe
        .outputs
        .iter()
        .filter(|output| output.look && output.template.is_some())
        .map(|output| look.settle(&recipe, &output.id, planned(&recipe, output)?))
        .collect()
}

/// The shell's pages, each composed as its spec, one of `files`, says.
/// `by_hand` is what a page without Ignibyte's mark there is.
///
/// # Errors
///
/// What [`compose::fixed`] returns.
fn pages(
    root: &Path,
    recipe: &Recipe,
    files: &[Planned],
    by_hand: ByHand,
) -> Result<Vec<Planned>, Error> {
    /// Each page's component, its route, the output that is its spec, and the
    /// one that is its file.
    const PAGES: [(&str, Option<&str>, &str, &str); 4] = [
        ("SignIn", Some("/sign-in"), "sign-in-spec", "sign-in-page"),
        ("Account", Some("/account"), "account-spec", "account-page"),
        ("Welcome", Some("/"), "welcome-spec", "welcome-page"),
        ("Error", None, "error-spec", "error-page"),
    ];
    let library = library::shelved(root, files)?;
    let mut out = Vec::new();
    for (name, route, spec, page) in PAGES {
        let target = Target {
            name,
            command: "ignibyte make:shell",
            recipe: &recipe.id,
            path: recipe.output(page)?.path.clone(),
            route,
            by_hand,
        };
        let spec = planned(recipe, recipe.output(spec)?)?;
        out.push(compose::fixed(
            root,
            &spec,
            target,
            &library,
            &Scope::default(),
        )?);
    }
    Ok(out)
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
            roles: Vec::new(),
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
    ROLED
        .iter()
        .map(|id| {
            let output = recipe.output(id)?;
            crud::rendered(&recipe, output, &[], &Roles { roles: true })
        })
        .collect()
}

/// Every output of `recipe`, planned as `look` has it, in an app with or
/// without `roles`.
///
/// # Errors
///
/// [`Error::Recipe`] for an output with neither a template nor a text, and
/// what [`render::rustfmt`] returns.
fn plan(recipe: &Recipe, look: &Look, roles: Roles) -> Result<Vec<Planned>, Error> {
    recipe
        .outputs
        .iter()
        // A page has no template: its spec composes it.
        .filter(|output| output.template.is_some() || output.text.is_some())
        .map(|output| {
            let planned = if ROLED.contains(&output.id.as_str()) {
                crud::rendered(recipe, output, &[], &roles)?
            } else {
                planned(recipe, output)?
            };
            look.settle(recipe, &output.id, planned)
        })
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

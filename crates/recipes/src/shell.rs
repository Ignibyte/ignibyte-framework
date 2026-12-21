//! The `shell` recipe: `ignibyte make:shell` writes what an app stands on:
//! how a page is drawn, the layout, sign-in, the account, home and error pages,
//! the command that makes a user, and the strict policy on every answer.
//!
//! Every file is the same for every app, but for those whose template ends in
//! `.tmpl`, which say more in an app with roles, blocks or pages of its own, the files of the look, which are
//! as `look.toml` has them ([`look`]), and the icons ([`icons`]). `ignibyte regenerate` keeps the
//! files and the wires current once the command that makes a user exists.

use std::path::Path;

use serde::Serialize;

use crate::block;
use crate::catalog::{self, Output, Recipe};
use crate::compose;
use crate::compose::Library;
use crate::compose::Made;
use crate::compose::Target;
use crate::engine::{self, Mode, Planned};
use crate::error::Error;
use crate::frame;
use crate::frame::Framed;
use crate::icons;
use crate::library;
use crate::live;
use crate::look::{self, Look, Whose};
use crate::outputs;
use crate::role;
use crate::surface::Served;

/// The output whose file says the app has the shell.
const MARK: &str = "user-create";

/// Each page of the shell's: its spec's output, its own, and its route; the page
/// an error is drawn on has none.
const PAGES: [(&str, &str, Option<&str>); 6] = [
    ("sign-in-spec", "sign-in-page", Some("/sign-in")),
    ("account-spec", "account-page", Some("/account")),
    ("welcome-spec", "welcome-page", Some("/")),
    ("error-spec", "error-page", None),
    ("error-public-spec", "error-public-page", None),
    ("error-print-spec", "error-print-page", None),
];

/// What the name of a template ends in that is given what the app has.
const GIVEN: &str = ".tmpl";

/// The file that lists the app's npm packages.
const PACKAGES: &str = "package.json";

/// What such a template is given.
#[derive(Clone, Copy, Debug, Serialize)]
struct Has {
    /// Whether the app has roles.
    roles: bool,
    /// Whether it has blocks.
    blocks: bool,
    /// Whether one of them is a part, which is asked for by itself.
    parts: bool,
    /// What of the app is live; none when nothing is.
    live: Option<Live>,
}

/// What of an app is live, which says whether `draw` asks its blocks.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
enum Live {
    /// A dashboard's panels alone.
    Panels,
    /// A block, and perhaps panels too.
    Blocks,
}

impl Has {
    /// What the app at `root` has.
    fn of(root: &Path) -> Result<Self, Error> {
        Ok(Self {
            roles: role::present(root)?,
            blocks: block::present(root)?,
            parts: block::all(root)?.iter().any(|(_, one)| one.is_part()),
            live: if block::all(root)?
                .iter()
                .any(|(_, one)| !one.live().is_empty())
            {
                Some(Live::Blocks)
            } else if live::present(root)? {
                Some(Live::Panels)
            } else {
                None
            },
        })
    }
}

/// `ignibyte make:shell`: the shell's files, regions and wires.
///
/// # Errors
///
/// [`Error::Refused`] when the app has the shell already, when its
/// `package.json` lacks a package the stylesheet is built with, or when a wire's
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
    let mut files = plan(&recipe, &Look::plain(look), Has::of(root)?)?;
    let library = library::shelved(root, &files)?;
    let pages = pages(root, &recipe, &library)?;
    files.extend(pages.into_iter().map(|made| made.planned));
    files.extend(frame::plan(&[], &framed(root, &library)?, &library, None)?);
    engine::apply(root, &icons::with(root, files)?, mode)
}

/// What `regenerate` writes for the shell: everything `make:shell` does but the
/// nav and the layouts, which are from the app's pages too, when the app has the
/// shell, and nothing when it has not.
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
    let mut files = plan(&recipe, &look, Has::of(root)?)?;
    let pages = pages(root, &recipe, &library::shelf(root)?)?;
    files.extend(pages.into_iter().map(|made| made.planned));
    Ok(files)
}

/// The files of the look, the shell's components and its layout among them, as
/// the app has them; none in an app without the shell.
///
/// # Errors
///
/// What [`look::current`] and [`outputs::planned`] return.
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
        .map(|output| look.settle(&recipe, &output.id, outputs::planned(&recipe, output)?))
        .collect()
}

/// The shell's pages, each composed as its spec says, in the order of [`PAGES`].
fn pages(root: &Path, recipe: &Recipe, library: &Library) -> Result<Vec<Made>, Error> {
    PAGES
        .into_iter()
        .map(|(spec, page, route)| {
            let target = Target {
                command: "ignibyte make:shell",
                recipe: &recipe.id,
                path: recipe.output(page)?.path.clone(),
                route,
            };
            let spec = outputs::planned(recipe, recipe.output(spec)?)?;
            compose::fixed(root, &spec, target, library)
        })
        .collect()
}

/// Each of the shell's pages whose spec names a layout of the app's own.
///
/// # Errors
///
/// What [`compose::fixed`] returns.
pub(crate) fn framed(root: &Path, library: &Library) -> Result<Vec<Framed>, Error> {
    let recipe = catalog::recipe("shell")?;
    Ok(pages(root, &recipe, library)?
        .into_iter()
        .filter_map(|made| {
            let name = compose::named(&made.planned.path)?;
            Some(Framed {
                view: format!("pages.{name}"),
                layout: made.layout?,
                path: None,
                home: None,
            })
        })
        .collect())
}

/// The routes the shell writes for its pages, and the starter's for the home
/// page; none in an app without the shell.
///
/// # Errors
///
/// What [`present`] returns.
pub(crate) fn served(root: &Path) -> Result<Vec<Served>, Error> {
    /// Each method, path, handler and page.
    const ROUTES: [(&str, &str, &str, &str); 4] = [
        ("GET", "/", "welcome::show", "welcome"),
        ("GET", "/sign-in", "auth::show", "sign-in"),
        ("POST", "/sign-in", "auth::store", "sign-in"),
        ("GET", "/account", "account::show", "account"),
    ];
    if !present(root)? {
        return Ok(Vec::new());
    }
    Ok(ROUTES
        .map(|(method, uri, handler, page)| Served {
            method,
            uri: uri.to_owned(),
            handler: handler.to_owned(),
            page: Some(page.to_owned()),
            action: None,
            files: None,
            feed: None,
            choices: None,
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
    let has = Has {
        roles: true,
        ..Has::of(root)?
    };
    recipe
        .outputs
        .iter()
        .filter(|output| is_given(output) && !is_framed(output))
        .map(|output| outputs::rendered(&recipe, output, &[], &has))
        .collect()
}

/// Whether `output` is from the app's pages, and [`frame::plan`]'s to write.
fn is_framed(output: &Output) -> bool {
    frame::OUTPUTS.contains(&output.id.as_str())
}

/// Whether `output` says more in an app that has more.
fn is_given(output: &Output) -> bool {
    output
        .template
        .as_ref()
        .is_some_and(|name| name.ends_with(GIVEN))
}

/// Every output of `recipe` as `look` has it, in an app that `has` so much. The
/// pages and the icons have neither a template nor a text: [`pages`] and
/// [`icons::with`] write them.
///
/// # Errors
///
/// What [`outputs::planned`] and [`Look::settle`] return.
fn plan(recipe: &Recipe, look: &Look, has: Has) -> Result<Vec<Planned>, Error> {
    recipe
        .outputs
        .iter()
        .filter(|output| output.template.is_some() || output.text.is_some())
        .filter(|output| !is_framed(output))
        .map(|output| {
            let planned = if is_given(output) {
                outputs::rendered(recipe, output, &[], &has)?
            } else {
                outputs::planned(recipe, output)?
            };
            look.settle(recipe, &output.id, planned)
        })
        .collect()
}

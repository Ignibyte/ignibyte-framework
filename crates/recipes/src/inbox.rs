//! The inbox, which the `notification` recipe writes with the first
//! notification kept in the app (`via` holds `app`): the channel `app`, the
//! model of a notice kept, its page and its routes. A user reads their own
//! notices alone.

use std::path::Path;

use serde::Serialize;

use crate::catalog::{self, Recipe};
use crate::compose::{self, Library, Target};
use crate::engine::{self, Planned};
use crate::entity;
use crate::error::Error;
use crate::frame::{Framed, Link};
use crate::outputs;
use crate::part;
use crate::render;
use crate::role::Access;
use crate::rules;
use crate::surface::Served;

/// The inbox's page, as its template is named.
const PAGE: &str = "inbox/index";

/// Its path.
const PATH: &str = "/inbox";

/// The outputs of the recipe that are the inbox's, by the start of their id.
pub(crate) const OUTPUTS: &str = "inbox";

/// The end of the stem of the migration that adds `inbox_items.body`.
const BODY: &str = "_add_body_to_inbox_items_table";

/// Where the app's migrations are.
const MIGRATIONS: &str = "database/migrations";

/// Whether the app at `root` keeps notices and lacks the migration of
/// `inbox_items.body`.
///
/// # Errors
///
/// What [`part::kept`] returns, and [`Error::Io`] when its migrations cannot
/// be listed.
fn lacks(root: &Path) -> Result<bool, Error> {
    if !part::kept(root)? {
        return Ok(false);
    }
    let stems = engine::stems(&root.join(MIGRATIONS), ".rs")?;
    Ok(!stems.iter().any(|stem| stem.ends_with(BODY)))
}

/// The migration of `inbox_items.body`, when the app keeps notices and lacks
/// it: its version is `at`, or a second after `newest`, which it then is.
///
/// # Errors
///
/// [`Error::Refused`] when `at` is no later version, and what [`lacks`]
/// returns.
pub(crate) fn migration(
    root: &Path,
    at: Option<&str>,
    newest: &mut Option<String>,
) -> Result<Vec<Planned>, Error> {
    if !lacks(root)? {
        return Ok(Vec::new());
    }
    let version = if newest.is_some() {
        rules::version(at, newest.as_deref()).map_err(Error::Refused)?
    } else {
        entity::version(root, at)?
    };
    let recipe = catalog::recipe("notification")?;
    let output = recipe.output("inbox-body-migration")?;
    let mut planned = outputs::planned(&recipe, output)?;
    planned.path = render::path(&recipe, &output.path, &[("version", &version)])?;
    *newest = Some(version);
    Ok(vec![planned])
}

/// What `regenerate --check` says of the migration an inbox lacks.
///
/// # Errors
///
/// What [`lacks`] returns.
pub(crate) fn missing(root: &Path) -> Result<Vec<String>, Error> {
    Ok(lacks(root)?
        .then(|| "missing the migration of `inbox_items.body` (recipe `notification`)".to_owned())
        .into_iter()
        .collect())
}

/// What the inbox's static templates are given: nothing.
#[derive(Debug, Serialize)]
struct Nothing {}

/// Everything the inbox is: its module, its page's spec and template, and its
/// two wires. Not its migration, which is written once, by `make`.
///
/// # Errors
///
/// What [`compose::fixed`] and [`outputs::rendered`] return.
pub(crate) fn plan(root: &Path, recipe: &Recipe, library: &Library) -> Result<Vec<Planned>, Error> {
    let mut out = vec![
        outputs::rendered(recipe, recipe.output("inbox")?, &[], &Nothing {})?,
        outputs::planned(recipe, recipe.output("inbox-wire")?)?,
        outputs::planned(recipe, recipe.output("inbox-routes")?)?,
    ];
    let (spec, made) = composed(root, recipe, library)?;
    out.push(spec);
    out.push(made.planned);
    Ok(out)
}

/// The inbox's page: its spec, and its template.
fn composed(
    root: &Path,
    recipe: &Recipe,
    library: &Library,
) -> Result<(Planned, compose::Made), Error> {
    let spec = outputs::rendered(recipe, recipe.output("inbox-spec")?, &[], &Nothing {})?;
    let target = Target {
        command: "ignibyte make:notification",
        recipe: &recipe.id,
        path: recipe.output("inbox-page")?.path.clone(),
        route: Some(PATH),
    };
    let made = compose::fixed(root, &spec, target, library)?;
    Ok((spec, made))
}

/// The inbox's page, when its layout is not the app's.
///
/// # Errors
///
/// What [`compose::fixed`] returns.
pub(crate) fn framed(root: &Path, library: &Library) -> Result<Vec<Framed>, Error> {
    if !part::kept(root)? {
        return Ok(Vec::new());
    }
    let recipe = catalog::recipe("notification")?;
    let (_, made) = composed(root, &recipe, library)?;
    Ok(made
        .layout
        .map(|layout| Framed {
            view: format!("pages.{}", PAGE.replace('/', ".")),
            layout,
            path: Some(PATH.to_owned()),
            home: None,
        })
        .into_iter()
        .collect())
}

/// The inbox's link in the nav, for a signed-in user.
///
/// # Errors
///
/// What [`part::kept`] returns.
pub(crate) fn link(root: &Path) -> Result<Option<Link>, Error> {
    Ok(part::kept(root)?.then(|| Link {
        label: "Inbox".to_owned(),
        href: PATH.to_owned(),
        icon: Some("inbox".to_owned()),
        group: None,
        access: Access::User,
    }))
}

/// The inbox's routes: its page, and the post that opens a notice.
///
/// # Errors
///
/// What [`part::kept`] returns.
pub(crate) fn served(root: &Path) -> Result<Vec<Served>, Error> {
    if !part::kept(root)? {
        return Ok(Vec::new());
    }
    let routes = [
        ("GET", PATH.to_owned(), "index"),
        ("POST", format!("{PATH}/{{id}}"), "open"),
    ];
    Ok(routes
        .into_iter()
        .map(|(method, uri, function)| Served {
            method,
            uri,
            handler: format!("inbox::{function}"),
            page: Some(PAGE.to_owned()),
            action: None,
            files: None,
            feed: None,
            choices: None,
            roles: Vec::new(),
        })
        .collect())
}

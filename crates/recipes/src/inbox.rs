//! The inbox, which the `notification` recipe writes with the first
//! notification kept in the app (`via` holds `app`): the channel `app`, the
//! model of a notice kept, its page and its routes. A user reads their own
//! notices alone.

use std::path::Path;

use serde::Serialize;

use crate::catalog::{self, Recipe};
use crate::compose::{self, Library, Target};
use crate::engine::Planned;
use crate::error::Error;
use crate::frame::{Framed, Link};
use crate::outputs;
use crate::part;
use crate::role::Access;
use crate::surface::Served;

/// The inbox's page, as its template is named.
const PAGE: &str = "inbox/index";

/// Its path.
const PATH: &str = "/inbox";

/// The outputs of the recipe that are the inbox's, by the start of their id.
pub(crate) const OUTPUTS: &str = "inbox";

/// The recipe's migrations that add a column to `inbox_items`, in their order, each with
/// its column.
const LATER: [(&str, &str); 2] = [
    ("inbox-body-migration", "body"),
    ("inbox-key-migration", "key"),
];

/// The recipe's migrations that the first notification kept in the app is written with.
pub(crate) const MIGRATIONS: [&str; 3] = [
    "inbox-migration",
    "inbox-body-migration",
    "inbox-key-migration",
];

/// The migrations of [`LATER`] that the app at `root` lacks, when it keeps notices.
///
/// # Errors
///
/// What [`part::kept`] returns, and [`Error::Io`] when its migrations cannot
/// be listed.
fn lacked(root: &Path, recipe: &Recipe) -> Result<Vec<(&'static str, &'static str)>, Error> {
    let mut out = Vec::new();
    if part::kept(root)? {
        for (id, column) in LATER {
            if part::lacks(root, recipe, id)? {
                out.push((id, column));
            }
        }
    }
    Ok(out)
}

/// The migration of each column `inbox_items` lacks, when the app keeps notices: the
/// first at the version `at`, or a second after `newest`, and each of the others a second
/// after the one before. `newest` is then the last one's.
///
/// # Errors
///
/// [`Error::Refused`] when `at` is no later version, and what [`lacked`]
/// returns.
pub(crate) fn migrations(
    root: &Path,
    mut at: Option<&str>,
    newest: &mut Option<String>,
) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("notification")?;
    let mut out = Vec::new();
    for (id, _) in lacked(root, &recipe)? {
        out.push(part::later(root, &recipe, id, at.take(), newest)?);
    }
    Ok(out)
}

/// What `regenerate --check` says of each migration an inbox lacks.
///
/// # Errors
///
/// What [`lacked`] returns.
pub(crate) fn missing(root: &Path) -> Result<Vec<String>, Error> {
    Ok(lacked(root, &catalog::recipe("notification")?)?
        .into_iter()
        .map(|(_, column)| {
            format!("missing the migration of `inbox_items.{column}` (recipe `notification`)")
        })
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

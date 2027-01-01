//! The `members` recipe: `ignibyte make:members <Name> --access <role>` gives
//! the app the page on which its users are listed and one is added. The
//! `[members]` table of the page's spec is a [`List`] of the users, who are no
//! entity's rows: [`users`] is what the list reads in an entity's place.

use std::path::Path;

use serde::Serialize;

use crate::action;
use crate::catalog::{self, Recipe};
use crate::compose::{self, Library, Target};
use crate::crud::{self, Listed};
use crate::engine::{self, Mode, Planned};
use crate::entity;
use crate::entity::Spec;
use crate::error::Error;
use crate::frame::Framed;
use crate::list::List;
use crate::list::View;
use crate::outputs;
use crate::page::{self, Page};
use crate::render;
use crate::role::Access;
use crate::rules;
use crate::surface::Served;

/// The field of a user that holds a role.
pub(crate) const ROLE: &str = "role";

/// The field of a user that holds when they were turned off.
pub(crate) const OFF: &str = "deactivated_at";

/// The fields of a user the page may show, as `--field` writes one.
const FIELDS: [&str; 4] = [
    "name:string:255",
    "email:string:255",
    "role:string:40:optional",
    "deactivated_at:datetime:optional",
];

/// What the recipe's templates are given.
#[derive(Debug, Serialize)]
pub(crate) struct Members<'page> {
    /// The list of the users.
    #[serde(flatten)]
    list: View<'page>,
}

/// The app's users as an entity's spec would describe them, for a list alone:
/// no file holds it, and no other recipe reads it.
fn users() -> Spec {
    let lines = FIELDS.map(str::to_owned);
    let (mut fields, _) = entity::field_lines(&lines);
    // A member turned off is said so, not "deactivated".
    for (name, field) in &mut fields {
        if name == OFF {
            field.label = Some("Turned off".to_owned());
        }
    }
    Spec {
        name: "User".to_owned(),
        table: "users".to_owned(),
        about: None,
        owner: None,
        access: None,
        list: None,
        icon: None,
        group: None,
        nav: true,
        create: true,
        example: None,
        fields,
        guards: Vec::new(),
        referred: Vec::new(),
        public: None,
        single: false,
        indexes: Vec::new(),
    }
}

/// The list a new page has: every field, narrowed by the role.
pub(crate) fn begun() -> List {
    List::of(
        ["name", "email", ROLE].map(str::to_owned).to_vec(),
        vec![ROLE.to_owned()],
        vec!["name".to_owned(), "email".to_owned()],
    )
}

/// What in the `[members]` table `list` of a page for `access` is refused, one
/// line each.
pub(crate) fn problems(list: &List, access: &Access) -> Vec<String> {
    let mut out = Vec::new();
    if access.roles().is_empty() {
        out.push(format!(
            "`access` is {access}, and who opens this page gives a user any role: name the roles it \
             is for, as `--access admin`"
        ));
    }
    out.extend(list.own_problems(&users(), &[]));
    out
}

/// What the templates are given for `page`, whose `[members]` is `list`; none
/// when a field it names is none of a user's.
pub(crate) fn view<'page>(list: &List, page: &'page Page) -> Option<Members<'page>> {
    let users = users();
    let half = list.half(&users, &[], &Access::User)?;
    let mut list = list.view_of(page, &users, half)?.naming_roles();
    list.add_uses(&[
        "use laravel::auth::Authenticated;",
        "use laravel::context;",
        "use laravel::db::{self, DatabaseError};",
        "use laravel::http::{IntoResponse, Request, Response, StatusCode};",
        "use laravel::model::{create, update};",
        "use laravel::prelude::{Params, Redirect, Valid};",
        "use laravel::str;",
        "use laravel::time::Timestamp;",
        "use laravel::validation::{ValidatesRequest, invalid};",
        "use serde::Serialize;",
    ]);
    Some(Members { list })
}

/// The end of the stem of the migration that adds `users.deactivated_at`.
const MIGRATION: &str = "_add_deactivated_at_to_users_table";

/// Where the app's migrations are.
const MIGRATIONS: &str = "database/migrations";

/// The invited page, as its template is named.
pub(crate) const INVITED: &str = "members/invited";

/// Where an invitation's link leads.
const LINK: &str = "/invited/{id}/{version}";

/// What the members' static templates are given: nothing.
#[derive(Debug, Serialize)]
struct Nothing {}

/// Whether the app at `root` lacks the migration of `users.deactivated_at`.
///
/// # Errors
///
/// [`Error::Io`] when its migrations cannot be listed.
fn lacks(root: &Path) -> Result<bool, Error> {
    let stems = engine::stems(&root.join(MIGRATIONS), ".rs")?;
    Ok(!stems.iter().any(|stem| stem.ends_with(MIGRATION)))
}

/// The migration of `users.deactivated_at`, when the app lacks it: its version
/// is `at`, or a second after `newest`, which it then is.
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
    let recipe = catalog::recipe("members")?;
    let output = recipe.output("migration")?;
    let mut planned = outputs::planned(&recipe, output)?;
    planned.path = render::path(&recipe, &output.path, &[("version", &version)])?;
    *newest = Some(version);
    Ok(vec![planned])
}

/// What the app's first members page changes of what was there: each crud and each action
/// that offers the staff, who are its active members from then on; nothing once the app
/// has such a page. `all` are the app's entities.
///
/// # Errors
///
/// [`Error::Refused`], naming each, when one of them is not as its recipe last wrote it;
/// and what [`crud::offering`] and [`action::halves`] return.
pub(crate) fn following(root: &Path, all: &[Listed<'_>]) -> Result<Vec<Planned>, Error> {
    if page::has_members(root)? {
        return Ok(Vec::new());
    }
    let offering = |off: Option<&'static str>| -> Result<Vec<Planned>, Error> {
        let mut out = crud::offering(root, all, off)?;
        out.extend(action::halves(root, off)?);
        Ok(out)
    };
    let pairs = offering(None)?.into_iter().zip(offering(Some(OFF))?);
    let (held, due): (Vec<Planned>, Vec<Planned>) =
        pairs.filter(|(held, due)| held.text != due.text).unzip();
    match engine::apply(root, &held, Mode::Check) {
        Ok(_) => Ok(due),
        Err(Error::Drift(lines)) => Err(Error::Refused(format!(
            "the first members page changes whom these offer, and they are not as their recipe \
             last wrote them, so nothing was written:\n  {}\n    move what was changed by hand \
             elsewhere, run `ignibyte regenerate`, then this again",
            lines.join("\n  ")
        ))),
        Err(error) => Err(error),
    }
}

/// What `regenerate --check` says of the migration a members page lacks.
///
/// # Errors
///
/// What [`lacks`] returns.
pub(crate) fn missing(root: &Path) -> Result<Vec<String>, Error> {
    Ok(lacks(root)?
        .then(|| "missing the migration of `users.deactivated_at` (recipe `members`)".to_owned())
        .into_iter()
        .collect())
}

/// What the app's members pages share: who may be turned off, the
/// invitations, the mail, the invited page, and the wires of its routes and of
/// the user's column; with the invited page's layout, when it is not the app's.
///
/// # Errors
///
/// What [`compose::fixed`] and [`outputs::rendered`] return.
pub(crate) fn shared(root: &Path, library: &Library) -> Result<(Vec<Planned>, Vec<Framed>), Error> {
    let recipe = catalog::recipe("members")?;
    let mut out = Vec::new();
    // Each is copied as written: the mail is a template of the app's.
    for id in [
        "core",
        "invitation",
        "invitation-mail",
        "invitation-routes",
        "user-wire",
    ] {
        out.push(outputs::planned(&recipe, recipe.output(id)?)?);
    }
    let (spec, made) = invited(root, &recipe, library)?;
    out.extend([spec, made.planned]);
    let framed = made.layout.map(|layout| Framed {
        view: format!("pages.{}", INVITED.replace('/', ".")),
        layout,
        path: Some(LINK.to_owned()),
        home: None,
    });
    Ok((out, framed.into_iter().collect()))
}

/// The invited page: its spec, and its template.
fn invited(
    root: &Path,
    recipe: &Recipe,
    library: &Library,
) -> Result<(Planned, compose::Made), Error> {
    let spec = outputs::rendered(recipe, recipe.output("invitation-spec")?, &[], &Nothing {})?;
    let target = Target {
        command: "ignibyte make:members",
        recipe: &recipe.id,
        path: recipe.output("invitation-page")?.path.clone(),
        route: Some(LINK),
    };
    let made = compose::fixed(root, &spec, target, library)?;
    Ok((spec, made))
}

/// The invitations' routes: the page a link opens, and its post.
pub(crate) fn served() -> Vec<Served> {
    [("GET", "show"), ("POST", "accept")]
        .into_iter()
        .map(|(method, function)| Served {
            method,
            uri: LINK.to_owned(),
            handler: format!("invitation::{function}"),
            page: Some(INVITED.to_owned()),
            action: None,
            files: None,
            feed: None,
            choices: None,
            roles: Vec::new(),
        })
        .collect()
}

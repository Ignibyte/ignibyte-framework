//! The `members` recipe: `ignibyte make:members <Name> --access <role>` gives
//! the app the page on which its users are listed and one is added. The
//! `[members]` table of the page's spec is a [`List`] of the users, who are no
//! entity's rows: [`users`] is what the list reads in an entity's place.

use serde::Serialize;

use crate::entity;
use crate::entity::Spec;
use crate::list::List;
use crate::list::View;
use crate::page::Page;
use crate::role::Access;

/// The field of a user that holds a role.
pub(crate) const ROLE: &str = "role";

/// The fields of a user the page may show, as `--field` writes one.
const FIELDS: [&str; 3] = [
    "name:string:255",
    "email:string:255",
    "role:string:40:optional",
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
    let (fields, _) = entity::field_lines(&lines);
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
        example: None,
        fields,
        guards: Vec::new(),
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
        "use laravel::db::DatabaseError;",
        "use laravel::hash::Password;",
        "use laravel::model::create;",
        "use laravel::validation::invalid;",
    ]);
    Some(Members { list })
}

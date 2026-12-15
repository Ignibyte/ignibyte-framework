//! The `Note` crud's handlers. This file is the app's: `ignibyte
//! make:crud` wrote it once and never rewrites it. What it calls in
//! `crate::crud::note` is generated from `entities/note.entity.toml`.

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use crate::crud::note::{self, Create, Edit, Saved, Search};
use crate::models::User;

/// The list of the user's rows.
pub async fn index(user: Authenticated<User>, Query(search): Query<Search>) -> laravel::Result<Page> {
    Ok(inertia::render("notes/Index", note::index(&user, &search).await?))
}

/// One row.
pub async fn show(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Page> {
    Ok(inertia::render("notes/Show", note::show(&user, id).await?))
}

/// The form for a new row.
pub async fn create(user: Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render("notes/Create", note::blank(&user).await?))
}

/// Creates a row, and goes to its page.
pub async fn store(user: Authenticated<User>, Valid(input): Valid<Create>) -> laravel::Result<Redirect> {
    let row = note::store(&user, input).await?;

    Ok(Redirect::to(note::path(&row)))
}

/// The form for a row the user has.
pub async fn edit(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Page> {
    Ok(inertia::render("notes/Edit", note::edit(&user, id).await?))
}

/// Saves an edit, and goes to the row's page. When the row changed after
/// the form was opened, nothing is saved: the form is shown again with the
/// row as it is now, and the answer's status is 409.
pub async fn update(
    user: Authenticated<User>,
    Params(id): Params<u64>,
    Valid(input): Valid<Edit>,
) -> laravel::Result<Response> {
    Ok(match note::save(&user, id, input).await? {
        Saved::Written(row) => Redirect::to(note::path(&row)).into_response(),
        Saved::Stale(props) => inertia::render("notes/Edit", props).with_status(409).into_response(),
    })
}

/// Deletes a row, and goes to the list. A row others refer to is kept, and
/// its page is shown again with the reason.
pub async fn destroy(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    note::delete(&user, id).await?;

    Ok(Redirect::to("/notes"))
}

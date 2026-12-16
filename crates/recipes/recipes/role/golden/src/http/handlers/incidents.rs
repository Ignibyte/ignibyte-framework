//! The `Incident` crud's handlers. This file is the app's: `ignibyte
//! make:crud` wrote it once and never rewrites it. What it calls in
//! `crate::crud::incident` is generated from `entities/incident.entity.toml`.

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use crate::crud::incident::{self, Create, Edit, Saved, Search};
use crate::models::User;

/// The list of the rows.
pub async fn index(user: Authenticated<User>, Query(search): Query<Search>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "incidents/Index",
        incident::index(&user, search).await?,
    ))
}

/// One row.
pub async fn show(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Page> {
    Ok(inertia::render("incidents/Show", incident::show(&user, id).await?))
}

/// The form for a new row.
pub async fn create(user: Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render("incidents/Create", incident::blank(&user).await?))
}

/// Creates a row, and goes to its page.
pub async fn store(user: Authenticated<User>, Valid(input): Valid<Create>) -> laravel::Result<Redirect> {
    let row = incident::store(&user, input).await?;

    Ok(Redirect::to(incident::path(&row)))
}

/// The form for a row.
pub async fn edit(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Page> {
    Ok(inertia::render("incidents/Edit", incident::edit(&user, id).await?))
}

/// Saves an edit, and goes to the row's page. When the row changed after
/// the form was opened, nothing is saved: the form is shown again with the
/// row as it is now, and the answer's status is 409.
pub async fn update(
    user: Authenticated<User>,
    Params(id): Params<u64>,
    Valid(input): Valid<Edit>,
) -> laravel::Result<Response> {
    Ok(match incident::save(&user, id, input).await? {
        Saved::Written(row) => Redirect::to(incident::path(&row)).into_response(),
        Saved::Stale(props) => inertia::render("incidents/Edit", props)
            .with_status(409)
            .into_response(),
    })
}

/// Deletes a row, and goes to the list. A row others refer to is kept, and
/// its page is shown again with the reason.
pub async fn destroy(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    incident::delete(&user, id).await?;

    Ok(Redirect::to("/incidents"))
}

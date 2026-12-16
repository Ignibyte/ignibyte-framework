//! The `Announcement` crud's handlers. This file is the app's: `ignibyte
//! make:crud` wrote it once and never rewrites it. What it calls in
//! `crate::crud::announcement` is generated from `entities/announcement.entity.toml`.

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use crate::crud::announcement::{self, Create, Edit, Saved, Search};
use crate::models::User;

/// The list of the rows.
pub async fn index(user: Authenticated<User>, Query(search): Query<Search>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "announcements/Index",
        announcement::index(&user, search).await?,
    ))
}

/// One row.
pub async fn show(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "announcements/Show",
        announcement::show(&user, id).await?,
    ))
}

/// The form for a new row.
pub async fn create(user: Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "announcements/Create",
        announcement::blank(&user).await?,
    ))
}

/// Creates a row, and goes to its page.
pub async fn store(user: Authenticated<User>, Valid(input): Valid<Create>) -> laravel::Result<Redirect> {
    let row = announcement::store(&user, input).await?;

    Ok(Redirect::to(announcement::path(&row)))
}

/// The form for a row.
pub async fn edit(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "announcements/Edit",
        announcement::edit(&user, id).await?,
    ))
}

/// Saves an edit, and goes to the row's page. When the row changed after
/// the form was opened, nothing is saved: the form is shown again with the
/// row as it is now, and the answer's status is 409.
pub async fn update(
    user: Authenticated<User>,
    Params(id): Params<u64>,
    Valid(input): Valid<Edit>,
) -> laravel::Result<Response> {
    Ok(match announcement::save(&user, id, input).await? {
        Saved::Written(row) => Redirect::to(announcement::path(&row)).into_response(),
        Saved::Stale(props) => inertia::render("announcements/Edit", props)
            .with_status(409)
            .into_response(),
    })
}

/// Deletes a row, and goes to the list. A row others refer to is kept, and
/// its page is shown again with the reason.
pub async fn destroy(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    announcement::delete(&user, id).await?;

    Ok(Redirect::to("/announcements"))
}

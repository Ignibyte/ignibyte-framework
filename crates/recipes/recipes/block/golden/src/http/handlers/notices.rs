//! The `Notice` crud's handlers. This file is the app's: `ignibyte
//! make:crud` wrote it once and never rewrites it. What it calls in
//! `crate::crud::notice` is generated from `entities/notice.entity.toml`.

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use crate::crud::notice::{self, Create, Edit, Saved, Search};
use crate::models::User;

/// The list of the rows.
pub async fn index(user: Authenticated<User>, Query(search): Query<Search>) -> laravel::Result<Page> {
    Ok(inertia::render("notices/Index", notice::index(&user, search).await?))
}

/// One row.
pub async fn show(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Page> {
    Ok(inertia::render("notices/Show", notice::show(&user, id).await?))
}

/// The form for a new row.
pub async fn create(user: Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render("notices/Create", notice::blank(&user).await?))
}

/// Creates a row, and goes to its page.
pub async fn store(user: Authenticated<User>, Valid(input): Valid<Create>) -> laravel::Result<Redirect> {
    let row = notice::store(&user, input).await?;

    Ok(Redirect::to(notice::path(&row)))
}

/// The form for a row.
pub async fn edit(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Page> {
    Ok(inertia::render("notices/Edit", notice::edit(&user, id).await?))
}

/// Saves an edit, and goes to the row's page. When the row changed after
/// the form was opened, nothing is saved: the form is shown again with the
/// row as it is now, and the answer's status is 409.
pub async fn update(
    user: Authenticated<User>,
    Params(id): Params<u64>,
    Valid(input): Valid<Edit>,
) -> laravel::Result<Response> {
    Ok(match notice::save(&user, id, input).await? {
        Saved::Written(row) => Redirect::to(notice::path(&row)).into_response(),
        Saved::Stale(props) => inertia::render("notices/Edit", props).with_status(409).into_response(),
    })
}

/// Deletes a row, and goes to the list. A row others refer to is kept, and
/// its page is shown again with the reason.
pub async fn destroy(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    notice::delete(&user, id).await?;

    Ok(Redirect::to("/notices"))
}

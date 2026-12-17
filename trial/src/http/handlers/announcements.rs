//! The `Announcement` crud's handlers. This file is the app's: `ignibyte
//! make:crud` wrote it once and never rewrites it. What it calls in
//! `crate::crud::announcement` is generated from `entities/announcement.entity.toml`.

use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::prelude::*;
use serde::Serialize;

use crate::crud::announcement::{self, Create, Edit, May, Saved, Search};
use crate::models::User;
use crate::page::fields::{Detail, Form};
use crate::page::list::List;
use crate::page::{Drawn, Page, page};

/// What the list's page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct IndexPage {
    list: List,
    may: May,
}

impl Page for IndexPage {
    const VIEW: &'static str = "pages.announcements.index";
}

/// What a row's page is given.
#[derive(Serialize)]
struct ShowPage {
    row: Detail,
    may: May,
}

impl Page for ShowPage {
    const VIEW: &'static str = "pages.announcements.show";
}

/// What the page of a new row is given.
#[derive(Serialize)]
struct CreatePage {
    form: Form,
}

impl Page for CreatePage {
    const VIEW: &'static str = "pages.announcements.create";
}

/// What the page that edits a row is given.
#[derive(Serialize)]
struct EditPage {
    form: Form,
}

impl Page for EditPage {
    const VIEW: &'static str = "pages.announcements.edit";
}

/// The list of the rows.
pub async fn index(user: Authenticated<User>, Query(search): Query<Search>) -> laravel::Result<Drawn> {
    Ok(page(IndexPage {
        list: announcement::index(&user, search).await?,
        may: announcement::may(&user),
    }))
}

/// One row.
pub async fn show(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Drawn> {
    Ok(page(ShowPage {
        row: announcement::show(&user, id).await?,
        may: announcement::may(&user),
    }))
}

/// The form for a new row.
pub async fn create(user: Authenticated<User>) -> laravel::Result<Drawn> {
    Ok(page(CreatePage {
        form: announcement::blank(&user).await?,
    }))
}

/// Creates a row, and goes to its page.
pub async fn store(user: Authenticated<User>, Valid(input): Valid<Create>) -> laravel::Result<Redirect> {
    let row = announcement::store(&user, input).await?;

    Ok(Redirect::to(announcement::path(&row)))
}

/// The form for a row.
pub async fn edit(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Drawn> {
    Ok(page(EditPage {
        form: announcement::edit(&user, id).await?,
    }))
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
        Saved::Stale(form) => page(EditPage { form })
            .with_status(StatusCode::CONFLICT)
            .into_response(),
    })
}

/// Deletes a row, and goes to the list. A row others refer to is kept, and
/// its page is shown again with the reason.
pub async fn destroy(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    announcement::delete(&user, id).await?;

    Ok(Redirect::to("/announcements"))
}

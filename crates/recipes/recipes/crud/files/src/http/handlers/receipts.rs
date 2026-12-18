//! The `Receipt` crud's handlers. This file is the app's: `ignibyte
//! make:crud` wrote it once and never rewrites it. What it calls in
//! `crate::crud::receipt` is generated from `entities/receipt.entity.toml`.

use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::prelude::*;
use serde::Serialize;

use crate::crud::receipt::{self, Create, Edit, Saved, Search};
use crate::models::User;
use crate::page::fields::{Detail, Form};
use crate::page::list::List;
use crate::page::messages::Message;
use crate::page::{Drawn, Page, page};

/// What the list's page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct IndexPage {
    list: List,
}

impl Page for IndexPage {
    const VIEW: &'static str = "pages.receipts.index";
}

/// What a row's page is given.
#[derive(Serialize)]
struct ShowPage {
    row: Detail,
}

impl Page for ShowPage {
    const VIEW: &'static str = "pages.receipts.show";
}

/// What the page of a new row is given.
#[derive(Serialize)]
struct CreatePage {
    form: Form,
}

impl Page for CreatePage {
    const VIEW: &'static str = "pages.receipts.create";
}

/// What the page that edits a row is given.
#[derive(Serialize)]
struct EditPage {
    form: Form,
}

impl Page for EditPage {
    const VIEW: &'static str = "pages.receipts.edit";
}

/// The list of the user's rows.
pub async fn index(user: Authenticated<User>, Query(search): Query<Search>) -> laravel::Result<Drawn> {
    Ok(page(IndexPage {
        list: receipt::index(&user, search).await?,
    }))
}

/// One row.
pub async fn show(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Drawn> {
    Ok(page(ShowPage {
        row: receipt::show(&user, id).await?,
    }))
}

/// The form for a new row.
pub async fn create(user: Authenticated<User>) -> laravel::Result<Drawn> {
    Ok(page(CreatePage {
        form: receipt::blank(&user).await?,
    }))
}

/// Creates a row, and goes to its page.
pub async fn store(user: Authenticated<User>, Valid(input): Valid<Create>) -> laravel::Result<Redirect> {
    let row = receipt::store(&user, input).await?;

    Ok(Message::done("Added.").after(Redirect::to(receipt::path(&row))))
}

/// The form for a row the user has.
pub async fn edit(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Drawn> {
    Ok(page(EditPage {
        form: receipt::edit(&user, id).await?,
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
    Ok(match receipt::save(&user, id, input).await? {
        Saved::Written(row) => Message::done("Saved.")
            .after(Redirect::to(receipt::path(&row)))
            .into_response(),
        Saved::Stale(form) => page(EditPage { form })
            .with_status(StatusCode::CONFLICT)
            .into_response(),
    })
}

/// Deletes a row, and goes to the list. A row others refer to is kept, and
/// its page is shown again with the reason.
pub async fn destroy(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    receipt::delete(&user, id).await?;

    Ok(Message::done("Deleted.").after(Redirect::to("/receipts")))
}

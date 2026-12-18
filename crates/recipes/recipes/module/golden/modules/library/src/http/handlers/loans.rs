//! The `Loan` crud's handlers. This file is the module's: `ignibyte
//! make:crud` wrote it once and never rewrites it. What it calls in
//! `crate::crud::loan` is generated from `modules/library/entities/loan.entity.toml`.

use laravel::http::StatusCode;
use laravel::prelude::*;
use serde::Serialize;

use crate::crud::loan::{self, Create, Edit, Saved, Search};
use crate::page::fields::{Detail, Form};
use crate::page::list::List;
use crate::page::messages::Message;
use crate::page::{Drawn, Page, page};
use crate::provider::Owner;

/// What the list's page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct IndexPage {
    list: List,
}

impl Page for IndexPage {
    const VIEW: &'static str = "pages.loans.index";
}

/// What a row's page is given.
#[derive(Serialize)]
struct ShowPage {
    row: Detail,
}

impl Page for ShowPage {
    const VIEW: &'static str = "pages.loans.show";
}

/// What the page of a new row is given.
#[derive(Serialize)]
struct CreatePage {
    form: Form,
}

impl Page for CreatePage {
    const VIEW: &'static str = "pages.loans.create";
}

/// What the page that edits a row is given.
#[derive(Serialize)]
struct EditPage {
    form: Form,
}

impl Page for EditPage {
    const VIEW: &'static str = "pages.loans.edit";
}

/// The list of the user's rows.
pub async fn index(user: Owner, Query(search): Query<Search>) -> laravel::Result<Drawn> {
    Ok(page(IndexPage {
        list: loan::index(&user, search).await?,
    }))
}

/// One row.
pub async fn show(user: Owner, Params(id): Params<u64>) -> laravel::Result<Drawn> {
    Ok(page(ShowPage {
        row: loan::show(&user, id).await?,
    }))
}

/// The form for a new row.
pub async fn create(user: Owner) -> laravel::Result<Drawn> {
    Ok(page(CreatePage {
        form: loan::blank(&user).await?,
    }))
}

/// Creates a row, and goes to its page.
pub async fn store(user: Owner, Valid(input): Valid<Create>) -> laravel::Result<Redirect> {
    let row = loan::store(&user, input).await?;

    Ok(Message::done("Added.").after(Redirect::to(loan::path(&row))))
}

/// The form for a row the user has.
pub async fn edit(user: Owner, Params(id): Params<u64>) -> laravel::Result<Drawn> {
    Ok(page(EditPage {
        form: loan::edit(&user, id).await?,
    }))
}

/// Saves an edit, and goes to the row's page. When the row changed after
/// the form was opened, nothing is saved: the form is shown again with the
/// row as it is now, and the answer's status is 409.
pub async fn update(user: Owner, Params(id): Params<u64>, Valid(input): Valid<Edit>) -> laravel::Result<Response> {
    Ok(match loan::save(&user, id, input).await? {
        Saved::Written(row) => Message::done("Saved.")
            .after(Redirect::to(loan::path(&row)))
            .into_response(),
        Saved::Stale(form) => page(EditPage { form })
            .with_status(StatusCode::CONFLICT)
            .into_response(),
    })
}

/// Deletes a row, and goes to the list. A row others refer to is kept, and
/// its page is shown again with the reason.
pub async fn destroy(user: Owner, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    loan::delete(&user, id).await?;

    Ok(Message::done("Deleted.").after(Redirect::to("/loans")))
}

//! The `Shop` crud's handlers. This file is the app's: `ignibyte
//! make:crud` wrote it once and never rewrites it. What it calls in
//! `crate::crud::shop` is generated from `entities/shop.entity.toml`.

use laravel::auth::Authenticated;
use laravel::http::StatusCode;
use laravel::prelude::*;
use serde::Serialize;

use crate::crud::shop::{self, Edit, May, Saved};
use crate::models::User;
use crate::page::fields::{Detail, Form};
use crate::page::messages::Message;
use crate::page::{Drawn, Page, page};

/// What the row's page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct ShowPage {
    row: Detail,
    may: May,
}

impl Page for ShowPage {
    const VIEW: &'static str = "pages.shops.show";
}

/// What the page that edits the row is given.
#[derive(Serialize)]
struct EditPage {
    form: Form,
}

impl Page for EditPage {
    const VIEW: &'static str = "pages.shops.edit";
}

/// The one row.
pub async fn show(user: Authenticated<User>) -> laravel::Result<Drawn> {
    Ok(page(ShowPage {
        row: shop::show(&user, shop::ONE).await?,
        may: shop::may(&user),
    }))
}

/// The form for the row.
pub async fn edit(user: Authenticated<User>) -> laravel::Result<Drawn> {
    Ok(page(EditPage {
        form: shop::edit(&user, shop::ONE).await?,
    }))
}

/// Saves an edit, and goes to the row's page. When the row changed after
/// the form was opened, nothing is saved: the form is shown again with the
/// row as it is now, and the answer's status is 409.
pub async fn update(user: Authenticated<User>, Valid(input): Valid<Edit>) -> laravel::Result<Response> {
    Ok(match shop::save(&user, shop::ONE, input).await? {
        Saved::Written(row) => Message::done("Saved.")
            .after(Redirect::to(shop::path(&row)))
            .into_response(),
        Saved::Stale(form) => page(EditPage { form })
            .with_status(StatusCode::CONFLICT)
            .into_response(),
    })
}

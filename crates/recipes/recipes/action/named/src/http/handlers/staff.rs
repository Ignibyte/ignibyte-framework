//! The `Staff` page's handlers. This file is the app's: `ignibyte
//! make:members` wrote it once and never rewrites it. The page's routes are
//! generated from `pages/staff.page.toml`.

use laravel::prelude::*;
use serde::Serialize;

use crate::members::staff::{self, Asked, Joining};
use crate::page::fields::Form;
use crate::page::list::List;
use crate::page::messages::Message;
use crate::page::{Drawn, Page, page};

/// What the page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct StaffPage {
    list: List,
    form: Form,
}

impl Page for StaffPage {
    const VIEW: &'static str = "pages.staff";
}

/// The page, with the users the query string asks for.
pub async fn show(Query(asked): Query<Asked>) -> laravel::Result<Drawn> {
    Ok(page(StaffPage {
        list: staff::index(asked).await?,
        form: staff::blank(),
    }))
}

/// Adds the user a post describes, and shows the page again.
pub async fn submit(Valid(joining): Valid<Joining>) -> laravel::Result<Redirect> {
    let user = staff::add(joining).await?;
    let said = format!("{} is invited.", user.name);

    Ok(Message::done(&said).after(Redirect::to(staff::PATH)))
}

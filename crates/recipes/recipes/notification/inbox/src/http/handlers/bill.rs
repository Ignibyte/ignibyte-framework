//! The `Bill` page's handler. This file is the app's: `ignibyte
//! make:page` wrote it once and never rewrites it. The page's route is
//! generated from `pages/bill.page.toml`, and what `crate::rows::bill` holds from it
//! and from the spec of `Vehicle`.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::User;
use crate::page::fields::Detail;
use crate::page::{Drawn, Page, page};
use crate::rows::bill;

/// What the page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct BillPage {
    /// The row its path names, as the reader may see it.
    row: Detail,
}

impl Page for BillPage {
    const VIEW: &'static str = "pages.bill";
}

/// The page of the row the path names; 404 when there is none that the user
/// may see.
pub async fn show(user: Authenticated<User>, Params(key): Params<u64>) -> laravel::Result<Drawn> {
    Ok(page(BillPage {
        row: bill::shown(&user, key).await?,
    }))
}

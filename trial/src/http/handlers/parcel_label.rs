//! The `ParcelLabel` page's handler. This file is the app's: `ignibyte
//! make:page` wrote it once and never rewrites it. The page's route is
//! generated from `pages/parcel_label.page.toml`, and what `crate::rows::parcel_label` holds from it
//! and from the spec of `Parcel`.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::User;
use crate::page::fields::Detail;
use crate::page::{Drawn, Page, page};
use crate::rows::parcel_label;

/// What the page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct ParcelLabelPage {
    /// The row its path names, as the reader may see it.
    row: Detail,
}

impl Page for ParcelLabelPage {
    const VIEW: &'static str = "pages.parcel-label";
}

/// The page of the row the path names; 404 when there is none that the user
/// may see.
pub async fn show(user: Authenticated<User>, Params(key): Params<String>) -> laravel::Result<Drawn> {
    Ok(page(ParcelLabelPage {
        row: parcel_label::shown(&user, key).await?,
    }))
}

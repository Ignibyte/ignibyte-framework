//! The `Car` page's handler. This file is the app's: `ignibyte
//! make:page` wrote it once and never rewrites it. The page's route is
//! generated from `pages/car.page.toml`, and what `crate::rows::car` holds from it
//! and from the spec of `Vehicle`.

use laravel::prelude::*;
use serde::Serialize;

use crate::page::fields::Detail;
use crate::page::{Drawn, Page, page};
use crate::rows::car;

/// What the page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct CarPage {
    /// The row its path names, as the reader may see it.
    row: Detail,
}

impl Page for CarPage {
    const VIEW: &'static str = "pages.car";
}

/// The page of the row the path names; 404 when there is none that anyone may see.
pub async fn show(Params(key): Params<String>) -> laravel::Result<Drawn> {
    Ok(page(CarPage {
        row: car::shown(key).await?,
    }))
}

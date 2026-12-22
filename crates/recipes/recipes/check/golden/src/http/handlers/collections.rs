//! The `Collections` page's handler. This file is the app's: `ignibyte
//! make:list` wrote it once and never rewrites it. The page's route is
//! generated from `pages/collections.page.toml`.

use laravel::prelude::*;
use serde::Serialize;

use crate::lists::collections::{self, Asked};
use crate::page::list::List;
use crate::page::{Drawn, Page, page};

/// What the page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct CollectionsPage {
    list: List,
}

impl Page for CollectionsPage {
    const VIEW: &'static str = "pages.collections";
}

/// The page, with the rows the query string asks for.
pub async fn show(Query(asked): Query<Asked>) -> laravel::Result<Drawn> {
    Ok(page(CollectionsPage {
        list: collections::index(asked).await?,
    }))
}

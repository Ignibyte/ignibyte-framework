//! The `Parts` page's handler. This file is the app's: `ignibyte
//! make:page` wrote it once and never rewrites it. The page's route is
//! generated from `pages/parts.page.toml`.

use serde::Serialize;

use crate::page::{Drawn, Page, page};

/// What the page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct PartsPage {}

impl Page for PartsPage {
    const VIEW: &'static str = "pages.parts";
}

/// The page.
pub async fn show() -> Drawn {
    page(PartsPage {})
}

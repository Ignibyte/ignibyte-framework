//! The `Reports` page's handler. This file is the app's: `ignibyte
//! make:page` wrote it once and never rewrites it. The page's route is
//! generated from `pages/reports.page.toml`.

use serde::Serialize;

use crate::crud::setting;
use crate::page::{Drawn, Page, page};

/// What the page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct ReportsPage {
    /// The business's name, from its settings.
    business: String,
}

impl Page for ReportsPage {
    const VIEW: &'static str = "pages.reports";
}

/// The page.
///
/// # Errors
///
/// When the settings cannot be read.
pub async fn show() -> laravel::Result<Drawn> {
    let settings = setting::current().await?;
    Ok(page(ReportsPage {
        business: settings.name.clone(),
    }))
}

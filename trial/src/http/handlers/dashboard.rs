//! The `Dashboard` page's handler. This file is the app's: `ignibyte
//! make:dashboard` wrote it once and never rewrites it. The page's route is
//! generated from `pages/dashboard.page.toml`.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde::Serialize;

use crate::dashboards::dashboard;
use crate::dashboards::shown::{Asked, Panels};
use crate::models::User;
use crate::page::{Drawn, Page, page};

/// What the page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct DashboardPage {
    panels: Panels,
}

impl Page for DashboardPage {
    const VIEW: &'static str = "pages.dashboard";
}

/// The page, with its panels, or the one that is asked for alone.
pub async fn show(user: Authenticated<User>, request: Request) -> laravel::Result<Drawn> {
    Ok(page(DashboardPage {
        panels: dashboard::read(&user, Asked::of(&request)).await?,
    }))
}

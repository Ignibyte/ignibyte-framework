//! The `Watch` page's handler. This file is the app's: `ignibyte
//! make:dashboard` wrote it once and never rewrites it. The page's route is
//! generated from `pages/watch.page.toml`.

use laravel::prelude::*;
use serde::Serialize;

use crate::dashboards::shown::{Asked, Panels};
use crate::dashboards::watch;
use crate::page::{Drawn, Page, page};

/// What the page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct WatchPage {
    panels: Panels,
}

impl Page for WatchPage {
    const VIEW: &'static str = "pages.watch";
}

/// The page, with its panels, or the one that is asked for alone.
pub async fn show(request: Request) -> laravel::Result<Drawn> {
    Ok(page(WatchPage {
        panels: watch::read(Asked::of(&request)).await?,
    }))
}

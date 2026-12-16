//! The `RecentIncidents` page's handler. This file is the app's: `ignibyte
//! make:list` wrote it once and never rewrites it. The page's route is
//! generated from `pages/recent_incidents.page.toml`.

use laravel::inertia::{self, Page};
use laravel::prelude::*;

use crate::lists::recent_incidents::{self, Asked};

/// The page, with the rows the query string asks for.
pub async fn show(Query(asked): Query<Asked>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "RecentIncidents",
        recent_incidents::index(asked).await?,
    ))
}

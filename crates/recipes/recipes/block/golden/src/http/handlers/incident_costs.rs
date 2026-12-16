//! The `IncidentCosts` page's handler. This file is the app's: `ignibyte
//! make:list` wrote it once and never rewrites it. The page's route is
//! generated from `pages/incident_costs.page.toml`.

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use crate::lists::incident_costs::{self, Asked};
use crate::models::User;

/// The page, with the rows the query string asks for.
pub async fn show(user: Authenticated<User>, Query(asked): Query<Asked>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "IncidentCosts",
        incident_costs::index(&user, asked).await?,
    ))
}

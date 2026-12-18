//! The `IncidentCosts` page's handler. This file is the app's: `ignibyte
//! make:list` wrote it once and never rewrites it. The page's route is
//! generated from `pages/incident_costs.page.toml`.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde::Serialize;

use crate::lists::incident_costs::{self, Asked};
use crate::models::User;
use crate::page::list::List;
use crate::page::{Drawn, Page, page};

/// What the page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct IncidentCostsPage {
    list: List,
}

impl Page for IncidentCostsPage {
    const VIEW: &'static str = "pages.incident-costs";
}

/// The page, with the rows the query string asks for.
pub async fn show(user: Authenticated<User>, Query(asked): Query<Asked>) -> laravel::Result<Drawn> {
    Ok(page(IncidentCostsPage {
        list: incident_costs::index(&user, asked).await?,
    }))
}

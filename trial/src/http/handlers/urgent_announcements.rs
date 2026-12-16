//! The `UrgentAnnouncements` page's handler. This file is the app's: `ignibyte
//! make:list` wrote it once and never rewrites it. The page's route is
//! generated from `pages/urgent_announcements.page.toml`.

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use crate::lists::urgent_announcements::{self, Asked};
use crate::models::User;

/// The page, with the rows the query string asks for.
pub async fn show(user: Authenticated<User>, Query(asked): Query<Asked>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "UrgentAnnouncements",
        urgent_announcements::index(&user, asked).await?,
    ))
}

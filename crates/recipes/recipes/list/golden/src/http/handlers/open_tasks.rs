//! The `OpenTasks` page's handler. This file is the app's: `ignibyte
//! make:list` wrote it once and never rewrites it. The page's route is
//! generated from `pages/open_tasks.page.toml`.

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use crate::lists::open_tasks::{self, Asked};
use crate::models::User;

/// The page, with the rows the query string asks for.
pub async fn show(user: Authenticated<User>, Query(asked): Query<Asked>) -> laravel::Result<Page> {
    Ok(inertia::render("OpenTasks", open_tasks::index(&user, asked).await?))
}

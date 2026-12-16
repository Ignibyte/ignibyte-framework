//! The `Staff` page's handlers. This file is the app's: `ignibyte
//! make:members` wrote it once and never rewrites it. The page's routes are
//! generated from `pages/staff.page.toml`.

use laravel::inertia::{self, Page};
use laravel::prelude::*;

use crate::members::staff::{self, Asked, Joining};

/// The page, with the users the query string asks for.
pub async fn show(Query(asked): Query<Asked>) -> laravel::Result<Page> {
    Ok(inertia::render("Staff", staff::index(asked).await?))
}

/// Adds the user a post describes, and shows the page again.
pub async fn submit(Valid(joining): Valid<Joining>) -> laravel::Result<Redirect> {
    staff::add(joining).await?;

    Ok(Redirect::to(staff::PATH))
}

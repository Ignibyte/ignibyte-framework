//! The `Overview` page's handler. This file is the app's: `ignibyte
//! make:page` wrote it once and never rewrites it. The page's route is
//! generated from `pages/overview.page.toml`.

use laravel::inertia::{self, Page};

/// The page.
pub async fn show() -> Page {
    inertia::render("Overview", ())
}

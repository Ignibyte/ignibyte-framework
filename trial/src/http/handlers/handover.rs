//! The `Handover` page's handlers. This file is the app's: `ignibyte
//! make:form` wrote it once and never rewrites it. The page's routes are
//! generated from `pages/handover.page.toml`.

use laravel::inertia::{self, Page};
use laravel::prelude::*;

use crate::forms::handover::Handover;

/// The page, with the form empty.
pub async fn show() -> Page {
    inertia::render("Handover", ())
}

/// Takes a post of the form, which holds every rule. What the app does with
/// it is written here; as made, it is dropped.
pub async fn submit(Valid(_input): Valid<Handover>) -> Redirect {
    Redirect::to("/")
}

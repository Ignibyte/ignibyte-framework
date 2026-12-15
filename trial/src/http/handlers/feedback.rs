//! The `Feedback` page's handlers. This file is the app's: `ignibyte
//! make:form` wrote it once and never rewrites it. The page's routes are
//! generated from `pages/feedback.page.toml`.

use laravel::inertia::{self, Page};
use laravel::prelude::*;

use crate::forms::feedback::Feedback;

/// The page, with the form empty.
pub async fn show() -> Page {
    inertia::render("Feedback", ())
}

/// Takes a post of the form, which holds every rule. What the app does with
/// it is written here; as made, it is dropped.
pub async fn submit(Valid(_input): Valid<Feedback>) -> Redirect {
    Redirect::to("/")
}

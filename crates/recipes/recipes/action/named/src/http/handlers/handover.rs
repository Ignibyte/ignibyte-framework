//! The `Handover` page's handlers. This file is the app's: `ignibyte
//! make:form` wrote it once and never rewrites it. The page's routes are
//! generated from `pages/handover.page.toml`.

use laravel::prelude::*;
use serde::Serialize;

use crate::forms::handover::{self, Handover};
use crate::page::fields::Form;
use crate::page::{Drawn, Page, page};

/// What the page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct HandoverPage {
    form: Form,
}

impl Page for HandoverPage {
    const VIEW: &'static str = "pages.handover";
}

/// The page, with the form empty.
pub async fn show() -> Drawn {
    page(HandoverPage {
        form: handover::blank(),
    })
}

/// Takes a post of the form, which holds every rule. What the app does with
/// it is written here; as made, it is dropped.
pub async fn submit(Valid(_input): Valid<Handover>) -> Redirect {
    Redirect::to("/")
}

//! The home page. This file is the app's: `ignibyte make:shell` wrote it once.

use serde::Serialize;

use crate::page::{Drawn, Page, page};

/// What the home page is given.
#[derive(Serialize)]
struct WelcomePage {
    /// The version of Laravel Rust the app is built on.
    laravel_version: &'static str,
}

impl Page for WelcomePage {
    const VIEW: &'static str = "pages.welcome";
}

/// The home page, for anyone.
pub async fn show() -> Drawn {
    page(WelcomePage {
        laravel_version: laravel::VERSION,
    })
}

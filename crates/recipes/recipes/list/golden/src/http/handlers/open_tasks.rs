//! The `OpenTasks` page's handler. This file is the app's: `ignibyte
//! make:list` wrote it once and never rewrites it. The page's route is
//! generated from `pages/open_tasks.page.toml`.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde::Serialize;

use crate::lists::open_tasks::{self, Asked};
use crate::models::User;
use crate::page::list::List;
use crate::page::{Drawn, Page, page};

/// What the page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct OpenTasksPage {
    list: List,
}

impl Page for OpenTasksPage {
    const VIEW: &'static str = "pages.open-tasks";
}

/// The page, with the rows the query string asks for.
pub async fn show(user: Authenticated<User>, Query(asked): Query<Asked>) -> laravel::Result<Drawn> {
    Ok(page(OpenTasksPage {
        list: open_tasks::index(&user, asked).await?,
    }))
}

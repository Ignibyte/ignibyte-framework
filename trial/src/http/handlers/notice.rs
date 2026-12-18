//! The `Notice` page's handler. This file is the app's: `ignibyte
//! make:page` wrote it once and never rewrites it. The page's route is
//! generated from `pages/notice.page.toml`, and what `crate::rows::notice` holds from it
//! and from the spec of `Announcement`.

use laravel::prelude::*;
use serde::Serialize;

use crate::page::fields::Detail;
use crate::page::{Drawn, Page, page};
use crate::rows::notice;

/// What the page is given. Each field is a name its spec may read.
#[derive(Serialize)]
struct NoticePage {
    /// The row its path names, as the reader may see it.
    row: Detail,
}

impl Page for NoticePage {
    const VIEW: &'static str = "pages.notice";
}

/// The page of the row the path names; 404 when there is none that anyone may see.
pub async fn show(Params(key): Params<u64>) -> laravel::Result<Drawn> {
    Ok(page(NoticePage {
        row: notice::shown(key).await?,
    }))
}

//! What the `OpenIncidents` block shows. This file is the app's: `ignibyte
//! make:block` wrote it once and never rewrites it. Where the block stands
//! and who sees it are in `blocks/open_incidents.block.toml`.

use serde::Serialize;

use crate::blocks::At;
use crate::models::User;

/// What the block shows: the `shown` of its component.
#[derive(Serialize)]
pub struct Shown {
    /// A line of text.
    pub says: String,
}

/// What it shows `_user` on the page `_at`; `None` for no block.
///
/// # Errors
///
/// When it cannot be read. The page is then drawn without the block.
pub async fn read(_user: &User, _at: &At) -> laravel::Result<Option<Shown>> {
    Ok(Some(Shown {
        says: "Nothing is here yet.".to_owned(),
    }))
}

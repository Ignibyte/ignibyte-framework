//! What the `Notice` block shows. This file is the app's: `ignibyte
//! make:block` wrote it once and never rewrites it. Where the block stands
//! and who sees it are in `blocks/notice.block.toml`.

use serde::Serialize;

use crate::blocks::At;
use crate::crud::setting;
use crate::models::User;

/// What the block shows: the `shown` of its component.
#[derive(Serialize)]
pub struct Shown {
    /// A line of text.
    pub says: String,
}

/// What it shows `_user`, who may not be signed in, on the page `_at`, by the
/// business's name; `None` for no block.
///
/// # Errors
///
/// When the settings cannot be read. The page is then drawn without the block.
pub async fn read(_user: Option<&User>, _at: &At) -> laravel::Result<Option<Shown>> {
    let settings = setting::current().await?;
    Ok(Some(Shown {
        says: format!(
            "{} is tried out here: what is written may be gone tomorrow.",
            settings.name
        ),
    }))
}

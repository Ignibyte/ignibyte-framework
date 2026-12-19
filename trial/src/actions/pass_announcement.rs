//! The action `PassAnnouncement`: An announcement is passed to another member of the
//! team, who looks after it. This file is the app's: `ignibyte make:action` wrote it
//! once and never rewrites it. Its form, its routes and the transaction it runs in are
//! generated from `actions/pass_announcement.action.toml`.

use laravel::model::update;

use crate::actions::half::pass_announcement::{Input, Rows};
use crate::models::User;

/// Names the member chosen as the one who looks after the announcement, and goes
/// back to it.
pub async fn run(_user: &User, rows: Rows, _input: &Input) -> laravel::Result<String> {
    let mut announcement = rows.announcement;
    update!(announcement {
        written_by_id: Some(rows.to.id),
    })
    .await?;

    Ok(format!("/announcements/{}", announcement.id))
}

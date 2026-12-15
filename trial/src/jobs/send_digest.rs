//! The `SendDigest` job. This file is the app's: `ignibyte make:job` wrote it once.

use laravel::container::Inject;
use laravel::notification;
use laravel::queue::{Queueable, job};

use crate::models::User;
use crate::notifications::TaskDigest;
use crate::services::Digest;

/// Sends one user their digest.
#[derive(Queueable)]
pub struct SendDigest {
    pub user: User,
}

#[job(name = "send_digest")]
impl SendDigest {
    async fn handle(self, digest: Inject<Digest>) -> laravel::Result<()> {
        let titles = digest.titles(&self.user).await?;
        if titles.is_empty() {
            return Ok(());
        }

        notification::to(&self.user).send(TaskDigest { titles }).await
    }
}

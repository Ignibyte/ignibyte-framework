//! The `digests:send` command. This file is the app's: `ignibyte make:command` wrote it once.

use laravel::cache;
use laravel::console::{Console, command};
use laravel::container::Inject;
use laravel::prelude::*;

use crate::jobs::SendDigest;
use crate::services::Digest;

/// Queue a digest for each user with an open task, and no more than one a day.
#[command("digests:send")]
pub async fn send_digests(digest: Inject<Digest>, console: &mut Console) -> laravel::Result<()> {
    let mut count = 0;
    for user in digest.users().await? {
        // Less than a day, so a run that is a little early is not skipped.
        let key = format!("digest:{}", user.id);
        if !cache::add(&key, true, 20.hours()).await? {
            continue;
        }
        if let Err(error) = (SendDigest { user }).dispatch().await {
            cache::forget(&key).await?;
            return Err(error);
        }
        count += 1;
    }
    console.success(format!("Queued {count} digests."));

    Ok(())
}

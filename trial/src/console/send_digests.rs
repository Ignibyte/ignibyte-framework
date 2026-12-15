//! The `digests:send` command. This file is the app's: `ignibyte make:command` wrote it once.

use laravel::console::{Console, command};
use laravel::container::Inject;

use crate::jobs::SendDigest;
use crate::services::Digest;

/// Queue a digest for each user with an open task.
#[command("digests:send")]
pub async fn send_digests(digest: Inject<Digest>, console: &mut Console) -> laravel::Result<()> {
    let users = digest.users().await?;
    let count = users.len();
    for user in users {
        SendDigest { user }.dispatch().await?;
    }
    console.success(format!("Queued {count} digests."));

    Ok(())
}

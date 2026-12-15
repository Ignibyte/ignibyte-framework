//! The `digests:send` command. This file is the app's: `ignibyte make:command` wrote it once.

use laravel::console::{Console, command};

/// Queue a digest for each user with an open task.
#[command("digests:send")]
pub async fn send_digests(console: &mut Console) -> laravel::Result<()> {
    console.info("`digests:send` does nothing yet.");

    Ok(())
}

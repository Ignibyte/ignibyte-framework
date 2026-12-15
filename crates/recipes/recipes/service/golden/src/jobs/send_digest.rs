//! The `SendDigest` job. This file is the app's: `ignibyte make:job` wrote it once.

use laravel::queue::{Queueable, job};

/// Sends one user their digest.
#[derive(Queueable)]
pub struct SendDigest {}

#[job(name = "send_digest")]
impl SendDigest {
    async fn handle(self) -> laravel::Result<()> {
        Ok(())
    }
}

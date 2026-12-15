//! The `Digest` service. This file is the app's: `ignibyte make:service` wrote it once.

use laravel::container::singleton;

/// Finds what a user has left to do.
pub struct Digest;

/// Builds the service, the first time something asks for `Inject<Digest>`.
#[singleton]
async fn digest() -> laravel::Result<Digest> {
    Ok(Digest)
}

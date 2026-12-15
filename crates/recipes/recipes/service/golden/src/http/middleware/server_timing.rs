//! The `ServerTiming` middleware. This file is the app's: `ignibyte make:middleware` wrote it once.

use laravel::http::{Next, middleware};
use laravel::prelude::*;

/// Says how long the app took to answer.
#[middleware]
pub async fn server_timing(request: Request, next: Next) -> Response {
    next.run(request).await
}

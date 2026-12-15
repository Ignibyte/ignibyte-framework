//! The `Served` middleware. This file is the app's: `ignibyte make:middleware` wrote it once.

use laravel::http::{Next, middleware};
use laravel::prelude::*;

/// Marks every answer of the app.
#[middleware]
pub async fn served(request: Request, next: Next) -> Response {
    next.run(request).await
}

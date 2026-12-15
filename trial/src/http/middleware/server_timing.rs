//! The `ServerTiming` middleware. This file is the app's: `ignibyte make:middleware` wrote it once.

use std::time::Instant;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

/// Says how long the app took to answer.
#[middleware]
pub async fn server_timing(request: Request, next: Next) -> Response {
    let started = Instant::now();
    let response = next.run(request).await;

    response.with_header("server-timing", format!("app;dur={}", started.elapsed().as_millis()))
}

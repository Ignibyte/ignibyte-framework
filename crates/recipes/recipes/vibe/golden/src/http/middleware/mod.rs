use laravel::http::{Next, middleware};
use laravel::prelude::*;

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}

// @generated:begin ignibyte middleware
mod csp;
pub use csp::content_security_policy;
// @generated:end
